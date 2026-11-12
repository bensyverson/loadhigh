//! The hard line (rulings ▸ Fifty-second round 1 to 4, question 384): two
//! numbers that meet in an operator are one type, and the result is that
//! type. Any two different numeric types are [`ArithError::MixedTypes`],
//! except `fx` with `px`, which is `px` (and so `v2` with `vel2` is a `v2`,
//! componentwise); integers of any two types compare by exact value; an
//! integer `+`, `-`, `*`, unary `-` or `/` whose result does not fit is
//! [`ArithError::Overflow`], carrying the wrapped value the ROM computes;
//! `+% -% *%` wrap on purpose.
//!
//! Built beside the crate's root rows ([`crate::common`] and friends), which
//! ldh-check and ldh-interp call until their leaves move; nothing here widens
//! (plan project/2026-11-11-hard-line-plan.md).

use crate::arith::{ArithError, BinOp, SatOp, compare, exact};
use crate::convert::convert;
use crate::scalar::{Scalar, Value};

/// A wrapping operator, `+%`, `-%` or `*%`: a wrap meant on purpose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WrapOp {
    Add,
    Sub,
    Mul,
}

impl WrapOp {
    /// The plain operator whose value this one wraps instead of checking.
    pub const fn plain(self) -> BinOp {
        match self {
            WrapOp::Add => BinOp::Add,
            WrapOp::Sub => BinOp::Sub,
            WrapOp::Mul => BinOp::Mul,
        }
    }
}

/// The type `a op b` yields: the operands' one type, `bool` for a
/// comparison, or why the pair does not meet.
pub fn common(op: BinOp, a: Scalar, b: Scalar) -> Result<Scalar, ArithError> {
    if op.compares() && a.integer() && b.integer() {
        return Ok(Scalar::Bool);
    }
    let t = meet(op, a, b)?;
    Ok(if op.compares() { Scalar::Bool } else { t })
}

/// The one type both operands are computed in: rules 2 to 4, and `bool`
/// only with `bool` under `==` and `!=`.
fn meet(op: BinOp, a: Scalar, b: Scalar) -> Result<Scalar, ArithError> {
    use Scalar::*;
    if a == Bool || b == Bool {
        let equality = matches!(op, BinOp::Eq | BinOp::Ne);
        return if a == b && equality {
            Ok(Bool)
        } else {
            Err(ArithError::NotNumeric)
        };
    }
    if op.bitwise() && (a.fixed() || b.fixed()) {
        return Err(ArithError::NotInteger);
    }
    match (a, b) {
        _ if a == b => Ok(a),
        (Fx, Px) | (Px, Fx) => Ok(Px),
        _ => Err(ArithError::MixedTypes { a, b }),
    }
}

/// `a op b` under the hard line. A comparison is by exact value; an integer
/// `+`, `-`, `*` or `/` that does not fit reports [`ArithError::Overflow`];
/// fixed point wraps unchecked (question 399 is open).
pub fn binop(op: BinOp, a: Value, b: Value) -> Result<Value, ArithError> {
    let t = common(op, a.ty(), b.ty())?;
    if op.compares() {
        // Every legal pair holds its value in raw units both sides share:
        // integers, `bool`, or 256ths for `fx` and `px`.
        let holds = compare(op, a.raw().into(), b.raw().into());
        return Ok(Value::bool(holds == Some(true)));
    }
    let r = exact(op, raw_in(a, t), raw_in(b, t), t)?;
    let checked = matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div);
    if checked && t.integer() {
        fits(r, t)
    } else {
        Ok(Value::new_wide(r, t))
    }
}

/// `a +% b`, `a -% b` or `a *% b`: the plain operator's value wrapped to the
/// one type, with no overflow report.
pub fn wrapping(op: WrapOp, a: Value, b: Value) -> Result<Value, ArithError> {
    let t = common(op.plain(), a.ty(), b.ty())?;
    let r = exact(op.plain(), raw_in(a, t), raw_in(b, t), t)?;
    Ok(Value::new_wide(r, t))
}

/// `a +| b` or `a -| b`, clamped to the one type's bounds.
pub fn saturating(op: SatOp, a: Value, b: Value) -> Result<Value, ArithError> {
    let plain = match op {
        SatOp::Add => BinOp::Add,
        SatOp::Sub => BinOp::Sub,
    };
    let t = common(plain, a.ty(), b.ty())?;
    let r = exact(plain, raw_in(a, t), raw_in(b, t), t)?;
    let clamped = r.clamp(i128::from(t.lo()), i128::from(t.hi()));
    Ok(Value::new_wide(clamped, t))
}

/// `-v`: an integer whose negation does not fit (a signed minimum, or any
/// unsigned value but 0) reports [`ArithError::Overflow`] (question 400,
/// provisional); fixed point wraps.
pub fn neg(v: Value) -> Result<Value, ArithError> {
    let t = v.ty();
    if t == Scalar::Bool {
        return Err(ArithError::NotNumeric);
    }
    let r = -i128::from(v.raw());
    if t.integer() {
        fits(r, t)
    } else {
        Ok(Value::new_wide(r, t))
    }
}

/// The larger of two values of one type.
pub fn max(a: Value, b: Value) -> Result<Value, ArithError> {
    extreme(a, b, BinOp::Gt)
}

/// The smaller of two values of one type.
pub fn min(a: Value, b: Value) -> Result<Value, ArithError> {
    extreme(a, b, BinOp::Lt)
}

fn extreme(a: Value, b: Value, keep_a: BinOp) -> Result<Value, ArithError> {
    // Rule 6 holds `min` and `max` to one type, comparisons' exception
    // aside, so the pair meets as an arithmetic operator's would.
    let t = meet(BinOp::Add, a.ty(), b.ty())?;
    let (x, y) = (convert(a, t), convert(b, t));
    let keep = compare(keep_a, x.raw().into(), y.raw().into()) == Some(true);
    Ok(if keep { x } else { y })
}

/// `x op= e`, exactly `x = x op e`: `e` is not converted, and a result of
/// another type than `x`'s (an `fx` place given `fx + px`, which is `px`)
/// is [`ArithError::MixedTypes`] naming the place's type and `e`'s.
pub fn compound(op: BinOp, x: Value, e: Value) -> Result<Value, ArithError> {
    into_place(x, e, binop(op, x, e))
}

/// `x +%= e`, `x -%= e` or `x *%= e`, as [`compound`] for [`wrapping`].
pub fn compound_wrapping(op: WrapOp, x: Value, e: Value) -> Result<Value, ArithError> {
    into_place(x, e, wrapping(op, x, e))
}

/// `x +|= e` or `x -|= e`, as [`compound`] for [`saturating`].
pub fn compound_saturating(op: SatOp, x: Value, e: Value) -> Result<Value, ArithError> {
    into_place(x, e, saturating(op, x, e))
}

fn into_place(x: Value, e: Value, r: Result<Value, ArithError>) -> Result<Value, ArithError> {
    let wrong = |t: Scalar| t != x.ty();
    match r {
        Ok(v) if wrong(v.ty()) => Err(mixed(x, e)),
        Err(ArithError::Overflow { wrapped }) if wrong(wrapped.ty()) => Err(mixed(x, e)),
        r => r,
    }
}

fn mixed(x: Value, e: Value) -> ArithError {
    ArithError::MixedTypes {
        a: x.ty(),
        b: e.ty(),
    }
}

/// `v`'s raw value in `t`, one of the pair's one type.
fn raw_in(v: Value, t: Scalar) -> i128 {
    convert(v, t).raw().into()
}

/// `r` as a value of `t`, or the overflow report with its wrapped value.
fn fits(r: i128, t: Scalar) -> Result<Value, ArithError> {
    let wrapped = Value::new_wide(r, t);
    if i128::from(wrapped.raw()) == r {
        Ok(wrapped)
    } else {
        Err(ArithError::Overflow { wrapped })
    }
}
