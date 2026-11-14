//! A `return`'s value against the callable's declared return type, as an
//! argument's value is against its parameter (args.rs): D-TYPE-MISMATCH,
//! a number never mismatching a number and an Unknown side silent (checker
//! gap audit, unit 1). A literal the return type does not hold is
//! D-LITERAL-RANGE, as the elaborator says (review rv55 F10); D-NARROWING
//! names no return among its places (08), so a wider integer returned is
//! not refused yet.

use ldh_syntax::ast::{Expr, Node};

use crate::check::{Checker, Owner};
use crate::ty::Ty;

impl<'a> Checker<'a, '_> {
    /// Checks the value of the `return` statement `n`. Out of line, so the
    /// statement walk's frames stay as small as they were (tests/depth.rs).
    pub fn return_value(&mut self, n: Node<'a>) {
        let Some(e) = n.children().find_map(Expr::cast) else {
            return;
        };
        let want = match self.owner {
            Owner::Callable(c, _) => self.syms.callable(c).map_or(Ty::Unknown, |s| s.ret.clone()),
            _ => Ty::Unknown,
        };
        let got = self.expr_expecting(e, &want);
        if self.optional_result(&got, e) {
            return;
        }
        // A literal takes the return type, which must hold it, as an
        // argument's does (args.rs ▸ checked_argument) and as the
        // elaborator judges it (review rv55 F10: `return max(1, 300)` from
        // a `u8` fn checked clean); a wider typed value is not refused.
        // A fixed-point literal into an integer is no range question but a
        // mismatch (review rv59 F2).
        let range_question = matches!(
            (&got, &want),
            (Ty::IntLit(_), Ty::Int(_) | Ty::Fx | Ty::Px) | (Ty::FixedLit, Ty::Fx | Ty::Px)
        );
        if range_question {
            self.value_into(&want, &got, e);
            return;
        }
        self.refused_value(&want, &got, e);
    }
}
