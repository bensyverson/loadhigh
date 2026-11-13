//! The hard line's rows (rulings ▸ Fifty-second round 1 to 4; plan
//! project/2026-11-11-hard-line-plan.md ▸ The rule, as ruled), which
//! ldh-check and ldh-interp both call; the rows they replaced are deleted.

use Scalar::*;
use ldh_tables::one_type::{
    WrapOp, binop, common, compound, compound_saturating, compound_wrapping, max, min, neg,
    saturating, wrapping,
};
use ldh_tables::{ArithError, BinOp, SatOp, Scalar, Value};

fn v(raw: i64, ty: Scalar) -> Value {
    Value::new(raw, ty)
}

fn mixed(a: Scalar, b: Scalar) -> ArithError {
    ArithError::MixedTypes { a, b }
}

fn overflow(raw: i64, ty: Scalar) -> ArithError {
    ArithError::Overflow {
        wrapped: v(raw, ty),
    }
}

const ARITH: [BinOp; 5] = [BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div, BinOp::Rem];

// ---- the one type --------------------------------------------------------

/// Rule 1: same type in, same type out; the widening `-` and `*` rows go.
#[test]
fn one_type_in_is_that_type_out() {
    for t in [U8, I8, U16, I16, U32, I32] {
        for op in ARITH {
            assert_eq!(common(op, t, t), Ok(t), "{t} {op:?}");
        }
    }
    assert_eq!(common(BinOp::Mul, Fx, Fx), Ok(Fx));
    assert_eq!(common(BinOp::Div, Px, Px), Ok(Px));
}

/// Rule 2 and 3: any two different numeric types are D-MIXED-TYPES, named
/// in operand order, whatever the operator.
#[test]
fn two_numeric_types_are_mixed_types_naming_both() {
    let pairs = [
        (U8, U16),
        (I8, I16),
        (U8, I8),
        (U16, I8),
        (U32, I8),
        (I32, I8),
        (U8, Fx),
        (I8, Fx),
        (Fx, I8),
        (I16, Px),
        (Px, U8),
        (U32, Px),
    ];
    for (a, b) in pairs {
        for op in ARITH {
            assert_eq!(common(op, a, b), Err(mixed(a, b)), "{a} {op:?} {b}");
        }
    }
    assert_eq!(common(BinOp::BitAnd, U8, U16), Err(mixed(U8, U16)));
    assert_eq!(common(BinOp::BitXor, I8, U8), Err(mixed(I8, U8)));
}

/// Rule 4: `fx` with `px` is `px`, either way round (and `v2` with `vel2`
/// is a `v2`, componentwise the same pair).
#[test]
fn fx_with_px_is_px() {
    for op in [BinOp::Add, BinOp::Sub, BinOp::Mul, BinOp::Div] {
        assert_eq!(common(op, Fx, Px), Ok(Px), "{op:?}");
        assert_eq!(common(op, Px, Fx), Ok(Px), "{op:?}");
    }
    let sum = binop(BinOp::Add, v(-128, Px), v(-32767, Fx));
    assert_eq!(sum, Ok(v(-32895, Px)));
}

/// Rule 5: integers of any two types compare (by exact value); an integer
/// against fixed point does not.
#[test]
fn comparisons_take_any_two_integer_types_and_yield_bool() {
    for (a, b) in [(U16, U8), (U8, I8), (U32, I8), (I32, U32), (U8, U8)] {
        for op in [
            BinOp::Lt,
            BinOp::Le,
            BinOp::Gt,
            BinOp::Ge,
            BinOp::Eq,
            BinOp::Ne,
        ] {
            assert_eq!(common(op, a, b), Ok(Bool), "{a} {op:?} {b}");
        }
    }
    assert_eq!(common(BinOp::Lt, Fx, Px), Ok(Bool));
    assert_eq!(common(BinOp::Lt, Px, U8), Err(mixed(Px, U8)));
    assert_eq!(common(BinOp::Eq, I8, Fx), Err(mixed(I8, Fx)));
}

#[test]
fn bool_and_bitwise_on_fixed_point_are_refused_as_before() {
    assert_eq!(common(BinOp::Eq, Bool, Bool), Ok(Bool));
    assert_eq!(common(BinOp::Lt, Bool, Bool), Err(ArithError::NotNumeric));
    assert_eq!(common(BinOp::Eq, Bool, U8), Err(ArithError::NotNumeric));
    assert_eq!(common(BinOp::Add, Bool, Bool), Err(ArithError::NotNumeric));
    assert_eq!(common(BinOp::BitAnd, Fx, Fx), Err(ArithError::NotInteger));
    assert_eq!(common(BinOp::BitOr, Px, Fx), Err(ArithError::NotInteger));
}

// ---- comparisons by exact value ------------------------------------------

#[test]
fn integers_compare_by_exact_value() {
    let lt = |a, b| binop(BinOp::Lt, a, b);
    let eq = |a, b| binop(BinOp::Eq, a, b);
    assert_eq!(lt(v(-1, I8), v(200, U8)), Ok(Value::bool(true)));
    assert_eq!(eq(v(5, I8), v(5, U8)), Ok(Value::bool(true)));
    assert_eq!(eq(v(255, U8), v(-1, I8)), Ok(Value::bool(false)));
    // The old table compared u32 with i8 in i32, where 3e9 is negative.
    assert_eq!(lt(v(3_000_000_000, U32), v(0, I8)), Ok(Value::bool(false)));
    let m = i64::from(i32::MIN);
    let gt = binop(BinOp::Gt, v(u32::MAX.into(), U32), v(m, I32));
    assert_eq!(gt, Ok(Value::bool(true)));
    assert_eq!(lt(v(-1, Fx), v(0, Px)), Ok(Value::bool(true)));
    assert_eq!(lt(v(1, Px), v(0, U8)), Err(mixed(Px, U8)));
}

// ---- overflow is reported, with the ROM's wrapped value ------------------

/// Rule 1: an integer `+`, `-` or `*` whose result does not fit its type
/// reports the overflow; the value the ROM computes rides along.
#[test]
fn integer_add_sub_mul_report_overflow_with_the_wrapped_value() {
    assert_eq!(
        binop(BinOp::Sub, v(5, U8), v(7, U8)),
        Err(overflow(254, U8))
    );
    assert_eq!(
        binop(BinOp::Mul, v(56, U8), v(255, U8)),
        Err(overflow(200, U8))
    );
    assert_eq!(
        binop(BinOp::Add, v(127, I8), v(1, I8)),
        Err(overflow(-128, I8))
    );
    assert_eq!(
        binop(BinOp::Add, v(65535, U16), v(1, U16)),
        Err(overflow(0, U16))
    );
    let m = u32::MAX as i64;
    assert_eq!(
        binop(BinOp::Mul, v(m, U32), v(m, U32)),
        Err(overflow(1, U32))
    );
    let lo = i64::from(i32::MIN);
    assert_eq!(
        binop(BinOp::Sub, v(lo, I32), v(1, I32)),
        Err(overflow(i32::MAX.into(), I32))
    );
}

#[test]
fn integer_results_that_fit_are_fine() {
    assert_eq!(binop(BinOp::Sub, v(7, U8), v(5, U8)), Ok(v(2, U8)));
    assert_eq!(binop(BinOp::Mul, v(15, U8), v(17, U8)), Ok(v(255, U8)));
    assert_eq!(binop(BinOp::Add, v(-100, I8), v(-28, I8)), Ok(v(-128, I8)));
    assert_eq!(binop(BinOp::Div, v(-7, I16), v(2, I16)), Ok(v(-3, I16)));
    assert_eq!(binop(BinOp::Rem, v(-7, I16), v(2, I16)), Ok(v(-1, I16)));
    assert_eq!(
        binop(BinOp::BitAnd, v(0xF0, U8), v(0x3C, U8)),
        Ok(v(0x30, U8))
    );
}

/// Question 400 (provisional): `/` at a signed minimum over -1 reports an
/// overflow; `%` there is 0 and fits.
#[test]
fn division_at_a_signed_minimum_reports_overflow() {
    assert_eq!(
        binop(BinOp::Div, v(-128, I8), v(-1, I8)),
        Err(overflow(-128, I8))
    );
    let m = i64::from(i32::MIN);
    assert_eq!(
        binop(BinOp::Div, v(m, I32), v(-1, I32)),
        Err(overflow(m, I32))
    );
    assert_eq!(binop(BinOp::Rem, v(m, I32), v(-1, I32)), Ok(v(0, I32)));
}

#[test]
fn division_by_zero_and_rem_on_fixed_point_are_errors_as_before() {
    let zero = Err(ArithError::DivisionByZero);
    assert_eq!(binop(BinOp::Div, v(5, U8), v(0, U8)), zero);
    assert_eq!(binop(BinOp::Rem, v(5, I16), v(0, I16)), zero);
    assert_eq!(binop(BinOp::Div, v(256, Fx), v(0, Fx)), zero);
    assert_eq!(
        binop(BinOp::Rem, v(256, Fx), v(128, Fx)),
        Err(ArithError::RemOnFixed)
    );
}

/// Fixed point's `+`, `-`, `*` and `/` report an overflow as an integer's
/// do (question 399 (a), rulings ▸ Seventy-third round 11); `+%` is the
/// wrap meant on purpose.
#[test]
fn fixed_point_reports_an_overflow() {
    let over = |w| Err(ArithError::Overflow { wrapped: w });
    // 127.5 + 1.0 in fx, 32767.0 + 1.0 in px.
    assert_eq!(
        binop(BinOp::Add, v(32640, Fx), v(256, Fx)),
        over(v(-32640, Fx))
    );
    assert_eq!(
        binop(BinOp::Add, v(8388352, Px), v(256, Px)),
        over(v(-8388608, Px))
    );
    // -128.0 - 1.0, 64.0 * 2.0 and 100.0 / 0.5 in fx.
    assert_eq!(
        binop(BinOp::Sub, v(-32768, Fx), v(256, Fx)),
        over(v(32512, Fx))
    );
    assert_eq!(
        binop(BinOp::Mul, v(16384, Fx), v(512, Fx)),
        over(v(-32768, Fx))
    );
    assert_eq!(
        binop(BinOp::Div, v(25600, Fx), v(128, Fx)),
        over(v(-14336, Fx))
    );
    // What fits does not stop: -0.5 * 0.5 is -0.25.
    assert_eq!(binop(BinOp::Mul, v(-128, Fx), v(128, Fx)), Ok(v(-64, Fx)));
}

#[test]
fn a_mixed_pair_is_refused_before_any_value_is_computed() {
    assert_eq!(
        binop(BinOp::Add, v(200, U8), v(1, U16)),
        Err(mixed(U8, U16))
    );
    assert_eq!(binop(BinOp::Mul, v(3, I8), v(128, Fx)), Err(mixed(I8, Fx)));
    assert_eq!(binop(BinOp::Div, v(5, U8), v(0, I8)), Err(mixed(U8, I8)));
}

// ---- +% -% *% -----------------------------------------------------------

#[test]
fn wrapping_operators_wrap_in_the_one_type() {
    assert_eq!(wrapping(WrapOp::Sub, v(5, U8), v(7, U8)), Ok(v(254, U8)));
    assert_eq!(wrapping(WrapOp::Mul, v(56, U8), v(255, U8)), Ok(v(200, U8)));
    assert_eq!(wrapping(WrapOp::Add, v(255, U8), v(1, U8)), Ok(v(0, U8)));
    assert_eq!(wrapping(WrapOp::Add, v(127, I8), v(1, I8)), Ok(v(-128, I8)));
    assert_eq!(wrapping(WrapOp::Add, v(2, U8), v(3, U8)), Ok(v(5, U8)));
    assert_eq!(
        wrapping(WrapOp::Add, v(32640, Fx), v(256, Fx)),
        Ok(v(-32640, Fx))
    );
    assert_eq!(wrapping(WrapOp::Add, v(-1, Px), v(1, Fx)), Ok(v(0, Px)));
    assert_eq!(
        wrapping(WrapOp::Sub, v(1, U8), v(1, I8)),
        Err(mixed(U8, I8))
    );
    assert_eq!(
        wrapping(WrapOp::Add, Value::bool(true), Value::bool(true)),
        Err(ArithError::NotNumeric)
    );
}

// ---- unary minus ---------------------------------------------------------

/// Question 400 (provisional): `-x` at a signed minimum reports an overflow.
#[test]
fn negation_at_a_signed_minimum_reports_overflow() {
    assert_eq!(neg(v(-128, I8)), Err(overflow(-128, I8)));
    let m = i64::from(i32::MIN);
    assert_eq!(neg(v(m, I32)), Err(overflow(m, I32)));
    assert_eq!(neg(v(5, I8)), Ok(v(-5, I8)));
    assert_eq!(neg(v(0, U8)), Ok(v(0, U8)));
    // Fixed point is checked too (rulings ▸ Seventy-eighth round 3), as its
    // `+ - * /` are (question 399 (a)); this pinned the old wrap, -(-128.0)
    // as -128.0, which the ruling replaced.
    assert_eq!(neg(v(-32768, Fx)), Err(overflow(-32768, Fx)));
    assert_eq!(neg(v(Px.lo(), Px)), Err(overflow(Px.lo(), Px)));
    assert_eq!(neg(v(-32767, Fx)), Ok(v(32767, Fx)));
    assert_eq!(neg(v(Px.hi(), Px)), Ok(v(-Px.hi(), Px)));
    assert_eq!(neg(v(384, Fx)), Ok(v(-384, Fx)));
    assert_eq!(neg(Value::bool(true)), Err(ArithError::NotNumeric));
}

// ---- min, max, saturation ------------------------------------------------

/// Rule 6: `min` and `max` take one type.
#[test]
fn min_and_max_take_one_type() {
    assert_eq!(max(v(200, U8), v(3, U8)), Ok(v(200, U8)));
    assert_eq!(min(v(-5, I16), v(3, I16)), Ok(v(-5, I16)));
    assert_eq!(max(v(-256, Fx), v(1, Px)), Ok(v(1, Px)));
    assert_eq!(min(v(-256, Fx), v(1, Px)), Ok(v(-256, Px)));
    assert_eq!(max(v(200, U8), v(-1, I8)), Err(mixed(U8, I8)));
    assert_eq!(min(v(1, U8), v(1, U16)), Err(mixed(U8, U16)));
    assert_eq!(max(v(1, U8), v(1, Fx)), Err(mixed(U8, Fx)));
}

/// The plan's decision: `+|` and `-|` follow rule 2 too.
#[test]
fn saturation_takes_one_type() {
    assert_eq!(
        saturating(SatOp::Add, v(250, U8), v(10, U8)),
        Ok(v(255, U8))
    );
    assert_eq!(saturating(SatOp::Sub, v(5, U8), v(7, U8)), Ok(v(0, U8)));
    assert_eq!(
        saturating(SatOp::Add, v(32512, Fx), v(512, Px)),
        Ok(v(33024, Px))
    );
    assert_eq!(
        saturating(SatOp::Add, v(250, U8), v(10, I8)),
        Err(mixed(U8, I8))
    );
}

// ---- compound assignment -------------------------------------------------

/// Rule 7: `x op= e` is exactly `x = x op e`: no hidden conversion of `e`,
/// the same overflow report, and a result the place cannot hold refused.
#[test]
fn compound_assignment_is_the_binary_operation_in_the_places_type() {
    assert_eq!(
        compound(BinOp::Sub, v(5, U8), v(7, U8)),
        Err(overflow(254, U8))
    );
    assert_eq!(compound(BinOp::Add, v(5, U8), v(7, U8)), Ok(v(12, U8)));
    // `pos.y += vel.y`: px with fx is px, the place's type.
    let got = compound(BinOp::Add, v(30720, Px), v(-1024, Fx));
    assert_eq!(got, Ok(v(29696, Px)));
    // The old rows converted 300 to u8, checked; now the pair is refused.
    assert_eq!(
        compound(BinOp::Sub, v(5, U8), v(300, U16)),
        Err(mixed(U8, U16))
    );
    assert_eq!(
        compound(BinOp::Add, v(5, U8), v(250, U16)),
        Err(mixed(U8, U16))
    );
    // fx with px is px, which an fx place cannot hold without a cast.
    assert_eq!(
        compound(BinOp::Add, v(256, Fx), v(256, Px)),
        Err(mixed(Fx, Px))
    );
}

#[test]
fn compound_wrapping_and_saturating_follow_their_operators() {
    let w = compound_wrapping(WrapOp::Sub, v(0, U8), v(1, U8));
    assert_eq!(w, Ok(v(255, U8)));
    let w = compound_wrapping(WrapOp::Add, v(1, U8), v(1, U16));
    assert_eq!(w, Err(mixed(U8, U16)));
    let s = compound_saturating(SatOp::Sub, v(5, U8), v(7, U8));
    assert_eq!(s, Ok(v(0, U8)));
    let s = compound_saturating(SatOp::Add, v(250, U8), v(10, U16));
    assert_eq!(s, Err(mixed(U8, U16)));
    let s = compound_saturating(SatOp::Add, v(256, Fx), v(256, Px));
    assert_eq!(s, Err(mixed(Fx, Px)));
}
