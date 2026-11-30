//! A starved stream's frame on the ROM (starve.asm; 04 §7 ▸ Sprite parts; ▸
//! Tile data under `seamless`): shared by the sprite parts' stream and a
//! seamless change's tileset stream, and embedded in a program with either.

use ldh_ir::lir::Program;

use crate::asm::Asm;

/// The routine's assembly.
pub(crate) const STARVE: &str = include_str!("starve.asm");

/// Whether the program has a stream that can starve.
pub(crate) fn any(p: &Program) -> bool {
    crate::parts::any(p) || crate::tile_scopes::streams(p)
}

/// The count the streams' routines read, before the hardware layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) {
    if any(p) {
        a.op(format!(
            "DEF STREAM_STARVE EQU {}",
            ldh_tables::STREAM_STARVE_TICKS
        ));
    }
}

/// The routine, after both streams' files.
pub(crate) fn embed(a: &mut Asm, p: &Program) {
    if any(p) {
        crate::embed(a, STARVE);
    }
}
