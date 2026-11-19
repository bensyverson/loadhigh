//! 06 ▸ Interrupts step 2's register shadows (shadows.asm): `SHADOWS`,
//! which runtime.asm and queue.asm read, and the block itself, in a
//! program with a shadowed register. Today that is SCX and SCY with a
//! camera; a program with none emits none of it, so its bytes are what
//! they were.

use ldh_ir::lir::Program;

use crate::asm::Asm;

/// The block's assembly.
pub(crate) const SHADOWS: &str = include_str!("shadows.asm");

/// Whether the program has a shadowed register.
pub(crate) fn any(p: &Program) -> bool {
    p.camera.is_some()
}

/// `SHADOWS`, before the hardware layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) {
    if any(p) {
        a.op("DEF SHADOWS EQU 1");
    }
}
