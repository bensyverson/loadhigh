//! The one type of two typed numbers, from ldh-tables' hard-line rows
//! (`one_type`; rulings ▸ Fifty-second round 1 to 4), which serve both
//! executors and the checker (leaf `BrXUtN`): this file only translates
//! between the checker's types and the tables' scalars.

use ldh_tables::{ArithError as TableError, BinOp, Scalar, one_type};

use crate::ty::{Arith, ArithError, IntTy, Ty};

/// The type of `a op b`, two typed numbers, by ldh-tables' rows: their
/// one type (`fx` with `px` is `px`), or D-MIXED-TYPES naming both; Unknown
/// where a side is no number or the table gives none (`%` or a bitwise
/// operator on fixed point, refused before this).
pub(crate) fn common(op: Arith, a: &Ty, b: &Ty) -> Result<Ty, ArithError> {
    let (Some(x), Some(y)) = (scalar(a), scalar(b)) else {
        return Ok(Ty::Unknown);
    };
    let t = one_type::common(table_op(op), x, y);
    // `%` on fixed point has a type by the rows, and no operation
    // (ldh-tables' RemOnFixed).
    if op == Arith::Rem && t.is_ok_and(Scalar::fixed) {
        return Ok(Ty::Unknown);
    }
    match t {
        Ok(s) => Ok(of_scalar(s)),
        Err(TableError::MixedTypes { .. }) => Err(ArithError::Mixed {
            a: a.clone(),
            b: b.clone(),
        }),
        Err(_) => Ok(Ty::Unknown),
    }
}

/// The table's operator for `op`: a saturating operator meets its operands
/// as `+` does, and a comparison as `<`.
fn table_op(op: Arith) -> BinOp {
    match op {
        Arith::Add | Arith::Saturating => BinOp::Add,
        Arith::Sub => BinOp::Sub,
        Arith::Mul => BinOp::Mul,
        Arith::Div => BinOp::Div,
        Arith::Rem => BinOp::Rem,
        Arith::BitAnd => BinOp::BitAnd,
        Arith::BitOr => BinOp::BitOr,
        Arith::BitXor => BinOp::BitXor,
        Arith::Compare => BinOp::Lt,
    }
}

/// A number type as ldh-tables names it; None for any other type.
fn scalar(t: &Ty) -> Option<Scalar> {
    Some(match t {
        Ty::Int(IntTy { signed, bits }) => match (signed, bits) {
            (false, 8) => Scalar::U8,
            (true, 8) => Scalar::I8,
            (false, 16) => Scalar::U16,
            (true, 16) => Scalar::I16,
            (false, _) => Scalar::U32,
            (true, _) => Scalar::I32,
        },
        Ty::Fx => Scalar::Fx,
        Ty::Px => Scalar::Px,
        _ => return None,
    })
}

/// The type of an ldh-tables number type.
fn of_scalar(s: Scalar) -> Ty {
    match s {
        Scalar::Fx => Ty::Fx,
        Scalar::Px => Ty::Px,
        Scalar::Bool => Ty::Bool,
        s => Ty::Int(IntTy::new(s.signed(), s.bits() as u8)),
    }
}
