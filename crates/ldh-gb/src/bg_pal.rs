//! `bg.pal` on the ROM (bg_pal.asm; 04 §7 ▸ The background's palette):
//! `BGPAL`, which shadows.asm and queue.asm read, [`Op::BgPal`]'s store,
//! the scene start's identity and, with a fade, the composition, in a
//! program whose LIR lists the palettes `bg.pal` sets. A program with
//! none emits none of it, so its bytes are what they were.
//!
//! [`Op::BgPal`]: ldh_ir::lir::Op::BgPal

use ldh_ir::lir::Program;

use crate::EmitError;
use crate::asm::Asm;

/// The composition's assembly.
pub(crate) const BG_PAL: &str = include_str!("bg_pal.asm");

/// Whether code sets `bg.pal`.
pub(crate) fn any(p: &Program) -> bool {
    !p.palettes.is_empty()
}

/// `BGPAL`, before the hardware layer.
pub(crate) fn constants(a: &mut Asm, p: &Program) {
    if any(p) {
        a.op("DEF BGPAL EQU 1");
    }
}

/// [`ldh_ir::lir::Op::BgPal`]: palette `i`'s BGP byte into `wBgPal`. A
/// palette whose byte the host did not give is refused: no byte is the
/// right one to guess. `A` dies.
pub(crate) fn write(a: &mut Asm, p: &Program, i: usize) -> Result<(), EmitError> {
    let palette = p
        .palettes
        .get(i)
        .ok_or_else(|| EmitError::Lir(format!("no palette {i}")))?;
    let byte = palette.byte.ok_or_else(|| {
        EmitError::Lir(format!(
            "`bg.pal = {}`: the host gave no BGP byte for palette `{}` (gbcli's `assets` answers it)",
            palette.name, palette.name
        ))
    })?;
    a.op(format!("ld a, ${byte:02X}"));
    a.op("ld [wBgPal], a");
    Ok(())
}

/// A scene start: `bg.pal` is the identity before the scene's first tick
/// (04 §7 ▸ The background's palette; ldh-interp lifecycle.rs).
pub(crate) fn scene_start(a: &mut Asm, p: &Program) {
    if any(p) {
        a.op("ld a, $E4");
        a.op("ld [wBgPal], a");
    }
}
