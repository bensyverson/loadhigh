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

use ldh_syntax::ast::{BinExpr, BinOp, Expr, UnOp, UnaryExpr};

use crate::check::Checker;
use crate::const_values::wrap;
use crate::ty::{IntTy, Ty};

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

/// Whether a literal operand of `op` takes the other operand's type, so
/// that type is a place for a complemented literal: arithmetic, bitwise
/// and comparison operators, not a shift (whose left literal needs its
/// type written: 04 §6), a range or logic.
pub(crate) fn takes_partner_type(op: BinOp) -> bool {
    !matches!(
        op,
        BinOp::Shl | BinOp::Shr | BinOp::Range | BinOp::RangeIncl | BinOp::And | BinOp::Or
    )
}

impl<'a> Checker<'a, '_> {
    /// `y & ~1`, binary `b` with operands typed `l` and `r`: `~` on a
    /// literal beside a typed integer partner flips within the partner's
    /// type, as in a place, and the flipped value is recorded for the
    /// operand. Out of line: it runs from `binary_level`, on the
    /// nested-call cycle (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn complement_partners(&mut self, b: BinExpr<'a>, l: &mut Ty, r: &mut Ty) {
        if !b.op().is_some_and(takes_partner_type) {
            return;
        }
        let flip = |c: &mut Self, e: Option<Expr<'a>>, lit: &mut Ty, partner: &Ty| {
            let (Some(e), Ty::IntLit(v), Ty::Int(t)) = (e, &*lit, partner) else {
                return;
            };
            if !is_complement(e) {
                return;
            }
            *lit = Ty::IntLit(flipped(*v, *t));
            let key = c.key(e.syntax());
            c.out.expr_types.insert(key, lit.clone());
        };
        flip(self, b.lhs(), l, r);
        flip(self, b.rhs(), r, l);
    }

    /// The type of `~e`, `u`, where its context expects `want`: a literal
    /// flipped within an integer `want`; None (type it as usual) for any
    /// other operator or context. Out of line: it runs from
    /// `expecting_inner`, on the nested-call cycle (tests/depth.rs).
    #[inline(never)]
    pub(crate) fn complement_expecting(&mut self, u: UnaryExpr<'a>, want: &Ty) -> Option<Ty> {
        let (Some(UnOp::BitNot), Ty::Int(t)) = (u.op(), want) else {
            return None;
        };
        Some(match self.expr(Expr::Unary(u)) {
            Ty::IntLit(c) => Ty::IntLit(flipped(c, *t)),
            ty => ty,
        })
    }

    /// The type of cast operand `o`, typed `ty`, against the cast's integer
    /// `target`, a place too: `~0 as u8` is 255. Records the flipped value.
    pub(crate) fn complement_cast(&mut self, o: Expr<'a>, ty: Ty, target: &Ty) -> Ty {
        let (Ty::IntLit(c), Ty::Int(t)) = (&ty, target) else {
            return ty;
        };
        let mut inner = o;
        while let Expr::Paren(p) = inner {
            let Some(i) = p.inner() else { return ty };
            inner = i;
        }
        if !matches!(inner, Expr::Unary(u) if u.op() == Some(UnOp::BitNot)) {
            return ty;
        }
        let flipped = Ty::IntLit(flipped(*c, *t));
        let key = self.key(o.syntax());
        self.out.expr_types.insert(key, flipped.clone());
        flipped
    }
}
