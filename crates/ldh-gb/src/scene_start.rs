//! A scene start's clear of its memory and copy of its `ram` map: four
//! bytes a pass through scene_start.asm, then the one to three left over
//! inline.

use ldh_ir::lir::Program;

use crate::asm::{Asm, hex};

/// scene_start.asm, embedded where a scene clears or copies four bytes or
/// more.
pub(crate) const SCENE_START: &str = include_str!("scene_start.asm");

/// Whether some scene's start calls scene_start.asm.
pub(crate) fn any(p: &Program) -> bool {
    let copies = |map: u8| {
        p.maps
            .get(usize::from(map))
            .is_some_and(|m| m.shadow.is_some() && m.cells.len() >= 4)
    };
    p.scenes.iter().any(|s| {
        s.clear_len >= 4
            || s.map
                .iter()
                .flat_map(|choice| &choice.options)
                .any(|o| copies(o.map))
    })
}

/// A call of `routine` for each run of up to 256 passes over `quads`.
fn passes(a: &mut Asm, quads: usize, routine: &str) {
    let mut left = quads;
    while left > 0 {
        let n = left.min(256);
        a.op(format!("ld b, {}", n % 256));
        a.op(format!("call {routine}"));
        left -= n;
    }
}

/// `len` bytes from `from` zeroed; `A`, `B` and `HL` die.
pub(crate) fn zero(a: &mut Asm, from: u16, len: usize) {
    a.op(format!("ld hl, {}", hex(from)));
    passes(a, len / 4, "ZeroQuads");
    if !len.is_multiple_of(4) {
        if len < 4 {
            a.op("xor a");
        }
        for _ in 0..len % 4 {
            a.op("ld [hl+], a");
        }
    }
}

/// `len` bytes from the label `from` to `to`; `A`, `B`, `DE` and `HL` die.
pub(crate) fn copy(a: &mut Asm, from: &str, to: u16, len: usize) {
    a.op(format!("ld hl, {from}"));
    a.op(format!("ld de, {}", hex(to)));
    passes(a, len / 4, "CopyQuads");
    for _ in 0..len % 4 {
        a.op("ld a, [hl+]");
        a.op("ld [de], a");
        a.op("inc de");
    }
}
