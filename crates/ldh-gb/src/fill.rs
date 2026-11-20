//! `clear(bg)` and `clear(fixed)` on the ROM (patterns.md Errata 230):
//! LIR's `FillRows`, each row one fill record on the write queue's
//! visible lane (queue.asm ▸ QAppendFill, under `QUEUE_FILL`), through
//! fill.asm's loop.

use ldh_ir::lir::{BLANK_TILE, FIRST_GLYPH, Op, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};

/// fill.asm, embedded after the write queue's layer.
pub(crate) const FILL: &str = include_str!("fill.asm");

/// Whether the program clears a layer.
pub(crate) fn any(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| matches!(op, Op::FillRows { .. }))
}

/// `QUEUE_FILL`, which turns on queue.asm's fill record, where a layer is
/// cleared.
pub(crate) fn constants(a: &mut Asm, p: &Program) -> Result<(), EmitError> {
    if !any(p) {
        return Ok(());
    }
    if p.queue.is_none() {
        return Err(EmitError::Lir(
            "a `clear` with no write queue's layer".into(),
        ));
    }
    a.op("DEF QUEUE_FILL EQU 1");
    Ok(())
}

/// The cell a clear leaves: the game font's space, else the blank tile.
fn space(p: &Program) -> u8 {
    p.font
        .iter()
        .position(|&c| c == ' ')
        .and_then(|n| u8::try_from(n).ok())
        .map_or(BLANK_TILE, |n| FIRST_GLYPH + n)
}

/// `FillRows`: `rows` rows from `address`, `length` cells each.
pub(crate) fn rows(
    a: &mut Asm,
    p: &Program,
    address: u16,
    length: u8,
    rows: u8,
    allow_tear: bool,
) -> Result<(), EmitError> {
    let max = p.queue.as_ref().map_or(0, |q| q.records.fill_max);
    if length == 0 || u16::from(length) > max || rows == 0 {
        return Err(EmitError::Lir(format!(
            "a fill of {rows} rows of {length} cells (each 1 to {max})"
        )));
    }
    // Every row starts a map row (32 cells) after the last, so each stays
    // within its page when the first stays within its map row.
    let last = u32::from(address) + 32 * (u32::from(rows) - 1);
    if (address & 0x1F) + u16::from(length) > 32 || last + u32::from(length) > 0x10000 {
        return Err(EmitError::Lir(format!(
            "a fill row from {} crossing a page",
            hex(address)
        )));
    }
    if allow_tear {
        a.op("call TearOptIn");
    }
    a.op(format!("ld a, {}", space(p)));
    a.op(format!("ld hl, {}", hex(address)));
    a.op(format!(
        "ld bc, {}",
        hex(u16::from(length) << 8 | u16::from(rows))
    ));
    a.op("call FillRows");
    Ok(())
}
