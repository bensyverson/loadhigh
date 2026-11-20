//! Spawn points on the ROM (05 ▸ Spawn points in maps, Revisions 565 and
//! 568; leaf wahleh): points.asm, the `PT_ENTRY` it reads, each scene
//! option's table of points and the routine making each one's actor, from
//! the LIR's [`Points`], which the lowering takes from ldh-target's
//! stream.rs; each scene start's table, and phase 5's two calls. A
//! program whose LIR keeps no points emits none of it, so its bytes are
//! what they were.

use ldh_ir::lir::{Points, Program, SceneMap};

use crate::EmitError;
use crate::asm::{Asm, hex};

/// The points' assembly, embedded in a program with some.
const POINTS: &str = include_str!("points.asm");

/// points.asm embedded: its code in bank 1 beside the scripts in the
/// unbanked layout, whose bytes stay what they were, and in ROM0 in a
/// banked one, which maps bank 1 only while a scene the plan put there is
/// current, though phase 5 and every scene start with points call it
/// (patterns.md Errata 100 and 119). The plan charges it to ROM0 either
/// way: it is no movable unit (bank_plan.rs).
pub(crate) fn embed(a: &mut Asm) {
    if a.bank.banked() {
        let banked = POINTS.replace(
            &format!(":points\", {}\n", crate::rom0::BANK1),
            ":points\", ROM0\n",
        );
        debug_assert_ne!(banked, POINTS, "points.asm's code section moved");
        crate::embed(a, &banked);
    } else {
        crate::embed(a, POINTS);
    }
}

/// A table entry's bytes (points.asm ▸ PE_*).
const ENTRY: u16 = 20;

/// Whether some scene can show a map with spawn points.
pub(crate) fn any(p: &Program) -> bool {
    (0..p.scenes.len()).any(|si| shows(p, si))
}

/// Whether scene `si` can show a map with spawn points.
fn shows(p: &Program, si: usize) -> bool {
    p.scenes[si]
        .map
        .as_ref()
        .is_some_and(|m| m.options.iter().any(|o| o.points.is_some()))
}

/// `POINTS` and the figures points.asm reads, before the hardware layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) {
    if !any(p) {
        return;
    }
    a.op("DEF POINTS EQU 1");
    a.op(format!("DEF PT_ENTRY EQU {ENTRY}"));
}

fn table(si: usize, oi: usize) -> String {
    format!("Points{si}_{oi}")
}

fn spawner(si: usize, oi: usize, i: usize) -> String {
    format!("PointSpawn{si}_{oi}_{i}")
}

/// Option `oi` of scene `si`'s start, in a scene that can show a map with
/// points: the table it shows (0 for none), the band taken at camera
/// (0, 0), every point armed, then those in the band there made, live at
/// once, each slot and generation kept. A, B, HL and the spawns' registers
/// die; DE is kept.
pub(crate) fn option_start(a: &mut Asm, p: &Program, si: usize, oi: usize, sm: &SceneMap) {
    if !shows(p, si) {
        return;
    }
    let Some(points) = &sm.points else {
        a.op("xor a");
        a.op("ld [wPoints + PT_TABLE], a");
        a.op("ld [wPoints + PT_TABLE + 1], a");
        return;
    };
    let t = table(si, oi);
    a.op(format!("ld a, LOW({t})"));
    a.op("ld [wPoints + PT_TABLE], a");
    a.op(format!("ld a, HIGH({t})"));
    a.op("ld [wPoints + PT_TABLE + 1], a");
    a.op("xor a");
    for i in 0..4 {
        a.op(format!("ld [wPoints + PT_PREV + {i}], a"));
    }
    let n = points.points.len();
    if n > 0 {
        let z = a.fresh();
        a.op("ld hl, wPoints + PT_STATE");
        a.op(format!("ld b, {}", 3 * n));
        a.label(&z);
        a.op("ld [hl+], a");
        a.op("dec b");
        a.op(format!("jr nz, {z}"));
    }
    for (i, pt) in points.points.iter().enumerate() {
        if !pt.at_start {
            continue;
        }
        let full = a.fresh();
        let at = format!("wPoints + PT_STATE + {}", 3 * i);
        a.op(format!("call {}", spawner(si, oi, i)));
        a.op("ld a, h");
        a.op("or l");
        a.op(format!("jr z, {full}"));
        a.op("res 7, [hl]");
        a.op("ld a, l");
        a.op(format!("ld [{at}], a"));
        a.op("ld a, h");
        a.op(format!("ld [{at} + 1], a"));
        a.op("inc hl");
        a.op("ld a, [hl]");
        a.op(format!("ld [{at} + 2], a"));
        a.label(full);
    }
}

/// Phase 5's despawns, before the kills apply, in scene `si`.
pub(crate) fn phase5_despawn(a: &mut Asm, p: &Program, si: usize) {
    if shows(p, si) {
        a.op("call PointsDespawn");
    }
}

/// Phase 5's points entering the band, after the kills apply.
pub(crate) fn phase5_advance(a: &mut Asm, p: &Program, si: usize) {
    if shows(p, si) {
        a.op("call PointsAdvance");
        // An actor a point's defaults spawned (code, field_defaults.rs)
        // was reserved after phase 5's live pass over the slots and, like
        // the point's own, goes live in this phase 5 (ldh-interp
        // lifecycle.rs ▸ phase5 makes every reserved slot live after the
        // streamer).
        if !p.field_defaults.is_empty() {
            for &g in &p.scenes[si].groups {
                for &slot in &p.groups[g].slots {
                    a.op(format!("ld hl, {}", hex(slot)));
                    a.op("res 7, [hl]");
                }
            }
        }
    }
}

/// Each option's table and the routines making its points' actors.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    // Bank 1 is not always mapped in a banked program, so there they go to
    // ROM0 with the routines that read them (embed; patterns.md Errata 100
    // and 119).
    let kind = if a.bank.banked() {
        "ROM0"
    } else {
        crate::rom0::BANK1
    };
    a.section(file, 1, "spawn points", kind);
    // The state's header is the LIR's.
    a.op(format!("ASSERT PT_STATE == {}", Points::HEADER));
    for (si, s) in p.scenes.iter().enumerate() {
        let Some(shown) = &s.map else { continue };
        for (oi, sm) in shown.options.iter().enumerate() {
            let Some(points) = &sm.points else { continue };
            if points.points.len() != sm.spawns.len() || points.points.len() > 255 {
                return Err(EmitError::Lir(format!(
                    "{} points for {} legend spawns",
                    points.points.len(),
                    sm.spawns.len()
                )));
            }
            a.label(table(si, oi));
            let axes = u8::from(points.scrolls[0]) | (u8::from(points.scrolls[1]) << 1);
            a.op(format!("db {}, {axes}", points.points.len()));
            for (i, pt) in points.points.iter().enumerate() {
                let whole = |off: u16| {
                    u8::try_from(off + 1)
                        .map_err(|_| EmitError::Lir(format!("a `pos` at offset {off}")))
                };
                let [bx, by] = pt.band;
                let [lx, ly] = pt.despawn;
                a.op(format!("dw {}", spawner(si, oi, i)));
                a.op(format!(
                    "dw {}, {}, {}, {}",
                    hex(bx[0]),
                    hex(bx[1]),
                    hex(by[0]),
                    hex(by[1])
                ));
                a.op(format!("db {}, {}", whole(pt.pos[0])?, whole(pt.pos[1])?));
                a.op(format!(
                    "dw {}, {}, {}, {}",
                    hex(lx[0]),
                    hex(lx[1]),
                    hex(ly[0]),
                    hex(ly[1])
                ));
            }
            for (i, s) in sm.spawns.iter().enumerate() {
                a.label(spawner(si, oi, i));
                crate::calls::spawn(a, s.group, &s.args, None, None, 0)?;
                if s.args.is_empty() {
                    a.op("ret");
                } else {
                    // The slot's base in BC, 0 for a full pool (calls.rs).
                    a.op("ld h, b");
                    a.op("ld l, c");
                    a.op("ret");
                }
            }
        }
    }
    Ok(())
}
