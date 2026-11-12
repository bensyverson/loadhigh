//! A `return`'s value against the callable's declared return type, as an
//! argument's value is against its parameter (args.rs): D-TYPE-MISMATCH,
//! a number never mismatching a number and an Unknown side silent (checker
//! gap audit, unit 1). D-NARROWING and D-LITERAL-RANGE do not name a return
//! among their places (08), so a wider integer returned is not refused yet.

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
        let (want, name) = match self.owner {
            Owner::Callable(c, _) => (
                self.syms.callable(c).map_or(Ty::Unknown, |s| s.ret.clone()),
                c,
            ),
            _ => (Ty::Unknown, ""),
        };
        let got = self.expr_expecting(e, &want);
        if self.optional_result(&got, e, crate::chain_misuse::Misuse::Returned) {
            return;
        }
        self.check_mismatch(&want, &got, e, &format!("return of {name}"));
    }
}
