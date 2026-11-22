//! `rand` of a named stream on the ROM (leaf 2pEmZm; patterns.md Errata
//! 236): K12's step and range on the stream's own WRAM word, which
//! ldh-lower places (`wRng_<name>`) and seeds at power-on as a `var`'s
//! start, so the default stream's Rand0 is untouched.

use ldh_ir::lir::{Op, Operand, Program};

use crate::EmitError;
use crate::asm::{Asm, hex};

pub(crate) const RAND_STREAMS: &str = include_str!("rand_streams.asm");

/// Whether some `rand` names a stream, so RandHL is needed.
pub(crate) fn any(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| {
            matches!(
                op,
                Op::Rand {
                    stream: Some(_),
                    ..
                } | Op::RandSpan {
                    stream: Some(_),
                    ..
                }
            )
        })
}

/// K12 on the stream at `stream`: `dst` = `lo` + next mod (`hi` − `lo` +
/// 1).
pub(crate) fn rand(
    a: &mut Asm,
    dst: &Operand,
    lo: u8,
    hi: u8,
    stream: u16,
) -> Result<(), EmitError> {
    let count = (u16::from(hi) - u16::from(lo) + 1) & 0xFF;
    a.op(format!("ld hl, {}", hex(stream)));
    a.op("call RandHL");
    a.op(format!("ld b, {count}"));
    a.op(format!("ld c, {lo}"));
    a.op("call Range");
    crate::code::store_byte(a, dst, 0)
}
