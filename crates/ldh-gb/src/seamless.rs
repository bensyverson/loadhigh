//! `goto X seamless [fade N]` on the ROM (seamless.asm; 04 §7 ▸ Tile data
//! under `seamless`; project/design/patterns.md Errata 136 to 139): `SEAMLESS`,
//! the runtime's change, each goto's code in a program with a seamless
//! one, and `SeamDraw`, each target scene's map draw queued row by row as
//! ldh-interp view.rs ▸ seamless_draw shapes it. A program with none
//! emits none of it, so its bytes are what they were.

use ldh_ir::lir::{Program, SceneIx, Seamless, Term};

use crate::EmitError;
use crate::asm::{Asm, hex};

/// The change's assembly.
pub(crate) const SEAMLESS: &str = include_str!("seamless.asm");

/// Each seamless goto's target scene and fade.
fn gotos(p: &Program) -> impl Iterator<Item = (SceneIx, Seamless)> + '_ {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .filter_map(|b| match b.term {
            Term::GotoScene {
                scene,
                seamless: Some(s),
                ..
            } => Some((scene, s)),
            _ => None,
        })
}

/// Whether any script has a seamless goto.
pub(crate) fn any(p: &Program) -> bool {
    gotos(p).next().is_some()
}

/// Whether any seamless goto fades (fade.rs's step is then embedded).
pub(crate) fn fades(p: &Program) -> bool {
    gotos(p).any(|(_, s)| s.fade.is_some())
}

/// `SEAMLESS`, before the hardware layer. The change's state is the
/// lowering's words and its counts are the write queue's.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    if p.queue.is_none() {
        return Err(EmitError::Lir("a seamless goto with no write queue".into()));
    }
    for w in ["wSeam", "wLoading"] {
        if p.memory.symbol(w).is_none() {
            return Err(EmitError::Lir(format!("a seamless goto with no `{w}`")));
        }
    }
    a.op("DEF SEAMLESS EQU 1");
    Ok(())
}

/// A `goto` (T15) in a program with a seamless one: none changes the
/// scene while an earlier one this tick has, or while a seamless change
/// is not yet whole (seamless.asm ▸ SeamMay); a plain one sets
/// `wNextScene`, an unfaded seamless one too and marks the start
/// seamless, and a faded one starts its fade out. Elsewhere, the plain
/// store, unless an earlier goto this tick has made it: the first goto of
/// a tick wins, as in the interpreter (ldh-interp control.rs ▸
/// goto_stmt; it was the last, patterns.md Errata 139). `A` and `B` die.
pub(crate) fn goto(a: &mut Asm, p: &Program, scene: SceneIx, seamless: Option<Seamless>) {
    let skip = a.fresh();
    if !any(p) {
        a.op("ld a, [wNextScene]");
        a.op("and a");
        a.op(format!("jr nz, {skip}"));
        a.op(format!("ld a, {}", scene + 1));
        a.op("ld [wNextScene], a");
        a.label(skip);
        return;
    }
    a.op("call SeamMay");
    a.op(format!("jr nz, {skip}"));
    match seamless.and_then(|s| s.fade) {
        Some(n) => {
            a.op(format!("ld b, {}", n & 0xFF));
            a.op(format!("ld a, {}", scene + 1));
            a.op("call SeamOut");
        }
        None => {
            a.op(format!("ld a, {}", scene + 1));
            a.op("ld [wNextScene], a");
            if seamless.is_some() {
                a.op("ld a, 1");
                a.op("ld [wSeam + SEAM_GO], a");
            }
        }
    }
    a.label(skip);
}

/// The change's routines, and `SeamDraw`: in the tick after a seamless
/// start, the scene's map queued from the hardware map's top left, one
/// entry a tile row of the map's width in tiles, from the map's cells as
/// the start loaded them (a `ram` map's shadow is a copy of them); a
/// chosen map's is the option `wMapShown` names, and a scene with no map
/// queues nothing (the screen is not cleared). The picture a later cut
/// draws is the scene's own, so the start's pending one is dropped.
pub(crate) fn layer(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    crate::embed(a, SEAMLESS);
    a.section(file, 1, "seamless draw", "ROM0");
    a.label("SeamDraw:");
    if crate::hud::any(p) {
        // A seamless start blanks no window row (question 917 (a)).
        a.op("xor a");
        a.op("ld [wHudBlank], a");
    }
    if !p.maps.is_empty() {
        a.op("xor a");
        a.op("ldh [hPicture], a");
    }
    let mut targets: Vec<SceneIx> = gotos(p).map(|(s, _)| s).collect();
    targets.sort_unstable();
    targets.dedup();
    targets.retain(|&si| p.scenes[si].map.is_some());
    a.op("ld a, [wScene]");
    for &si in &targets {
        a.op(format!("cp {si}"));
        a.op(format!("jp z, SeamDraw_{si}"));
    }
    a.op("ret");
    for si in targets {
        let Some(shown) = &p.scenes[si].map else {
            continue;
        };
        a.label(format!("SeamDraw_{si}:"));
        if shown.pick.is_some() {
            a.op("ld a, [wMapShown]");
            for (i, o) in shown.options.iter().enumerate() {
                a.op(format!("cp {}", o.map));
                a.op(format!("jp z, SeamDraw_{si}_{i}"));
            }
            a.op("ret");
        }
        for (i, sm) in shown.options.iter().enumerate() {
            let h = usize::from(sm.map);
            let m = p
                .maps
                .get(h)
                .ok_or_else(|| EmitError::Lir(format!("no map {h}")))?;
            if m.edits.is_some() {
                return Err(EmitError::Lir(
                    "a seamless start's draw of an `edits` map".into(),
                ));
            }
            if shown.pick.is_some() {
                a.label(format!("SeamDraw_{si}_{i}:"));
            }
            let t = u16::from(sm.tiles.max(1));
            if sm.cols == 0 {
                a.op("ret");
                continue;
            }
            // In a banked game the map's bank, around the rows' reads
            // (patterns.md Errata 168).
            crate::map_data::bank_in(a, h);
            for r in 0..u16::from(sm.rows) {
                for sub in 0..t {
                    let at = sm.at + (r * t + sub) * sm.stride;
                    // An entry never crosses a page (queue.asm ▸
                    // QAppendEntry; ldh-target's WriteBudget::shape).
                    let len = u16::from(sm.cols) * t;
                    if at & 0xFF00 != (at + len - 1) & 0xFF00 {
                        return Err(EmitError::Lir(format!(
                            "a seamless draw's row at {} crosses a page",
                            hex(at)
                        )));
                    }
                    a.op(format!("ld hl, MapCells{h} + {}", r * u16::from(m.width)));
                    a.op(format!("ld de, {}", hex(at)));
                    if t == 1 {
                        a.op(format!("ld bc, ({} << 8) | {}", sm.cols, m.first_tile));
                        a.op("call SeamRow");
                    } else {
                        let first = (u16::from(m.first_tile) + 2 * sub) & 0xFF;
                        a.op(format!("ld bc, ({} << 8) | {first}", sm.cols));
                        a.op("call SeamRow16");
                    }
                }
            }
            crate::map_data::bank_out(a);
            a.op("ret");
        }
    }
    Ok(())
}
