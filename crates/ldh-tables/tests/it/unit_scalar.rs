use ldh_tables::*;

#[test]
fn names_round_trip_and_an_unknown_name_is_refused() {
    for t in SCALARS {
        assert_eq!(t.name().parse(), Ok(t));
    }
    assert_eq!("u64".parse::<Scalar>(), Err(UnknownScalar("u64".into())));
}

#[test]
fn ranges_follow_width_and_sign() {
    assert_eq!((Scalar::U8.lo(), Scalar::U8.hi()), (0, 255));
    assert_eq!(
        (Scalar::Px.lo(), Scalar::Px.hi()),
        (-(1 << 23), (1 << 23) - 1)
    );
    assert_eq!((Scalar::U32.lo(), Scalar::U32.hi()), (0, u32::MAX as i64));
    // A bool is 0 or 1 in one byte; its range is its values, not its
    // byte's (was (0, 255), which let `Value::new(2, Bool)` stand).
    assert_eq!((Scalar::Bool.lo(), Scalar::Bool.hi()), (0, 1));
    assert_eq!(Scalar::Bool.bytes(), 1);
}

#[test]
fn every_built_value_is_in_its_types_range() {
    for t in SCALARS {
        for raw in [i64::MIN, -1, 0, 2, 255, 256, i64::MAX] {
            let v = Value::new(raw, t);
            assert!((t.lo()..=t.hi()).contains(&v.raw()), "{raw} {t}");
            assert_eq!(v.ty(), t);
        }
    }
    // A bool keeps its low bit, as every other type keeps its low bits.
    assert_eq!(Value::new(2, Scalar::Bool), Value::bool(false));
    assert_eq!(Value::new(3, Scalar::Bool), Value::bool(true));
}

#[test]
fn a_bool_byte_other_than_0_or_1_is_not_a_bool() {
    assert_eq!(Scalar::Bool.from_le_bytes(&[1]), Some(1));
    assert_eq!(Scalar::Bool.from_le_bytes(&[2]), None);
}

#[test]
fn wrap_keeps_the_low_bits_read_by_sign() {
    assert_eq!(Scalar::I8.wrap(128), -128);
    assert_eq!(Scalar::U8.wrap(-1), 255);
    assert_eq!(Scalar::Px.wrap(1 << 23), -(1 << 23));
    assert_eq!(Scalar::U32.wrap(-1), u32::MAX as i64);
}

#[test]
fn bytes_round_trip_at_the_type_width() {
    assert_eq!(Scalar::Px.to_le_bytes(-2176), vec![128, 247, 255]);
    assert_eq!(Scalar::Px.from_le_bytes(&[128, 247, 255]), Some(-2176));
    assert_eq!(Scalar::U16.from_le_bytes(&[1]), None);
    assert_eq!(Scalar::U32.from_le_bytes(&[255; 4]), Some(u32::MAX as i64));
}
