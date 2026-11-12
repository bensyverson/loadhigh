//! Binary arithmetic's operators, errors and exact operations on raw
//! values, each operation's rounding from 04 ▸ 6's rounding table. Which
//! types meet, and in what type, is [`crate::one_type`]'s (the hard line).

use crate::scalar::{Scalar, Value};

/// A binary operator whose operands meet in one type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    /// `&`, `|`, `^`: integers only, in the operands' one type (open
    /// question 50).
    BitAnd,
    BitOr,
    BitXor,
}

impl BinOp {
    /// A comparison, which yields `bool`.
    pub const fn compares(self) -> bool {
        matches!(
            self,
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne
        )
    }

    /// `&`, `|` or `^`, which take integers only.
    pub const fn bitwise(self) -> bool {
        matches!(self, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor)
    }
}

/// A saturating operator, `+|` or `-|`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SatOp {
    Add,
    Sub,
}

/// Why an operation has no result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArithError {
    /// Integer or fixed-point division or `%` by zero: the interpreter
    /// stops with an error (04 ▸ 6, integer `/`).
    DivisionByZero,
    /// The hard line's D-MIXED-TYPES: two different numeric types meet,
    /// named in operand order ([`crate::one_type`]).
    MixedTypes { a: Scalar, b: Scalar },
    /// An integer `+`, `-`, `*`, unary `-` or `/` whose result does not fit
    /// its type: the interpreter stops with a debug check, and `wrapped` is
    /// what the ROM computes ([`crate::one_type`]; rulings ▸ Fifty-second
    /// round 1, question 400).
    Overflow { wrapped: Value },
    /// `%` on fixed point, which 04 ▸ 6 does not define.
    RemOnFixed,
    /// `bool` with anything but `bool`, or `bool` under an operator other
    /// than `==` and `!=`.
    NotNumeric,
    /// A bitwise operator on fixed point (open question 50).
    NotInteger,
}

/// Whether `x op y` holds, for a comparison; None for any other operator.
pub(crate) fn compare(op: BinOp, x: i128, y: i128) -> Option<bool> {
    Some(match op {
        BinOp::Lt => x < y,
        BinOp::Le => x <= y,
        BinOp::Gt => x > y,
        BinOp::Ge => x >= y,
        BinOp::Eq => x == y,
        BinOp::Ne => x != y,
        _ => return None,
    })
}

/// `x op y` on two raw values of `t`, before wrapping to `t` (a comparison
/// is 1 or 0).
pub(crate) fn exact(op: BinOp, x: i128, y: i128, t: Scalar) -> Result<i128, ArithError> {
    Ok(match op {
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne => {
            i128::from(compare(op, x, y) == Some(true))
        }
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        // Fixed point: the full product shifted right arithmetically, so
        // it floors.
        BinOp::Mul => (x * y) >> t.frac(),
        // Fixed point: (a << 8) / b, truncating.
        BinOp::Div => trunc_div(x << t.frac(), y)?,
        BinOp::Rem if t.fixed() => return Err(ArithError::RemOnFixed),
        BinOp::Rem => x - trunc_div(x, y)? * y,
        // Two's complement in i128 agrees with the one type's own bits
        // once wrapped.
        BinOp::BitAnd => x & y,
        BinOp::BitOr => x | y,
        BinOp::BitXor => x ^ y,
    })
}

/// Division truncating toward zero, so `%` takes the dividend's sign.
fn trunc_div(x: i128, y: i128) -> Result<i128, ArithError> {
    if y == 0 {
        return Err(ArithError::DivisionByZero);
    }
    // i128 division truncates toward zero, and no operand here is near
    // i128's bounds.
    Ok(x / y)
}
