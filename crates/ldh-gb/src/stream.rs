//! The camera streamer on the ROM (05 ▸ Camera and streaming, Revision
//! 567; leaf PScoJV; Revision 1368): stream.asm, its constants and each
//! map's last ring start and cell size (`StreamMaps`), from the LIR's
//! [`Stream`], which the lowering takes from ldh-target's stream.rs, and
//! each scene start's reset. A program whose LIR keeps no streamer emits
//! none of it, so its bytes are what they were.

use ldh_ir::lir::{Program, Stream};

use crate::EmitError;
use crate::asm::{Asm, hex};

/// The streamer's assembly, embedded in a program with one.
pub(crate) const STREAM: &str = include_str!("stream.asm");

/// The program's streamer, if it keeps one.
pub(crate) fn stream(p: &Program) -> Option<&Stream> {
    p.camera.as_ref()?.stream.as_ref()
}

/// `STREAM` and the figures stream.asm reads, before the hardware layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    let Some(s) = stream(p) else {
        return Ok(());
    };
    if !s.tile_px.is_power_of_two() {
        return Err(EmitError::Lir(format!("a tile of {} pixels", s.tile_px)));
    }
    a.op("DEF STREAM EQU 1");
    a.op(format!("DEF RING_LEN EQU {}", s.ring));
    a.op(format!("DEF RING_BEHIND EQU {}", s.behind));
    a.op(format!("DEF TILE_SHIFT EQU {}", s.tile_px.trailing_zeros()));
    a.op("DEF RING_BEHIND_PX EQU RING_BEHIND << TILE_SHIFT");
    a.op(format!("DEF DUE_CAP EQU {}", s.due));
    a.op(format!("DEF STREAM_MAP0 EQU {}", hex(s.origin)));
    if s.maps.iter().flatten().any(|m| m.cell == 2) {
        a.op("DEF STREAM16 EQU 1");
    }
    Ok(())
}

/// Scene `si`'s start, after the camera's: the handle of the map it
/// shows ($FF for none; a chosen map's from `wMapShown`, which maps.rs's
/// start has stored) and its `allow tear`, to `StreamStart`. DE is kept.
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) {
    let Some(s) = stream(p) else {
        return;
    };
    match &p.scenes[si].map {
        None => a.op("ld a, $FF"),
        Some(m) if m.pick.is_none() => a.op(format!(
            "ld a, {}",
            m.options.first().map_or(0xFF, |o| o.map)
        )),
        Some(_) => a.op("ld a, [wMapShown]"),
    }
    a.op(format!(
        "ld b, {}",
        u8::from(s.tear.get(si).copied().unwrap_or(false))
    ));
    a.op("call StreamStart");
}

/// `StreamMaps`: each map's last ring start on each axis, in its own cells
/// ($FF on an axis it is not ringed along or for a map no scene streams),
/// and its cell side in hardware tiles.
pub(crate) fn data(a: &mut Asm, p: &Program, file: &str) {
    let Some(s) = stream(p) else {
        return;
    };
    a.section(file, 1, "stream maps", "ROM0");
    a.label("StreamMaps:");
    for h in 0..p.maps.len() {
        let m = s.maps.get(h).copied().flatten();
        let [x, y] = m.map_or([None, None], |m| m.last);
        a.op(format!(
            "db {}, {}, {}",
            x.map_or(0xFF, u16::from),
            y.map_or(0xFF, u16::from),
            m.map_or(1, |m| m.cell),
        ));
    }
}
