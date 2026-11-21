//! 06 ▸ Interrupts step 2's register shadows (shadows.asm): `SHADOWS`,
//! which runtime.asm and queue.asm read, and the block itself, in a
//! program with a shadowed register: SCX and SCY with a camera, and the
//! palettes with a fade (fade.rs) or `bg.pal` (bg_pal.rs). A program with none emits none of it,
//! so its bytes are what they were.

use ldh_ir::lir::Program;

use crate::EmitError;
use crate::asm::Asm;

/// The block's assembly.
pub(crate) const SHADOWS: &str = include_str!("shadows.asm");

/// Whether the program has a shadowed register.
pub(crate) fn any(p: &Program) -> bool {
    p.camera.is_some() || crate::fade::any(p) || crate::raster::any(p) || crate::bg_pal::any(p)
}

/// `SHADOWS`, before the hardware layer. Both of the block's callers
/// (runtime.asm's VBlank step 2, queue.asm ▸ FlushPublished) are the
/// write queue's, so a shadowed register in a program with no queue would
/// never be written: refused (review rv147 F2, rv149 F2).
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if any(p) {
        if p.queue.is_none() {
            return Err(EmitError::Lir(
                "a register shadow (a camera, a fade or `bg.pal`) with no write queue to publish it".into(),
            ));
        }
        a.op("DEF SHADOWS EQU 1");
    }
    Ok(())
}
