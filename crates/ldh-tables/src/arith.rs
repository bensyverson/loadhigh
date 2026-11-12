//! Binary arithmetic: the common type of 04 ▸ 6's first table and each
//! operation's rounding from its second.

use crate::convert::{Narrowing, checked_as, convert};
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
    /// `&`, `|`, `^`: integers only, in the common type (open question 50).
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
    /// D-MIXED-WIDTH: the pair has no common type (04 ▸ 6, rows 6 and 8).
    MixedWidth { a: Scalar, b: Scalar },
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
    /// A compound assignment's right operand does not fit the target's
    /// type, which is checked like `as` (04 ▸ 6, compound assignment).
    Narrowing(Narrowing),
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
    if op.bitwise() && (a.fixed() || b.fixed()) {
        return Err(ArithError::NotInteger);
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
    let t = common(op, a.ty(), b.ty())?;
    let x = i128::from(convert(a, t).raw());
    let y = i128::from(convert(b, t).raw());
    if let Some(holds) = compare(op, x, y) {
        return Ok(Value::bool(holds));
    }
    Ok(Value::new_wide(exact(op, x, y, t)?, t))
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
        // Two's complement in i128 agrees with the common type's own bits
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

/// `x op= e`: `e` converts to `x`'s type first, checked like `as`, the
/// operation runs there, and the result converts back to `x`'s type (04 ▸
/// 6, compound assignment), so `hp -= d` with `u8` operands stays `u8` and
/// wraps, and a `u16` `d` of 300 is `Narrowing`.
pub fn compound(op: BinOp, x: Value, e: Value) -> Result<Value, ArithError> {
    let r = binop(op, x, checked_as(e, x.ty()).map_err(ArithError::Narrowing)?)?;
    Ok(convert(r, x.ty()))
}

/// `x +|= e` or `x -|= e`: `e` converts to `x`'s type as in [`compound`],
/// and the operation saturates there.
pub fn compound_saturating(op: SatOp, x: Value, e: Value) -> Result<Value, ArithError> {
    let e = checked_as(e, x.ty()).map_err(ArithError::Narrowing)?;
    saturating(op, x, e)
}

/// Whether the row for `a op b` widens past both operands and has no wider
/// type to give: a product, an unsigned difference or mixed signedness
/// whose result is held to 32 bits (rulings ▸ Forty-eighth round 24). A
/// sum of one signedness never widens, so it is never capped; it wraps at
/// every width alike.
pub fn capped(op: BinOp, a: Scalar, b: Scalar) -> bool {
    use Scalar::*;
    if a == Bool || b == Bool || a.fixed() || b.fixed() || op.compares() {
        return false;
    }
    let wide = a.bits().max(b.bits());
    match op {
        BinOp::Mul => wide == 32,
        BinOp::Sub if !a.signed() && !b.signed() => wide == 32,
        _ if a.signed() != b.signed() => a == U32 || b == U32,
        _ => false,
    }
}

/// The type `a +| b` and `a -| b` saturate in: the operands' common type
/// (ruling 32), by the table's same- and mixed-signedness rows. The rows for
/// `-` and `*` on two integers widen and do not apply here, since `u8 -| u8`
/// widened to `i16` would never clamp at 0.
pub fn saturating_common(a: Scalar, b: Scalar) -> Result<Scalar, ArithError> {
    common(BinOp::Add, a, b)
}

/// `a +| b` or `a -| b`: both convert to [`saturating_common`], and the
/// result is clamped to its bounds.
pub fn saturating(op: SatOp, a: Value, b: Value) -> Result<Value, ArithError> {
    let t = saturating_common(a.ty(), b.ty())?;
    let x = i128::from(convert(a, t).raw());
    let y = i128::from(convert(b, t).raw());
    let r = match op {
        SatOp::Add => x + y,
        SatOp::Sub => x - y,
    };
    Ok(Value::new_wide(
        r.clamp(i128::from(t.lo()), i128::from(t.hi())),
        t,
    ))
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
    let t = common(keep_a, a.ty(), b.ty())?;
    let (x, y) = (convert(a, t), convert(b, t));
    Ok(if binop(keep_a, x, y)?.raw() == 1 {
        x
    } else {
        y
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Scalar::*;

    fn v(raw: i64, ty: Scalar) -> Value {
        Value::new(raw, ty)
    }

    /// Rulings ▸ Forty-eighth round 24: the rows that widen (a product, an
    /// unsigned difference, mixed signedness) stop at 32 bits, so there the
    /// result holds the operation's values only by the cap.
    #[test]
    fn a_widening_row_is_capped_at_32_bits_only() {
        assert!(capped(BinOp::Mul, U32, U32));
        assert!(capped(BinOp::Mul, U32, U8));
        assert!(capped(BinOp::Mul, I32, I8));
        assert!(capped(BinOp::Sub, U32, U32));
        assert!(capped(BinOp::Add, U32, I8));
        assert!(!capped(BinOp::Mul, U16, U16));
        assert!(!capped(BinOp::Mul, I16, U16));
        assert!(!capped(BinOp::Sub, U16, U8));
        assert!(!capped(BinOp::Sub, I32, I32));
        assert!(!capped(BinOp::Add, U32, U32));
        assert!(!capped(BinOp::Add, I32, U8));
        assert!(!capped(BinOp::Mul, Fx, Fx));
        assert!(!capped(BinOp::Lt, U32, I8));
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
    fn compound_assignment_checks_its_right_operand_like_as() {
        // `hp -= d`, u8 hp 5, u16 d 300: 300 does not fit u8 (04 ▸ 6).
        assert_eq!(
            compound(BinOp::Sub, v(5, U8), v(300, U16)),
            Err(ArithError::Narrowing(Narrowing {
                from: v(300, U16),
                to: U8
            }))
        );
        assert_eq!(compound(BinOp::Add, v(5, U8), v(250, U16)), Ok(v(255, U8)));
    }

    #[test]
    fn saturating_compound_assignment_clamps_in_the_targets_type() {
        let sat = compound_saturating;
        assert_eq!(sat(SatOp::Add, v(250, U8), v(10, U16)), Ok(v(255, U8)));
        assert_eq!(sat(SatOp::Sub, v(5, U8), v(7, U8)), Ok(v(0, U8)));
        assert_eq!(
            sat(SatOp::Add, v(1, U8), v(300, U16)),
            Err(ArithError::Narrowing(Narrowing {
                from: v(300, U16),
                to: U8
            }))
        );
    }

    /// Ruling 32: `a +| b` saturates in the operands' common type. Was
    /// "needs one type", refusing `u8 +| u16` as MixedWidth.
    #[test]
    fn saturation_clamps_in_the_common_type() {
        let add = saturating(SatOp::Add, v(250, U8), v(10, U8));
        assert_eq!(add, Ok(v(255, U8)));
        let sub = saturating(SatOp::Sub, v(-120, I8), v(10, I8));
        assert_eq!(sub, Ok(v(-128, I8)));
        let sat = |op, a, b| saturating(op, a, b);
        assert_eq!(sat(SatOp::Add, v(1, U8), v(1, U16)), Ok(v(2, U16)));
        assert_eq!(sat(SatOp::Add, v(250, U8), v(10, I8)), Ok(v(260, I16)));
        assert_eq!(
            sat(SatOp::Add, v(32767, I16), v(255, U8)),
            Ok(v(32767, I16))
        );
        // `-|` on two unsigned operands stays unsigned and clamps at 0: the
        // `-` row's widening would leave nothing to saturate.
        assert_eq!(saturating_common(U8, U8), Ok(U8));
        assert_eq!(sat(SatOp::Sub, v(5, U8), v(7, U8)), Ok(v(0, U8)));
        assert_eq!(sat(SatOp::Sub, v(0, U32), v(1, U32)), Ok(v(0, U32)));
        // u32 with a signed type is i32, as the table's mixed row says.
        assert_eq!(saturating_common(U32, I8), Ok(I32));
        assert_eq!(sat(SatOp::Add, v(-128, Fx), v(-1, I8)), Ok(v(-384, Fx)));
        assert_eq!(
            sat(SatOp::Add, v(1, U16), v(1, Px)),
            Err(ArithError::MixedWidth { a: U16, b: Px })
        );
        assert_eq!(
            sat(SatOp::Add, Value::bool(true), Value::bool(true)),
            Err(ArithError::NotNumeric)
        );
    }

    #[test]
    fn bitwise_operators_run_in_the_common_type_of_two_integers() {
        assert_eq!(common(BinOp::BitAnd, U8, U8), Ok(U8));
        assert_eq!(common(BinOp::BitOr, U8, U16), Ok(U16));
        assert_eq!(common(BinOp::BitXor, U8, I8), Ok(I16));
        assert_eq!(common(BinOp::BitAnd, U32, I8), Ok(I32));
        let and = binop(BinOp::BitAnd, v(0xF0, U8), v(0x3C, U8));
        assert_eq!(and, Ok(v(0x30, U8)));
        let or = binop(BinOp::BitOr, v(200, U8), v(-1, I8));
        assert_eq!(or, Ok(v(-1, I16)));
        let xor = binop(BinOp::BitXor, v(0xFF, U8), v(0x0F, U16));
        assert_eq!(xor, Ok(v(0xF0, U16)));
        let wide = binop(BinOp::BitOr, v(u32::MAX as i64, U32), v(0, I8));
        assert_eq!(wide, Ok(v(-1, I32)));
    }

    #[test]
    fn bitwise_operators_refuse_fixed_point_and_bool() {
        assert_eq!(common(BinOp::BitAnd, Fx, Fx), Err(ArithError::NotInteger));
        assert_eq!(common(BinOp::BitOr, I8, Fx), Err(ArithError::NotInteger));
        assert_eq!(common(BinOp::BitXor, Px, U8), Err(ArithError::NotInteger));
        assert_eq!(
            common(BinOp::BitAnd, Bool, Bool),
            Err(ArithError::NotNumeric)
        );
    }

    #[test]
    fn max_and_min_compare_in_the_common_type() {
        assert_eq!(max(v(200, U8), v(-1, I8)), Ok(v(200, I16)));
        assert_eq!(min(v(200, U8), v(-1, I8)), Ok(v(-1, I16)));
    }
}
