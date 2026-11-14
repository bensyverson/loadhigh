//! `~` on a literal straight into an integer place flips within the place's
//! type (rulings ▸ Fifty-second round 8): `let m: u8 = ~0` is 255 and `~0`
//! into a `u16` is 65,535. Elsewhere `~` on a literal is exact, -1 for
//! `~0` (expr.rs), as unary minus is. A literal whose exact complement the
//! type holds is that complement (`~(-4)` is 3 in a `u8`); one the type
//! holds is flipped in its bits; one neither fits keeps its exact
//! complement, which the place then finds out of range (`~300` in a `u8`).
//! Beside a typed integer partner of an operator whose literal operand
//! takes the other's type, the partner's type is such a place: `y & ~1`
//! with `y: u8` is 254 (04 §6, Revision 84, the integrator's decision
//! extending round 8).

use ldh_syntax::ast::{Expr, UnOp};

use crate::const_values::wrap;
use crate::ty::IntTy;

/// The literal `~v`, of exact value `c`, is in a place of type `t`.
pub(crate) fn flipped(c: i64, t: IntTy) -> i64 {
    if !t.holds(c) && t.holds(!c) {
        wrap(c, t)
    } else {
        c
    }
}

/// Whether `e`, in parentheses or not, is `~` on an operand.
pub(crate) fn is_complement(e: Expr<'_>) -> bool {
    let mut inner = e;
    while let Expr::Paren(p) = inner {
        let Some(i) = p.inner() else { return false };
        inner = i;
    }
    matches!(inner, Expr::Unary(u) if u.op() == Some(UnOp::BitNot))
}
