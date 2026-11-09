//! Binary arithmetic: the common type of 04 ▸ 6's first table and each
//! operation's rounding from its second.

use crate::convert::convert;
use crate::scalar::{Scalar, Value};

/// A binary operator whose operands convert to a common type.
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
}

impl BinOp {
    /// A comparison, which yields `bool`.
    pub const fn compares(self) -> bool {
        matches!(
            self,
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::Eq | BinOp::Ne
        )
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
    /// D-MIXED-WIDTH: the pair has no common type (04 ▸ 6, rows 6 and 8).
    MixedWidth { a: Scalar, b: Scalar },
    /// `%` on fixed point, which 04 ▸ 6 does not define.
    RemOnFixed,
    /// `bool` with anything but `bool`, or `bool` under an operator other
    /// than `==` and `!=`.
    NotNumeric,
}

/// The common type of `a op b` (04 ▸ 6, first table).
pub fn common(op: BinOp, a: Scalar, b: Scalar) -> Result<Scalar, ArithError> {
    use Scalar::*;
    if a == Bool || b == Bool {
        let equality = matches!(op, BinOp::Eq | BinOp::Ne);
        return if a == b && equality {
            Ok(Bool)
        } else {
            Err(ArithError::NotNumeric)
        };
    }
    if a.fixed() || b.fixed() {
        if a.fixed() && b.fixed() {
            return Ok(if a == Px || b == Px { Px } else { Fx });
        }
        let (f, i) = if a.fixed() { (a, b) } else { (b, a) };
        let fits = match f {
            Fx => i == I8,
            _ => matches!(i, U8 | I8 | I16),
        };
        return if fits {
            Ok(f)
        } else {
            Err(ArithError::MixedWidth { a, b })
        };
    }
    let wide = a.bits().max(b.bits());
    if op == BinOp::Sub && !a.signed() && !b.signed() {
        return Ok(if wide == 8 { I16 } else { I32 });
    }
    if op == BinOp::Mul {
        let signed = a.signed() || b.signed();
        return Ok(match (wide, signed) {
            (8, false) => U16,
            (8, true) => I16,
            (16, false) | (32, false) => U32,
            _ => I32,
        });
    }
    if a.signed() == b.signed() {
        return Ok(if a.bits() >= b.bits() { a } else { b });
    }
    // Mixed signedness: the smallest of i16, i32 that holds both ranges;
    // u32 with any signed type is i32, wrapping (W-MIXED-U32).
    let holds = |t: Scalar| [a, b].iter().all(|x| t.lo() <= x.lo() && x.hi() <= t.hi());
    Ok(if holds(I16) { I16 } else { I32 })
}

/// `a op b` in the common type (04 ▸ 6).
pub fn binop(op: BinOp, a: Value, b: Value) -> Result<Value, ArithError> {
    let t = common(op, a.ty, b.ty)?;
    let x = i128::from(convert(a, t).raw);
    let y = i128::from(convert(b, t).raw);
    let r = match op {
        BinOp::Lt => return Ok(Value::bool(x < y)),
        BinOp::Le => return Ok(Value::bool(x <= y)),
        BinOp::Gt => return Ok(Value::bool(x > y)),
        BinOp::Ge => return Ok(Value::bool(x >= y)),
        BinOp::Eq => return Ok(Value::bool(x == y)),
        BinOp::Ne => return Ok(Value::bool(x != y)),
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        // Fixed point: the full product shifted right arithmetically, so
        // it floors.
        BinOp::Mul => (x * y) >> t.frac(),
        // Fixed point: (a << 8) / b, truncating.
        BinOp::Div => trunc_div(x << t.frac(), y)?,
        BinOp::Rem if t.fixed() => return Err(ArithError::RemOnFixed),
        BinOp::Rem => x - trunc_div(x, y)? * y,
    };
    Ok(Value::new_wide(r, t))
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

/// `x op= e`: `e` converts to `x`'s type first, the operation runs there,
/// and the result converts back to `x`'s type (04 ▸ 6, compound
/// assignment), so `hp -= d` with `u8` operands stays `u8` and wraps.
pub fn compound(op: BinOp, x: Value, e: Value) -> Result<Value, ArithError> {
    let r = binop(op, x, convert(e, x.ty))?;
    Ok(convert(r, x.ty))
}

/// `a +| b` or `a -| b` on two values of one type, clamped to its bounds.
pub fn saturating(op: SatOp, a: Value, b: Value) -> Result<Value, ArithError> {
    if a.ty != b.ty {
        return Err(ArithError::MixedWidth { a: a.ty, b: b.ty });
    }
    let r = match op {
        SatOp::Add => a.raw + b.raw,
        SatOp::Sub => a.raw - b.raw,
    };
    Ok(Value::new(r.clamp(a.ty.lo(), a.ty.hi()), a.ty))
}

/// The larger of two values, in their common type.
pub fn max(a: Value, b: Value) -> Result<Value, ArithError> {
    extreme(a, b, BinOp::Gt)
}

/// The smaller of two values, in their common type.
pub fn min(a: Value, b: Value) -> Result<Value, ArithError> {
    extreme(a, b, BinOp::Lt)
}

fn extreme(a: Value, b: Value, keep_a: BinOp) -> Result<Value, ArithError> {
    let t = common(keep_a, a.ty, b.ty)?;
    let (x, y) = (convert(a, t), convert(b, t));
    Ok(if binop(keep_a, x, y)?.raw == 1 { x } else { y })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Scalar::*;

    fn v(raw: i64, ty: Scalar) -> Value {
        Value::new(raw, ty)
    }

    #[test]
    fn the_common_type_follows_each_row() {
        assert_eq!(common(BinOp::Add, U8, U16), Ok(U16));
        assert_eq!(common(BinOp::Add, U8, I8), Ok(I16));
        assert_eq!(common(BinOp::Add, U16, I8), Ok(I32));
        assert_eq!(common(BinOp::Lt, U32, I8), Ok(I32));
        assert_eq!(common(BinOp::Sub, U8, U8), Ok(I16));
        assert_eq!(common(BinOp::Sub, U32, U32), Ok(I32));
        assert_eq!(common(BinOp::Mul, U8, I8), Ok(I16));
        assert_eq!(common(BinOp::Mul, U32, U8), Ok(U32));
        assert_eq!(common(BinOp::Add, I8, Fx), Ok(Fx));
        assert_eq!(common(BinOp::Add, I16, Px), Ok(Px));
        assert_eq!(common(BinOp::Add, Fx, Px), Ok(Px));
        assert_eq!(common(BinOp::Eq, Bool, Bool), Ok(Bool));
    }

    #[test]
    fn a_pair_without_a_common_type_is_mixed_width() {
        assert_eq!(
            common(BinOp::Add, Fx, U8),
            Err(ArithError::MixedWidth { a: Fx, b: U8 })
        );
        assert_eq!(
            common(BinOp::Mul, U16, Px),
            Err(ArithError::MixedWidth { a: U16, b: Px })
        );
    }

    #[test]
    fn bool_compares_only_with_bool_and_only_for_equality() {
        assert_eq!(common(BinOp::Lt, Bool, Bool), Err(ArithError::NotNumeric));
        assert_eq!(common(BinOp::Eq, Bool, U8), Err(ArithError::NotNumeric));
        assert_eq!(
            binop(BinOp::Ne, Value::bool(true), Value::bool(false)),
            Ok(Value::bool(true))
        );
    }

    #[test]
    fn division_by_zero_is_an_error_for_integers_and_fixed_point() {
        let err = Err(ArithError::DivisionByZero);
        assert_eq!(binop(BinOp::Div, v(5, I16), v(0, I16)), err);
        assert_eq!(binop(BinOp::Rem, v(5, U8), v(0, U8)), err);
        assert_eq!(binop(BinOp::Div, v(256, Fx), v(0, Fx)), err);
    }

    #[test]
    fn rem_on_fixed_point_is_refused() {
        let got = binop(BinOp::Rem, v(256, Fx), v(128, Fx));
        assert_eq!(got, Err(ArithError::RemOnFixed));
    }

    #[test]
    fn u32_products_wrap_without_overflowing_the_host() {
        let m = u32::MAX as i64;
        assert_eq!(binop(BinOp::Mul, v(m, U32), v(m, U32)), Ok(v(1, U32)));
    }

    #[test]
    fn compound_assignment_runs_in_the_targets_type() {
        assert_eq!(compound(BinOp::Sub, v(5, U8), v(7, U8)), Ok(v(254, U8)));
        // `pos.y += vel.y`: the fx right operand converts to px first.
        let got = compound(BinOp::Add, v(30720, Px), v(-1024, Fx));
        assert_eq!(got, Ok(v(29696, Px)));
    }

    #[test]
    fn saturation_clamps_and_needs_one_type() {
        let add = saturating(SatOp::Add, v(250, U8), v(10, U8));
        assert_eq!(add, Ok(v(255, U8)));
        let sub = saturating(SatOp::Sub, v(-120, I8), v(10, I8));
        assert_eq!(sub, Ok(v(-128, I8)));
        assert_eq!(
            saturating(SatOp::Add, v(1, U8), v(1, U16)),
            Err(ArithError::MixedWidth { a: U8, b: U16 })
        );
    }

    #[test]
    fn max_and_min_compare_in_the_common_type() {
        assert_eq!(max(v(200, U8), v(-1, I8)), Ok(v(200, I16)));
        assert_eq!(min(v(200, U8), v(-1, I8)), Ok(v(-1, I16)));
    }
}
