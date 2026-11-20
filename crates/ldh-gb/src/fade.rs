//! A fade on the ROM (fade.asm; patterns.md Errata 81): `FADE`, which
//! runtime.asm and shadows.asm read, the fade step, and [`Op::Fade`]'s
//! start, in a program whose LIR holds a fade. A program with none emits
//! none of it, so its bytes are what they were.

use ldh_ir::lir::{Fading, Op, Program};

use crate::asm::Asm;

/// The step's assembly.
pub(crate) const FADE: &str = include_str!("fade.asm");

/// Whether any script starts a fade.
pub(crate) fn any(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .any(|op| matches!(op, Op::Fade { .. } | Op::Shade(_)))
        || crate::seamless::fades(p)
}

/// A scene start in a program whose `await fade` shades the palettes and
/// that has no cut (whose start does this, cut.asm ▸ CutSceneStart): its
/// palettes start as the identity (04 §7; ldh-interp lifecycle.rs).
pub(crate) fn scene_start(a: &mut Asm, p: &Program) {
    if any(p) && !crate::cuts::any(p) {
        // A seamless start keeps the fading palettes: it is a step of
        // the change (seamless.asm ▸ SeamStart sets `loading` first).
        let kept = a.fresh();
        if crate::seamless::any(p) {
            a.op("ld a, [wLoading]");
            a.op("and a");
            a.op(format!("jr nz, {kept}"));
        }
        a.op("ld a, $E4");
        a.op("ldh [hPal], a");
        if crate::seamless::any(p) {
            a.label(kept);
        }
    }
}

/// `FADE`, before the hardware layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) {
    if any(p) {
        a.op("DEF FADE EQU 1");
    }
}

/// [`Op::Fade`]: the fade's way and length, its sum and level from 0.
/// `A` dies.
pub(crate) fn start(a: &mut Asm, way: Fading, n: u16) {
    a.op(match way {
        Fading::Out => "ld a, FADE_OUT",
        Fading::In => "ld a, FADE_IN",
    });
    a.op("ldh [hFadeWay], a");
    a.op(format!("ld a, {}", n & 0xFF));
    a.op("ldh [hFadeN], a");
    a.op(format!("ld a, {}", n >> 8));
    a.op("ldh [hFadeN + 1], a");
    a.op("xor a");
    a.op("ldh [hFadeSum], a");
    a.op("ldh [hFadeSum + 1], a");
    a.op("ldh [hFadeLevel], a");
}
