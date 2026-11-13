//! Arithmetic on vectors (04 §6): `v2` and `vel2` componentwise under `+`
//! and `-`, scaled by a scalar under `*` and `/`, a `Dir` a unit `v2`
//! there; split from ty.rs, whose [`arith`] calls it.

use ldh_syntax::ast::{BinOp, Expr};

use crate::check::Checker;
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

/// The remedy of vector compound `p op= value` whose result, a `got`, is
/// not the place's vector `want` (review rv58 F10): where the value scales
/// a vector by a scalar of another fixed point, the scalar converts, as
/// `vel *= p`'s remedy says, and `scalar_cast` is the value written so
/// (`vel * (p as fx)`); else the place's own vector added or subtracted,
/// as the operator does.
pub(crate) fn sum_remedy(
    (p, op_text): (&str, &str),
    (want, got): (&str, &str),
    scalar_cast: Option<String>,
) -> String {
    match scalar_cast {
        Some(v) => format!("write {p} {op_text} {v} (interpreter-checked)"),
        None if op_text.starts_with('-') => {
            format!("subtract a {want} from {p}, or make {p} a {got}")
        }
        None => format!("add a {want} to {p}, or make {p} a {got}"),
    }
}

/// `value` written with its scalar operand `scalar` cast to `to`,
/// parenthesized: `vel * (p as fx)`. `ranges` are each one's byte range.
pub(crate) fn with_scalar_cast(
    value: &str,
    ((v_start, _), (s_start, s_end)): ((usize, usize), (usize, usize)),
    scalar: &str,
    to: &str,
) -> Option<String> {
    let (head, tail) = (
        value.get(..s_start.checked_sub(v_start)?)?,
        value.get(s_end.checked_sub(v_start)?..)?,
    );
    Some(format!("{head}({} as {to}){tail}", scalar.trim()))
}

impl<'a> Checker<'a, '_> {
    /// Where `value`, already typed, scales a vector by a scalar of a fixed
    /// point other than `to` (`vel * p`, `p: px`, beside an `fx`
    /// component): the value written with that scalar cast to `to`.
    pub(crate) fn scalar_cast(&self, value: Expr<'a>, to: &Ty) -> Option<String> {
        let Expr::Binary(b) = value else { return None };
        if !matches!(b.op(), Some(BinOp::Mul | BinOp::WrapMul | BinOp::Div)) {
            return None;
        }
        let ty = |e: Expr<'a>| self.out.expr_types.get(&self.key(e.syntax())).cloned();
        let (l, r) = (b.lhs()?, b.rhs()?);
        let (lt, rt) = (ty(l)?, ty(r)?);
        let other_fixed = |t: &Ty| matches!(t, Ty::Fx | Ty::Px) && t != to;
        let scalar = match (is_vector(&lt), is_vector(&rt)) {
            (true, false) if other_fixed(&rt) => r,
            (false, true) if other_fixed(&lt) => l,
            _ => return None,
        };
        with_scalar_cast(
            value.syntax().text(),
            (value.syntax().range(), scalar.syntax().range()),
            scalar.syntax().text(),
            &to.to_string(),
        )
    }
}
