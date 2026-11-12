//! Conversions (`as`, implicit widening) and the one-operand operations:
//! negation, shifts, `floor`, `ceil`, `round` (04 ▸ 6, second table).

use crate::arith::ArithError;
use crate::scalar::{Scalar, Value};

/// A checked `as` whose value does not fit its target (04 ▸ 6: `as` is
/// checked in the interpreter unless written `as!`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Narrowing {
    pub from: Value,
    pub to: Scalar,
}

/// `v as ty`, unchecked (`as!`), and the implicit conversion to a common
/// type: from fixed point to an integer, an arithmetic shift out of the
/// fraction then the low bits; from an integer to fixed point, shifted in;
/// otherwise the low bits.
pub fn convert(v: Value, ty: Scalar) -> Value {
    Value::new_wide(exact(v, ty), ty)
}

/// The converted value before wrapping to `ty`: what a checked `as` needs
/// to fit.
fn exact(v: Value, ty: Scalar) -> i128 {
    let raw = i128::from(v.raw());
    match (v.ty().fixed(), ty.fixed()) {
        (true, false) => raw >> v.ty().frac(),
        (false, true) => raw << ty.frac(),
        _ => raw,
    }
}

/// `v as ty`, checked: the converted value, or `Narrowing` when the
/// target cannot hold it (for fixed point to an integer, its floor).
/// `bool` to an integer is never checked (04 ▸ 6).
pub fn checked_as(v: Value, ty: Scalar) -> Result<Value, Narrowing> {
    let n = exact(v, ty);
    if v.ty() == Scalar::Bool || (i128::from(ty.lo()) <= n && n <= i128::from(ty.hi())) {
        Ok(convert(v, ty))
    } else {
        Err(Narrowing { from: v, to: ty })
    }
}

/// Unary minus, wrapping. An unsigned operand is D-NEGATE-UNSIGNED in the
/// checker, so it never reaches here from checked source.
pub fn neg(v: Value) -> Value {
    Value::new_wide(-i128::from(v.raw()), v.ty())
}

/// `~v`: every bit flipped, keeping the type; integers only (open
/// question 50).
pub fn bit_not(v: Value) -> Result<Value, ArithError> {
    if v.ty() == Scalar::Bool {
        return Err(ArithError::NotNumeric);
    }
    if v.ty().fixed() {
        return Err(ArithError::NotInteger);
    }
    Ok(Value::new_wide(!i128::from(v.raw()), v.ty()))
}

/// `v >> n`: arithmetic on a signed type (floor), keeping the type.
pub fn shr(v: Value, n: u32) -> Value {
    // An unsigned raw value is never negative, so the same shift is logical
    // there; past 127 the result no longer changes.
    Value::new_wide(i128::from(v.raw()) >> n.min(127), v.ty())
}

/// `v << n`, wrapping, keeping the type.
pub fn shl(v: Value, n: u32) -> Value {
    if n >= v.ty().bits() {
        return Value::new(0, v.ty());
    }
    Value::new_wide(i128::from(v.raw()) << n, v.ty())
}

/// The mask that clears a fixed-point type's fraction.
fn whole(ty: Scalar) -> i128 {
    !((1i128 << ty.frac()) - 1)
}

/// `floor(v)` on `fx` or `px`: the fraction cleared. An integer is
/// returned unchanged.
pub fn floor(v: Value) -> Value {
    Value::new_wide(i128::from(v.raw()) & whole(v.ty()), v.ty())
}

/// `ceil(v)` on `fx` or `px`, wrapping (`ceil(127.5)` in `fx` wraps).
pub fn ceil(v: Value) -> Value {
    let below = (1i128 << v.ty().frac()) - 1;
    Value::new_wide((i128::from(v.raw()) + below) & whole(v.ty()), v.ty())
}

/// `round(v)` on `fx` or `px`, half away from zero, wrapping.
pub fn round(v: Value) -> Value {
    if !v.ty().fixed() {
        return v;
    }
    let half = 1i128 << (v.ty().frac() - 1);
    let m = (i128::from(v.raw()).abs() + half) & whole(v.ty());
    Value::new_wide(if v.raw() >= 0 { m } else { -m }, v.ty())
}
