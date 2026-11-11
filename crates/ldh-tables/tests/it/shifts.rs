//! Shifts are strict (04 ▸ 6, Shifts; rulings ▸ Fiftieth round 9): the
//! count is never masked, the result keeps the left operand's type, and a
//! count at or past the width gives 0, or all sign bits for `>>` on a
//! negative signed value. Fixed point shifts its raw bits.

use ldh_tables::Scalar::{Fx, I8, I16, I32, Px, U8, U16, U32};
use ldh_tables::{Scalar, Value, shl, shr};

fn v(raw: i64, ty: Scalar) -> Value {
    Value::new(raw, ty)
}

const ALL: [Scalar; 8] = [U8, I8, U16, I16, U32, I32, Fx, Px];

#[test]
fn a_left_shift_at_or_past_the_width_is_zero() {
    for ty in ALL {
        let w = ty.bits();
        for n in [w, w + 1, 63, 64, 65, 200, u32::MAX] {
            assert_eq!(shl(v(1, ty), n), v(0, ty), "{ty:?} << {n}");
            assert_eq!(shl(v(-1, ty), n), v(0, ty), "{ty:?} -1 << {n}");
        }
        // One below the width keeps the top bit, wrapped into the type.
        assert_eq!(shl(v(1, ty), w - 1).raw(), v(1i64 << (w - 1), ty).raw());
    }
}

#[test]
fn a_right_shift_at_or_past_the_width_is_zero_or_the_sign() {
    for ty in ALL {
        let w = ty.bits();
        let top = v(1i64 << (w - 1), ty);
        for n in [w, w + 1, 63, 64, 65, 200, u32::MAX] {
            let want = if ty.signed() { -1 } else { 0 };
            assert_eq!(shr(top, n).raw(), want, "{ty:?} top >> {n}");
            assert_eq!(shr(v(1, ty), n).raw(), 0, "{ty:?} 1 >> {n}");
        }
        assert_eq!(shr(top, w - 1).raw(), if ty.signed() { -1 } else { 1 });
    }
}
