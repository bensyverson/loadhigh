//! `~` on a literal straight into an integer place flips within the place's
//! type (rulings ▸ Fifty-second round 8): `let m: u8 = ~0` is 255 and `~0`
//! into a `u16` is 65,535. Elsewhere `~` on a literal is exact, -1 for
//! `~0` (expr.rs), as unary minus is. A literal whose exact complement the
//! type holds is that complement (`~(-4)` is 3 in a `u8`); one the type
//! holds is flipped in its bits; one neither fits keeps its exact
//! complement, which the place then finds out of range (`~300` in a `u8`).

use ldh_syntax::ast::{Expr, UnOp, UnaryExpr};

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

impl<'a> Checker<'a, '_> {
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
