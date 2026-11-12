//! Review rv33's probes of commit 0152421 (src/one_type.rs, the hard
//! line's API): edges beside the commit's own tests, checked against
//! rulings ▸ Fifty-second round 1 to 4. All sound on review.

use Scalar::*;
use ldh_tables::one_type::{WrapOp, binop, compound, min, neg, wrapping};
use ldh_tables::{ArithError, BinOp, Scalar, Value};

fn v(raw: i64, ty: Scalar) -> Value {
    Value::new(raw, ty)
}

/// `%` at a signed minimum fits (0), and keeps the dividend's sign.
#[test]
fn remainder_at_a_signed_minimum_fits() {
    assert_eq!(binop(BinOp::Rem, v(-128, I8), v(-1, I8)), Ok(v(0, I8)));
    assert_eq!(binop(BinOp::Rem, v(-7, I8), v(2, I8)), Ok(v(-1, I8)));
}

/// Integers of any two types compare by exact value at 32-bit extremes.
#[test]
fn thirty_two_bit_extremes_compare_by_exact_value() {
    let big = v(i64::from(u32::MAX), U32);
    let neg1 = v(-1, I32);
    assert_eq!(binop(BinOp::Gt, big, neg1), Ok(Value::bool(true)));
    assert_eq!(binop(BinOp::Eq, big, neg1), Ok(Value::bool(false)));
    assert_eq!(
        binop(BinOp::Lt, v(i64::from(i32::MIN), I32), v(0, U8)),
        Ok(Value::bool(true))
    );
}

/// `u32` multiplication overflow is reported with the ROM's wrapped value.
#[test]
fn u32_overflow_reports_the_wrapped_value() {
    let r = binop(BinOp::Mul, v(0x1_0000, U32), v(0x1_0000, U32));
    assert_eq!(r, Err(ArithError::Overflow { wrapped: v(0, U32) }));
    assert_eq!(wrapping(WrapOp::Mul, v(200, U8), v(2, U8)), Ok(v(144, U8)));
}

/// `fx` with `px` compares in 256ths, and `px += fx` stays `px`.
#[test]
fn fx_with_px_compares_and_assigns_into_px() {
    assert_eq!(
        binop(BinOp::Eq, v(256, Fx), v(256, Px)),
        Ok(Value::bool(true))
    );
    assert_eq!(
        compound(BinOp::Add, v(256, Px), v(-128, Fx)),
        Ok(v(128, Px))
    );
    assert_eq!(
        compound(BinOp::Add, v(256, Fx), v(128, Px)),
        Err(ArithError::MixedTypes { a: Fx, b: Px })
    );
}

/// `-0` on an unsigned type fits; `min` of `fx` and `px` is `px` (the
/// fx-with-px exception reaches `min`: SUSPECTED against round 4 (6)'s
/// "one type for every argument", not a defect).
#[test]
fn negating_zero_fits_and_min_meets_fx_with_px() {
    assert_eq!(neg(v(0, U8)), Ok(v(0, U8)));
    assert_eq!(min(v(256, Fx), v(128, Px)), Ok(v(128, Px)));
}
