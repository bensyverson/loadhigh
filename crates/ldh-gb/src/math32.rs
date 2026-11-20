//! Four-byte `*`, `/` and `%` through math32.asm (patterns.md Errata 153,
//! 154): a `Bin` of `Mul`, `Div` or `Rem` whose destination is fixed
//! point or wider than two bytes. Each operand goes into its four-byte
//! word extended by its own type (a sign or zeros: `fx` beside `px`, 04
//! §6's one mixed pair, widens exactly), a fixed-point dividend shifted
//! left a byte first; the result's bytes come from bit 8 of a fixed-point
//! product, else from bit 0.

use ldh_ir::lir::{Arith, Op, Operand, Program};

use crate::EmitError;
use crate::asm::Asm;
use crate::code::{byte_of, load_byte, store_byte, width};

/// math32.asm, embedded where [`wide`] holds.
pub(crate) const MATH32: &str = include_str!("math32.asm");

/// Whether `Bin { op, dst, .. }` is this file's: a fixed-point `*` or `/`,
/// or a `*`, `/` or `%` wider than two bytes.
pub(crate) fn is_wide(op: Arith, dst: &Operand) -> bool {
    matches!(op, Arith::Mul | Arith::Div | Arith::Rem) && (dst.ty().fixed() || width(dst) > 2)
}

/// Whether the program has a [`is_wide`] `Bin`, so needs math32.asm.
pub(crate) fn wide(p: &Program) -> bool {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
        .any(|op| matches!(op, Op::Bin { op, dst, .. } if is_wide(*op, dst)))
}

/// `dst = x op b` for an [`is_wide`] `op`.
pub(crate) fn bin(
    a: &mut Asm,
    op: Arith,
    dst: &Operand,
    x: &Operand,
    b: &Operand,
) -> Result<(), EmitError> {
    let fixed = dst.ty().fixed();
    if op == Arith::Rem && fixed {
        // 04 §6 defines no fixed-point `%`; the checker refuses it.
        return Err(EmitError::NoRow(format!("a fixed-point Rem {dst:?}")));
    }
    let signed = dst.ty().signed();
    // A fixed-point quotient divides the dividend shifted left 8 bits.
    let up = u16::from(fixed && op == Arith::Div);
    word(a, x, "hM32A", up);
    word(a, b, "hM32B", 0);
    let (routine, from, skip) = match op {
        Arith::Mul => (
            if signed { "Mul32S" } else { "Mul32" },
            "hM32A",
            u16::from(fixed),
        ),
        Arith::Div => (if signed { "Div32S" } else { "Div32" }, "hM32A", 0),
        _ => (if signed { "Div32S" } else { "Div32" }, "hM32R", 0),
    };
    a.op(format!("call {routine}"));
    for i in 0..width(dst) {
        a.op(format!("ldh a, [{from} + {}]", i + skip));
        store_byte(a, dst, i)?;
    }
    Ok(())
}

/// `o` into the four bytes at `word`, moved up `up` bytes (zeros below),
/// and extended above by its sign when its type is signed, else by zeros.
fn word(a: &mut Asm, o: &Operand, word: &str, up: u16) {
    let n = width(o);
    for i in 0..up {
        a.op("xor a");
        a.op(format!("ldh [{word} + {i}], a"));
    }
    let top = up + n.min(4 - up);
    for i in up..top {
        load_byte(a, o, i - up);
        a.op(format!("ldh [{word} + {i}], a"));
    }
    if top == 4 {
        return;
    }
    match o {
        // A constant's own bits carry its extension.
        Operand::Imm { value, .. } => {
            for i in top..4 {
                a.op(format!("ld a, {}", byte_of(*value, i - up)));
                a.op(format!("ldh [{word} + {i}], a"));
            }
        }
        _ => {
            if o.ty().signed() {
                // A holds the top byte: its sign bit into carry, then 0 or $FF.
                a.op("add a");
                a.op("sbc a");
            } else {
                a.op("xor a");
            }
            for i in top..4 {
                a.op(format!("ldh [{word} + {i}], a"));
            }
        }
    }
}
