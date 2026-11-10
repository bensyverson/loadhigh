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

#[cfg(test)]
mod tests {
    use super::*;
    use Scalar::*;

    fn v(raw: i64, ty: Scalar) -> Value {
        Value::new(raw, ty)
    }

    fn narrowing(raw: i64, from: Scalar, to: Scalar) -> Result<Value, Narrowing> {
        Err(Narrowing {
            from: v(raw, from),
            to,
        })
    }

    #[test]
    fn as_floors_fixed_point_then_keeps_the_low_bits() {
        assert_eq!(convert(v(-384, Fx), U8), v(254, U8));
        assert_eq!(convert(v(-1, Fx), I8), v(-1, I8));
        assert_eq!(convert(v(3, I8), Fx), v(768, Fx));
        assert_eq!(convert(v(300, U16), I8), v(44, I8));
        assert_eq!(convert(v(-1, Fx), Px), v(-1, Px));
        assert_eq!(convert(Value::bool(true), U8), v(1, U8));
    }

    #[test]
    fn checked_as_refuses_what_the_target_cannot_hold() {
        assert_eq!(checked_as(v(300, U16), U8), narrowing(300, U16, U8));
        assert_eq!(checked_as(v(-1, I8), U8), narrowing(-1, I8, U8));
        assert_eq!(checked_as(v(128, U8), Fx), narrowing(128, U8, Fx));
        assert_eq!(checked_as(v(-1, Fx), U8), narrowing(-1, Fx, U8));
        assert_eq!(checked_as(v(-1 << 20, Px), Fx), narrowing(-1 << 20, Px, Fx));
        assert_eq!(checked_as(v(-128, Fx), I8), Ok(v(-1, I8)));
        assert_eq!(checked_as(v(255, U16), U8), Ok(v(255, U8)));
        assert_eq!(checked_as(Value::bool(true), I8), Ok(v(1, I8)));
    }

    #[test]
    fn shifts_keep_the_type() {
        assert_eq!(shr(v(-7, I16), 1), v(-4, I16));
        assert_eq!(shr(v(-1, Px), 100), v(-1, Px));
        assert_eq!(shr(v(200, U8), 9), v(0, U8));
        assert_eq!(shl(v(200, U8), 1), v(144, U8));
        assert_eq!(shl(v(1, U8), 8), v(0, U8));
        assert_eq!(shl(v(1, I32), 200), v(0, I32));
    }

    #[test]
    fn rounding_clears_the_fraction() {
        assert_eq!(floor(v(-576, Fx)), v(-768, Fx));
        assert_eq!(ceil(v(-576, Fx)), v(-512, Fx));
        assert_eq!(round(v(-640, Fx)), v(-768, Fx));
        assert_eq!(round(v(-639, Fx)), v(-512, Fx));
        assert_eq!(ceil(v(32640, Fx)), v(-32768, Fx));
        assert_eq!(floor(v(7, U8)), v(7, U8));
    }

    #[test]
    fn bitwise_not_flips_every_bit_of_an_integer_and_keeps_its_type() {
        assert_eq!(bit_not(v(0x0F, U8)), Ok(v(0xF0, U8)));
        assert_eq!(bit_not(v(0, I8)), Ok(v(-1, I8)));
        assert_eq!(bit_not(v(0, U32)), Ok(v(u32::MAX as i64, U32)));
        assert_eq!(bit_not(v(256, Fx)), Err(ArithError::NotInteger));
        assert_eq!(bit_not(Value::bool(true)), Err(ArithError::NotNumeric));
    }

    #[test]
    fn negation_wraps() {
        assert_eq!(neg(v(-128, I8)), v(-128, I8));
        assert_eq!(neg(v(384, Fx)), v(-384, Fx));
    }
}
