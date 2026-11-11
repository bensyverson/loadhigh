//! The common type of two typed numbers, from ldh-tables, which owns 04
//! §6's rows for both executors and the checker (leaf `BrXUtN`): this file
//! only translates between the checker's types and the tables' scalars.

use ldh_tables::{ArithError as TableError, BinOp, Scalar};

use crate::ty::{Arith, ArithError, IntTy, Ty};

/// The common type of `a op b`, two typed numbers, by ldh-tables' rows;
/// Unknown where a side is no number or the table gives none (`%` or a
/// bitwise operator on fixed point, refused before this).
pub(crate) fn common(op: Arith, a: &Ty, b: &Ty) -> Result<Ty, ArithError> {
    let (Some(x), Some(y)) = (scalar(a), scalar(b)) else {
        return Ok(Ty::Unknown);
    };
    let Some(table_op) = table_op(op) else {
        return typed(ldh_tables::saturating_common(x, y), a, b);
    };
    let t = ldh_tables::common(table_op, x, y);
    // `%` on fixed point has a common type by the first table, and no
    // operation (ldh-tables' RemOnFixed).
    if op == Arith::Rem && t.is_ok_and(Scalar::fixed) {
        return Ok(Ty::Unknown);
    }
    typed(t, a, b)
}

/// Whether ldh-tables' row for `a op b`, two typed numbers, widens past
/// both and is held to 32 bits; false where a side is no number.
pub(crate) fn capped(op: Arith, a: &Ty, b: &Ty) -> bool {
    match (scalar(a), scalar(b), table_op(op)) {
        (Some(x), Some(y), Some(op)) => ldh_tables::capped(op, x, y),
        _ => false,
    }
}

/// The table's operator for `op`; None for a saturating one, whose rows
/// are [`ldh_tables::saturating_common`]'s.
fn table_op(op: Arith) -> Option<BinOp> {
    Some(match op {
        Arith::Add => BinOp::Add,
        Arith::Sub => BinOp::Sub,
        Arith::Mul => BinOp::Mul,
        Arith::Div => BinOp::Div,
        Arith::Rem => BinOp::Rem,
        Arith::BitAnd => BinOp::BitAnd,
        Arith::BitOr => BinOp::BitOr,
        Arith::BitXor => BinOp::BitXor,
        Arith::Saturating => return None,
    })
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

/// The table's answer for `a` and `b` as the checker's: a type, or
/// D-MIXED-WIDTH naming the integer and the fixed-point operand.
fn typed(t: Result<Scalar, TableError>, a: &Ty, b: &Ty) -> Result<Ty, ArithError> {
    match t {
        Ok(s) => Ok(of_scalar(s)),
        Err(TableError::MixedWidth { .. }) => {
            let (int, fixed) = if matches!(a, Ty::Fx | Ty::Px) {
                (b, a)
            } else {
                (a, b)
            };
            Err(ArithError::MixedWidth {
                int: int.clone(),
                fixed: fixed.clone(),
            })
        }
        Err(_) => Ok(Ty::Unknown),
    }
}
