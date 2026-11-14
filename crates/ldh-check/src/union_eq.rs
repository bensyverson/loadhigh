//! `==` and `!=` on a union: D-UNION-EQUALITY is the elaborator's
//! (elab/union_compare.rs; question 428 (c)). This walk types such a
//! comparison Unknown, so that it says nothing more of it.
//!
//! These functions sit on the cycle of a chain of nested calls
//! (`g(a == g(a == …))`, tests/depth.rs).

use ldh_syntax::ast::{BinExpr, Expr};

use crate::check::Checker;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// The right side `rhs` of comparison `b`, whose left side is typed
    /// `l`: typed against `l` (`m == .calm`); Unknown where either side is
    /// a union.
    #[inline(never)]
    pub(crate) fn compared(&mut self, b: BinExpr<'a>, rhs: Expr<'a>, l: &Ty) -> Ty {
        let r = self.expr_expecting(rhs, l);
        if union_compared([(b.lhs(), l), (Some(rhs), &r)]) {
            return Ty::Unknown;
        }
        r
    }

    /// `.calm == m` or `Act.Idle == a`, variant `lhs` on the left of
    /// comparison `b`: the right side is typed first and the variant
    /// against it (rulings ▸ Twenty-fifth round 1).
    #[inline(never)]
    pub(crate) fn member_compared(&mut self, lhs: Expr<'a>, rhs: Expr<'a>) {
        let r = if self.is_variant(rhs) {
            self.expr_expecting(rhs, &Ty::Unknown)
        } else {
            self.expr(rhs)
        };
        self.expr_expecting(lhs, &r);
    }

    /// Whether `e`, parentheses aside, is a variant or member written as a
    /// value: `.V`, `.V(…)`, `Q.V` or `Q.V(…)` for a union `Q`.
    pub(crate) fn is_variant(&self, e: Expr<'a>) -> bool {
        match e {
            Expr::Member(_) => true,
            Expr::Field(f) => self.qualifying_union(f).is_some(),
            Expr::Call(c) => c.callee().is_some_and(|c| self.is_variant(c)),
            Expr::Paren(p) => p.inner().is_some_and(|i| self.is_variant(i)),
            _ => false,
        }
    }
}

/// Whether either of `sides`, each typed, is a union, not beside `none`
/// (none_operand.rs's one D-TYPE-MISMATCH, review rv63 F4).
fn union_compared(sides: [(Option<Expr<'_>>, &Ty); 2]) -> bool {
    let none = |e: Option<Expr<'_>>| {
        e.is_some_and(|e| crate::mismatch::is_none(crate::operand_ifs::unparen(e)))
    };
    if sides.iter().any(|(e, _)| none(*e)) {
        return false;
    }
    sides.iter().any(|(_, t)| matches!(t, Ty::Union(_)))
}
