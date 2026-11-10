//! Review probes for 90d3b5e (rev-90d). A probe named `defect_*` is red
//! today and shows a finding; one named `sound_*` is green and records an
//! edge that was checked and holds.

use Scalar::*;
use ldh_tables::{
    ArithError, BinOp, BreakClass, SatOp, Scalar, Value, binop, break_class, checked_as, compound,
    convert, fixed_literal, neg, saturating, shl, shr,
};

fn v(raw: i64, ty: Scalar) -> Value {
    Value::new(raw, ty)
}

// ---- defects ------------------------------------------------------------

/// Ruling 32 (rulings ▸ Twenty-eighth round 7): `a +| b` saturates in the
/// operands' common type. `u8 250 +| i8 10` is i16 by the mixed-signedness
/// row, 260 fits, so the answer is 260 in i16. Today: Err(MixedWidth).
#[test]
fn defect_saturating_mixed_pair_runs_in_the_common_type() {
    let got = saturating(SatOp::Add, v(250, U8), v(10, I8));
    assert_eq!(got, Ok(v(260, I16)));
}

/// 04 ▸ 6, compound assignment: "the right operand is converted to x's type
/// first (interpreter-checked like `as`)". `hp -= d` with a u8 hp of 5 and a
/// u16 d of 300 must fail the check (300 does not fit u8); `compound`
/// converts with the unchecked `convert` and answers 5 - 44 = 217.
#[test]
fn defect_compound_right_operand_is_checked_like_as() {
    let got = compound(BinOp::Sub, v(5, U8), v(300, U16));
    assert!(
        got.is_err(),
        "got {got:?}; 300 as u8 is a checked narrowing"
    );
}

/// Value's fields were public, so a caller could build a raw outside its
/// type (`Value { raw: i64::MAX, ty: U8 }`) and `saturating` then overflowed
/// i64. The fields are private now, so that literal no longer compiles (a
/// `compile_fail` doctest on `Value` pins it); every way to build one lands
/// in the type's range. Rewritten by tab (leaf 0KaqlZ): the original built
/// the struct literal the fix forbids.
#[test]
fn defect_a_hand_built_value_overflows_saturating() {
    let a = v(i64::MAX, U8);
    assert!((U8.lo()..=U8.hi()).contains(&a.raw()));
    let r = std::panic::catch_unwind(|| saturating(SatOp::Add, a, v(1, U8)));
    assert!(r.is_ok(), "saturating panicked");
    // A bool is 0 or 1 (03 ▸ Numbers), however it is built.
    assert!((0..=1).contains(&v(2, Bool).raw()));
}

/// Ruling 33 (rulings ▸ Twenty-eighth round 7, open question 33 (v)):
/// U+3000, the ideographic space, is in the `space` class. Today: Other.
#[test]
fn defect_ideographic_space_is_space() {
    assert_eq!(break_class('\u{3000}'), BreakClass::Space);
}

// ---- edges checked and sound --------------------------------------------

#[test]
fn sound_min_over_minus_one_wraps_and_rem_is_zero() {
    assert_eq!(binop(BinOp::Div, v(-128, I8), v(-1, I8)), Ok(v(-128, I8)));
    let m = i64::from(i32::MIN);
    assert_eq!(binop(BinOp::Div, v(m, I32), v(-1, I32)), Ok(v(m, I32)));
    assert_eq!(binop(BinOp::Rem, v(m, I32), v(-1, I32)), Ok(v(0, I32)));
    assert_eq!(binop(BinOp::Rem, v(-7, I16), v(2, I16)), Ok(v(-1, I16)));
    assert_eq!(binop(BinOp::Div, v(-7, I16), v(2, I16)), Ok(v(-3, I16)));
    assert_eq!(
        binop(BinOp::Rem, v(0, I32), v(0, I32)),
        Err(ArithError::DivisionByZero)
    );
}

#[test]
fn sound_fixed_products_floor_and_quotients_truncate() {
    // -1/256 * 1/256 floors to -1/256; fx / fx truncates toward zero.
    assert_eq!(binop(BinOp::Mul, v(-1, Fx), v(1, Fx)), Ok(v(-1, Fx)));
    assert_eq!(binop(BinOp::Div, v(-1, Fx), v(512, Fx)), Ok(v(0, Fx)));
    // px * px at both extremes: 48-bit product, no host overflow.
    let lo = Px.lo();
    assert_eq!(binop(BinOp::Mul, v(lo, Px), v(lo, Px)).unwrap().ty(), Px);
    // u32 - u32 is i32, wrapping.
    let m = u32::MAX as i64;
    assert_eq!(binop(BinOp::Sub, v(0, U32), v(m, U32)), Ok(v(1, I32)));
}

#[test]
fn sound_shifts_at_and_past_the_width() {
    for t in [U8, I8, U16, I16, U32, I32, Fx, Px] {
        assert_eq!(shl(v(1, t), t.bits()), v(0, t), "{t}");
        assert_eq!(shl(v(1, t), u32::MAX), v(0, t), "{t}");
        assert_eq!(
            shr(v(t.lo(), t), u32::MAX).raw(),
            if t.signed() { -1 } else { 0 }
        );
        assert_eq!(neg(v(t.lo(), t)).ty(), t);
    }
}

#[test]
fn sound_conversions_at_the_bounds() {
    assert!(checked_as(v(-1, I32), U32).is_err());
    assert_eq!(convert(v(-1, I32), U32), v(u32::MAX as i64, U32));
    assert!(checked_as(v(u32::MAX as i64, U32), I32).is_err());
    assert_eq!(checked_as(v(Px.lo(), Px), I16), Ok(v(-32768, I16)));
    assert_eq!(checked_as(v(Px.hi(), Px), I16), Ok(v(32767, I16)));
    assert_eq!(checked_as(v(127, I8), Fx), Ok(v(32512, Fx)));
    assert_eq!(checked_as(v(-128, I8), Fx), Ok(v(-32768, Fx)));
}

#[test]
fn sound_literals_at_ties_and_extremes() {
    // 127.998046875 is exactly 32767.5 256ths: away from zero is 32768,
    // out of range (spikes/s2/ldh_num.py `literal` raises the same);
    // -127.998046875 rounds to -32768, in range.
    assert!(fixed_literal("127.998046875", Fx).is_err());
    assert_eq!(fixed_literal("-127.998046875", Fx).unwrap().raw, -32768);
    assert!(fixed_literal("128.0", Fx).is_err());
    let long = format!("0.{}", "9".repeat(5000));
    assert_eq!(fixed_literal(&long, Fx).unwrap().raw, 256);
    let zeros = format!("{}1.5", "0".repeat(5000));
    assert_eq!(fixed_literal(&zeros, Fx).unwrap().raw, 384);
}
