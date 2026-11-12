//! Every `Value` is in its type's range, whatever raw number made it. This
//! replaces a `compile_fail` doc test that showed `Value`'s fields are
//! private: doc tests are off in the workspace (they cost about 2.7 s per
//! crate), and what the privacy guarantees is that the public constructor
//! wraps, which this checks.

use ldh_tables::{Scalar, Value};

const NUMBERS: [Scalar; 8] = [
    Scalar::U8,
    Scalar::I8,
    Scalar::U16,
    Scalar::I16,
    Scalar::U32,
    Scalar::I32,
    Scalar::Fx,
    Scalar::Px,
];

#[test]
fn a_value_made_from_any_raw_number_is_in_its_types_range() {
    for ty in NUMBERS {
        for raw in [i64::MIN, -1, 0, 255, 256, 65_536, i64::MAX] {
            let v = Value::new(raw, ty).raw();
            assert!(
                (ty.lo()..=ty.hi()).contains(&v),
                "{} from {raw} is {v}, outside {}..={}",
                ty.name(),
                ty.lo(),
                ty.hi()
            );
        }
    }
}

#[test]
fn a_value_out_of_range_wraps_as_twos_complement() {
    assert_eq!(Value::new(256, Scalar::U8).raw(), 0);
    assert_eq!(Value::new(255, Scalar::I8).raw(), -1);
    assert_eq!(Value::new(i64::MAX, Scalar::U8).raw(), 255);
}
