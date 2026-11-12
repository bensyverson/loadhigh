use Scalar::*;
use ldh_tables::*;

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
