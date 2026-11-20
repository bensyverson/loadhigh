//! Arithmetic rules: the common type of `l op r` (03 ▸ Arithmetic),
//! D-MIXED-WIDTH, D-NEGATE-UNSIGNED, and bitwise operators on integers only
//! (04 §6).

use ldh_syntax::ast::BinOp;

use crate::ty::{Arith, IntTy};

/// D-LITERAL-RANGE's remedy for integer literal `value`, which integer
/// type `ty` does not hold, at `place`: the smallest integer type holding
/// both, never the catalog's `px` (review rv34 F7), or the bound `ty`
/// holds (diagnostics audit ▸ Part 1); a value `ty` holds where no 32-bit
/// type holds both.
pub(crate) fn int_range_remedy(value: i64, ty: IntTy, place: &str) -> String {
    match crate::literal_locals::int_holding(value.min(ty.min()), value.max(ty.max())) {
        Some(t) if value > ty.max() => {
            format!("use {t} for {place}, or write a value up to {}", ty.max())
        }
        Some(t) => format!("use {t} for {place}, or write a value down to {}", ty.min()),
        None => format!("write a value {ty} holds"),
    }
}

/// The arithmetic operator `op` is, if it is one whose result type 04 §6
/// defines by the common type (not a shift, a range, a comparison or a
/// saturating operator). A wrap, `+%`, is typed as its plain operator
/// until the hard line's typing (rulings ▸ Fifty-second round 1).
pub(crate) fn arith_of(op: BinOp) -> Option<Arith> {
    Some(match op {
        BinOp::Add | BinOp::WrapAdd => Arith::Add,
        BinOp::Sub | BinOp::WrapSub => Arith::Sub,
        BinOp::Mul | BinOp::WrapMul => Arith::Mul,
        BinOp::Div => Arith::Div,
        BinOp::Rem => Arith::Rem,
        BinOp::BitAnd => Arith::BitAnd,
        BinOp::BitOr => Arith::BitOr,
        BinOp::BitXor => Arith::BitXor,
        _ => return None,
    })
}
