//! A test's `set place = value` (02 ▸ Tests): the place is typed as a
//! write's is, so what it reaches through is judged as any access is (a
//! pool's subscript is `Kind?`, so `set walkers[0].pos = …` is
//! D-OPTIONAL-UNCHECKED and `set walkers[0]?.pos = …` is the chain form,
//! the optional-chaining design ▸ P14), and the value is held to it. A test
//! may set what a body may not (a single kind's field, a read-only one), so
//! no write rule is applied.

use ldh_syntax::ast::{Expr, Node, Place};

use crate::check::Checker;

impl<'a> Checker<'a, '_> {
    /// Checks test statement `n` when it is a `set`; whether it was.
    #[inline(never)]
    pub(crate) fn test_set(&mut self, n: Node<'a>) -> bool {
        if n.words().next().map(|w| w.text) != Some("set") {
            return false;
        }
        let Some(place) = n.child(ldh_syntax::NodeKind::Place).map(Place) else {
            return false;
        };
        let target = self.place(place, false);
        if let Some(value) = n.children().find_map(Expr::cast) {
            let v = self.expr_expecting(value, &target);
            let name = place.0.text().trim();
            self.check_value(&target, &v, value, "field", name, n);
        }
        true
    }
}
