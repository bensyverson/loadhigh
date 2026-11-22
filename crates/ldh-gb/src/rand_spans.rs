//! `rand(lo, hi)` with bounds read at run time on the ROM (leaf WDy6qg):
//! the bounds into `C` and `B`, the stream's step (Rand0, or RandHL on a
//! named stream's word), then RandSpan's count as the interpreter takes
//! it, in the bounds' signedness. Embedded only when some `rand` needs it,
//! so a program with constant bounds builds as before.

use ldh_ir::lir::{Op, Operand, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};
use crate::code::{load_byte, store_byte};

pub(crate) const RAND_SPANS: &str = include_str!("rand_spans.asm");

/// Whether some `rand` reads its bounds at run time.
pub(crate) fn any(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| matches!(op, Op::RandSpan { .. }))
}

/// `dst` = `lo` + the next value of the default stream (or the one at
/// `stream`) mod (`hi` − `lo` + 1). Each bound's load keeps `BC` (it
/// kills only `A` and `HL`, calls.rs ▸ spawn), as both steps do.
pub(crate) fn rand(
    a: &mut Asm,
    dst: &Operand,
    lo: &Operand,
    hi: &Operand,
    stream: Option<u16>,
) -> Result<(), EmitError> {
    load_byte(a, lo, 0);
    a.op("ld c, a");
    load_byte(a, hi, 0);
    a.op("ld b, a");
    match stream {
        None => a.op("call Rand0"),
        Some(s) => {
            a.op(format!("ld hl, {}", hex(s)));
            a.op("call RandHL");
        }
    }
    a.op(if lo.ty().signed() {
        "call RandSpanS"
    } else {
        "call RandSpan"
    });
    store_byte(a, dst, 0)
}
