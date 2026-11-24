//! Phase 6's animation step (04 §7 ▸ Animation; patterns.md Errata 22),
//! after phase 5 as the interpreter's `anim_step` runs: each live slot of
//! the showing scene, not frozen by a suspension, visible and playing an
//! animation steps its one-byte `anim_t` around the cycle, then shows the
//! frame its table gives for the count. A kind's animations are told apart
//! by their `anim` byte (the first frame + 1, ldh-lower anims.rs).

use ldh_ir::lir::Program;

use crate::EmitError;
use crate::asm::{Asm, hex};

/// The base's `visible`, `anim` and `frame` (patterns.md §8).
const VISIBLE: u16 = 11;
const FRAME: u16 = 8;

/// Whether any kind animates.
pub(crate) fn any(p: &Program) -> bool {
    p.kinds.iter().any(|k| !k.anims.is_empty())
}

/// `ANIMS`, which runtime.asm's main loop reads.
pub(crate) fn constants(a: &mut Asm, p: &Program) {
    if any(p) {
        a.op("DEF ANIMS EQU 1");
    }
}

/// `AnimStep`, each scene's `Anim_<s>`, and each animating kind's
/// `AnimKind_<k>` with its tables.
pub(crate) fn step(a: &mut Asm, p: &Program, file: &str) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    a.section(file, 1, "animation step", "ROM0");
    a.label("AnimStep");
    a.op("ld a, [wScene]");
    crate::lifecycle::scene_switch(a, p, "Anim_");
    for (si, s) in p.scenes.iter().enumerate() {
        a.label(format!("Anim_{si}"));
        for &g in &s.groups {
            let group = &p.groups[g];
            let kind = &p.kinds[group.kind];
            if kind.anims.is_empty() {
                continue;
            }
            let freeze = &kind.anim_frozen_by;
            for &slot in &group.slots {
                let next = a.fresh();
                crate::lifecycle::slot_test(a, slot, &next);
                if s.suspends {
                    if !freeze.is_empty() {
                        crate::walk::bits_test(a, p, freeze, &format!("jp nz, {next}"));
                    }
                    if !kind.anim_owner_test.is_empty() {
                        owner_test(a, p, &kind.anim_owner_test, slot, &next);
                    }
                }
                a.op(format!("ld hl, {}", hex(slot)));
                a.op(format!("call AnimKind_{}", group.kind));
                a.label(next);
            }
        }
        a.op("ret");
    }
    let mut tables: Vec<(String, String)> = Vec::new();
    for (k, kind) in p.kinds.iter().enumerate() {
        if kind.anims.is_empty() {
            continue;
        }
        // HL = the slot, which no page boundary crosses.
        a.label(format!("AnimKind_{k}"));
        a.op("ld a, l");
        a.op(format!("add {VISIBLE}"));
        a.op("ld l, a");
        a.op("ld a, [hl+]");
        a.op("and a");
        a.op("ret z");
        a.op("ld a, [hl+]");
        for (i, an) in kind.anims.iter().enumerate() {
            a.op(format!("cp {}", an.code));
            a.op(format!("jr z, AnimKind_{k}_{i}"));
        }
        a.op("ret");
        for (i, an) in kind.anims.iter().enumerate() {
            if an.ticks.is_empty() || an.ticks.len() > 256 {
                return Err(EmitError::Lir(format!(
                    "an animation cycle of {} ticks",
                    an.ticks.len()
                )));
            }
            // HL = `anim_t`: count, wrap at the cycle, then the frame.
            a.label(format!("AnimKind_{k}_{i}"));
            a.op("ld a, [hl]");
            a.op("inc a");
            if an.ticks.len() < 256 {
                a.op(format!("cp {}", an.ticks.len()));
                a.op("jr c, @+3");
                a.op("xor a");
            }
            a.op("ld [hl], a");
            a.op("ld c, a");
            a.op("ld b, 0");
            a.op("ld a, l");
            a.op(format!("sub {}", VISIBLE + 2 - FRAME));
            a.op("ld l, a");
            a.op("push hl");
            a.op(format!("ld hl, AnimTicks_{k}_{i}"));
            a.op("add hl, bc");
            a.op("ld a, [hl]");
            a.op("pop hl");
            a.op("ld [hl], a");
            a.op("ret");
            let bytes: Vec<String> = an.ticks.iter().map(|t| t.to_string()).collect();
            tables.push((format!("AnimTicks_{k}_{i}"), bytes.join(", ")));
        }
    }
    // Their own section, so the ROM's bytes by class count them as tables.
    a.section(file, 1, "animation tables", "ROM0");
    for (label, bytes) in tables {
        a.label(label);
        a.op(format!("db {bytes}"));
    }
    Ok(())
}

/// Skips `next` unless the slot at `slot` issued the suspension in force,
/// when one of `sites` is set: a pool's `main` freezes its other slots only
/// (the second walk's owner test, walk.rs ▸ guarded).
fn owner_test(a: &mut Asm, p: &Program, sites: &[usize], slot: u16, next: &str) {
    let (run, test) = (a.fresh(), a.fresh());
    for (byte, mask) in crate::walk::site_bytes(p, sites) {
        a.op(format!("ld a, [wSuspend + {byte}]"));
        a.op(format!("and {mask}"));
        a.op(format!("jr nz, {test}"));
    }
    a.op(format!("jr {run}"));
    a.label(test);
    a.op("ld a, [wSuspOwner]");
    a.op(format!("cp LOW({})", hex(slot)));
    a.op(format!("jp nz, {next}"));
    a.op("ld a, [wSuspOwner + 1]");
    a.op(format!("cp HIGH({})", hex(slot)));
    a.op(format!("jp nz, {next}"));
    a.label(run);
}
