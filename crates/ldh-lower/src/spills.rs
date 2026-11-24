//! Temporaries past the eight HRAM bytes (patterns.md §1's `hT0`…`hT7`,
//! LIR's [`TEMP_BYTES`]). The lowering numbers temporaries on past them;
//! once every script and routine is lowered, each one's bytes from
//! [`TEMP_BYTES`] up become a static spill area of its own in WRAM, as 06
//! ▸ Frames gives every routine a static frame: its temporaries there are
//! [`Operand::Abs`] places. That holds because each area has one user at
//! a time: a routine's activations never overlap (the call graph is
//! acyclic, 04 §5), and a script's code runs from its entry to its next
//! wait without being entered again (D-EVENT-CYCLE keeps an `emit` from
//! reaching a handler that is running, and two slots of one kind run its
//! script one after the other), while no temporary is live across a wait.
//! A call or an `emit` keeps only the HRAM bytes (`live_temps` at most
//! eight): a spilled byte is in its own script's or routine's area, which
//! the callee or the entered handler never writes.

use ldh_ir::lir::{Operand, Symbol, TEMP_BYTES};

use crate::LowerError;
use crate::code::ScriptCode;
use crate::statics::{overrun, place_whole};

/// The bytes of temporaries `c` numbers, from `Tmp` 0.
fn temp_bytes(c: &mut ScriptCode) -> u16 {
    let mut n = 0u16;
    for b in &mut c.blocks {
        b.operands_mut(&mut |o| {
            if let Operand::Tmp { index, ty } = *o {
                n = n.max(u16::from(index) + ty.bytes() as u16);
            }
        });
    }
    n
}

/// Gives each of `code`'s scripts and routines that numbers temporaries
/// past [`TEMP_BYTES`] a spill area from `*at`, named in `symbols` by its
/// index in `code`, and rewrites those temporaries into it. An area past
/// the address space is an overrun; one may cross a page since Errata 418,
/// as a frame may, and its temporaries are reached by `Abs` addresses
/// (review rv239).
pub(crate) fn place_spills(
    code: &mut [ScriptCode],
    at: &mut u16,
    page: crate::statics::Pages,
    symbols: &mut Vec<Symbol>,
) -> Result<(), LowerError> {
    for (i, c) in code.iter_mut().enumerate() {
        let bytes = temp_bytes(c);
        let Some(spill) = bytes.checked_sub(u16::from(TEMP_BYTES)).filter(|&n| n > 0) else {
            continue;
        };
        let base = place_whole(at, spill, page).ok_or_else(overrun)?;
        symbols.push(Symbol {
            name: format!("wSpill{i}"),
            address: base,
            bytes: spill,
        });
        for b in &mut c.blocks {
            b.operands_mut(&mut |o| {
                if let Operand::Tmp { index, ty } = *o
                    && index >= TEMP_BYTES
                {
                    let address = base + u16::from(index - TEMP_BYTES);
                    *o = Operand::Abs { address, ty };
                }
            });
        }
    }
    Ok(())
}
