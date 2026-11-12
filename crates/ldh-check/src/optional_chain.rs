//! Optional chaining `b?.vx` and the default operator `a ?? d` (rulings ▸
//! Fifty-first round 12 to 16), which ldh-syntax parses but this checker
//! does not type yet: each is Unknown, with no diagnostic of its own, and
//! only its operands are checked. Typing a chain, D-OPTIONAL-RESULT and the
//! D-NEVER-NONE cases are leaf `5MZetN`.

use ldh_syntax::ast::{CoalesceExpr, OptFieldExpr};

use crate::check::Checker;
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// `b?.vx`: the base is checked, and the chain is Unknown.
    #[inline(never)]
    pub(crate) fn opt_field(&mut self, f: OptFieldExpr<'a>) -> Ty {
        if let Some(base) = f.base() {
            self.expr(base);
        }
        Ty::Unknown
    }

    /// `a ?? d`: both sides are checked, and the result is Unknown.
    #[inline(never)]
    pub(crate) fn coalesce(&mut self, c: CoalesceExpr<'a>) -> Ty {
        if let Some(l) = c.lhs() {
            self.expr(l);
        }
        if let Some(r) = c.rhs() {
            self.expr(r);
        }
        Ty::Unknown
    }
}
