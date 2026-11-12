//! Arithmetic on vectors (04 §6): `v2` and `vel2` componentwise under `+`
//! and `-`, scaled by a scalar under `*` and `/`, a `Dir` a unit `v2`
//! there; split from ty.rs, whose [`arith`] calls it.

use crate::table_types::common;
use crate::ty::{Arith, ArithError, Ty, arith};

/// What a vector's scaling by scalar `s` reports, from its component's
/// error `e`: a literal `s` the component does not hold as itself (on the
/// left where `s_left`), any other as the vector's D-MIXED-TYPES.
pub(crate) fn scale_error(
    e: ArithError,
    s_left: bool,
    mixed: impl Fn() -> ArithError,
) -> ArithError {
    match e {
        ArithError::FixedLiteralRange { value, ty, .. } => ArithError::FixedLiteralRange {
            value,
            ty,
            left: s_left,
        },
        _ => mixed(),
    }
}

/// `a ± b` on two vectors (04 §6: componentwise, a component by the scalar
/// rows; rulings ▸ Forty-eighth round 2): the vector of the components'
/// one type, so `v2 ± v2` is a `v2`, `vel2 ± vel2` a `vel2`, and a `v2`
/// with a `vel2` a `v2` (`px` with `fx` is `px`). A `Dir` is a unit `v2`
/// (question 402 (a)).
pub(crate) fn vector_sum(op: Arith, a: &Ty, b: &Ty) -> Result<Ty, ArithError> {
    Ok(match common(op, &component(a), &component(b))? {
        Ty::Px => Ty::V2,
        Ty::Fx => Ty::Vel2,
        _ => Ty::Unknown,
    })
}

/// A vector's component type: `fx` for a `vel2`, `px` for a `v2` or a
/// `Dir`, a unit `v2` in arithmetic (question 402 (a)).
pub(crate) fn component(v: &Ty) -> Ty {
    if *v == Ty::Vel2 { Ty::Fx } else { Ty::Px }
}

/// Whether `t` is a `v2` or a `vel2`, which `+` and `-` take on both sides.
pub(crate) fn is_vector(t: &Ty) -> bool {
    matches!(t, Ty::V2 | Ty::Vel2)
}

/// Whether `t` is a vector a scalar scales (04 §6): a `v2`, a `vel2`, or a
/// `Dir`, a unit `v2` there.
pub(crate) fn scaled(t: &Ty) -> bool {
    matches!(t, Ty::V2 | Ty::Vel2) || matches!(t, Ty::Enum(e) if e == "Dir")
}

/// Whether `t` is a scalar number (a typed index or row read as its
/// integer by the caller).
pub(crate) fn is_scalar(t: &Ty) -> bool {
    matches!(
        t,
        Ty::Int(_) | Ty::IntLit(_) | Ty::FixedLit | Ty::Fx | Ty::Px
    )
}

/// `v * s`, `s * v` or `v / s` (04 §6, rulings ▸ Forty-ninth round 21):
/// each component by the scalar row with `s`, so an error there (an
/// integer beside the component's fixed point) is the vector's. A `v2`
/// stays a `v2` and a `vel2` a `vel2` where the component's row gives back
/// its own fixed point; a component that becomes the other's makes the
/// other vector, as `vector_sum` does. A `Dir` is a unit `v2` (question 402
/// (a)), so its scalar follows the `v2` row.
pub(crate) fn vector_scale(op: Arith, v: &Ty, s: &Ty) -> Result<Ty, ArithError> {
    Ok(match arith(op, &component(v), s)? {
        Ty::Px => Ty::V2,
        Ty::Fx => Ty::Vel2,
        _ => Ty::Unknown,
    })
}
