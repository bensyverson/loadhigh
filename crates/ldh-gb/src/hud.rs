//! A scene's `hud top N` (patterns.md Errata 21; 06 ▸ Interrupts ▸ Window
//! and sprites at a split): hud.asm's window split, on when any scene has
//! a HUD, and each scene's split line set at its start.

use ldh_ir::lir::Program;

use crate::EmitError;
use crate::asm::Asm;

/// hud.asm, embedded after the write queue's layer, whose LCDC it reads.
pub(crate) const HUD: &str = include_str!("hud.asm");

/// Whether the program has a HUD to split.
pub(crate) fn any(p: &Program) -> bool {
    p.scenes.iter().any(|s| s.hud_rows > 0 || s.box_top > 0)
}

/// Whether a scene shows a `messages` box down to the last row (patterns.md
/// Errata 112): the window from its first row, no split.
fn boxed(p: &Program) -> bool {
    p.scenes.iter().any(|s| s.box_top > 0)
}

/// `HUD`, which runtime.asm and queue.asm read, when a scene has one, and
/// `HUD_BOX` when one has a box.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    if p.queue.is_none() {
        return Err(EmitError::Lir("a HUD with no write queue's layer".into()));
    }
    if p.scenes.iter().any(|s| s.hud_rows > 18) {
        return Err(EmitError::Lir("a HUD past the screen's 18 rows".into()));
    }
    a.op("DEF HUD EQU 1");
    if boxed(p) {
        a.op("DEF HUD_BOX EQU 1");
    }
    Ok(())
}

/// Scene `si`'s split line at its start: 8N − 1, or 0 for no HUD.
pub(crate) fn scene_start(a: &mut Asm, p: &Program, si: usize) {
    if !any(p) {
        return;
    }
    let n = u16::from(p.scenes[si].hud_rows);
    a.op(format!("ld a, {}", if n == 0 { 0 } else { 8 * n - 1 }));
    a.op("ldh [hHudLyc], a");
    if boxed(p) {
        a.op(format!("ld a, {}", 8 * u16::from(p.scenes[si].box_top)));
        a.op("ldh [hHudBox], a");
    }
}
