//! `camera` on the ROM (04 §7 ▸ Camera; leaf hvUY9C): `CAMERA`, which
//! runtime.asm, queue.asm and sprites.asm read, camera.asm's clamp, each
//! scene start's reset and bound, and the bounds by map a chosen map's
//! start reads. A program whose LIR keeps no camera emits none of it, so
//! its bytes are what they were.

use ldh_ir::lir::Program;

use crate::asm::{Asm, hex};

/// The clamp's assembly, embedded in a program with a camera.
pub(crate) const CAMERA: &str = include_str!("camera.asm");

/// `CAMERA` and the scroll registers, before the hardware layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) {
    if p.camera.is_none() {
        return;
    }
    a.op("DEF CAMERA EQU 1");
    a.op("DEF rSCY EQU $FF42");
    a.op("DEF rSCX EQU $FF43");
}

/// Scene `si`'s start: the camera at (0, 0) and the scene's bound in
/// `wCamMax`, from its map: a scene with no map's, its one map's, or, for
/// a map chosen at the start, the chosen handle's (`wMapShown`, which
/// maps.rs's start has stored) from `CamMaxByMap`. `DE` is kept.
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) {
    let Some(cam) = &p.camera else {
        return;
    };
    reset(a, p);
    let bound = match &p.scenes[si].map {
        None => Some(cam.bare_max),
        Some(m) if m.pick.is_none() => m
            .options
            .first()
            .and_then(|o| cam.map_max.get(usize::from(o.map)).copied()),
        Some(_) => None,
    };
    match bound {
        Some([x, y]) => {
            for (i, v) in [x, y].into_iter().enumerate() {
                a.op(format!("ld a, {}", hex(v & 0xFF)));
                a.op(format!("ld [wCamMax + {}], a", 2 * i));
                a.op(format!("ld a, {}", hex(v >> 8)));
                a.op(format!("ld [wCamMax + {}], a", 2 * i + 1));
            }
        }
        None => {
            a.op("ld a, [wMapShown]");
            a.op("ld l, a");
            a.op("ld h, 0");
            a.op("add hl, hl");
            a.op("add hl, hl");
            a.op("ld bc, CamMaxByMap");
            a.op("add hl, bc");
            for i in 0..4 {
                a.op("ld a, [hl+]");
                a.op(format!("ld [wCamMax + {i}], a"));
            }
        }
    }
}

/// The camera at (0, 0), its bound left alone; `A` dies.
pub(crate) fn reset(a: &mut Asm, p: &Program) {
    if p.camera.is_none() {
        return;
    }
    a.op("xor a");
    for i in 0..6 {
        a.op(format!("ld [wCamera + {i}], a"));
    }
}

/// `CamMaxByMap`, each map's bound by handle (x, then y, each a u16), in
/// a program where some scene's map is chosen at its start.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    let Some(cam) = &p.camera else {
        return;
    };
    if !p
        .scenes
        .iter()
        .any(|s| s.map.as_ref().is_some_and(|m| m.pick.is_some()))
    {
        return;
    }
    a.section(file, 1, "camera bounds", "ROM0");
    a.label("CamMaxByMap");
    for [x, y] in &cam.map_max {
        a.op(format!("dw {}, {}", hex(*x), hex(*y)));
    }
}
