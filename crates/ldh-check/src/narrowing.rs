//! D-NARROWING: a wider number stored in a narrower place, with the remedy's
//! clamp written for the site (08 ▸ D-NARROWING, Revision 91).

use ldh_diag::Code;
use ldh_syntax::ast::Node;

use crate::check::Checker;
use crate::ty::IntTy;

impl<'a> Checker<'a, '_> {
    /// D-NARROWING at `stmt`: `expr`, of type `from`, stored in `what`
    /// `name` of type `to`; `clamp` is the remedy's clamp of `expr`.
    pub(crate) fn narrowing(
        &mut self,
        stmt: Node<'a>,
        (from, to): (&str, &str),
        expr: &str,
        what: &str,
        name: &str,
        clamp: &str,
    ) {
        let (start, end) = stmt.range();
        if !crate::shadow::ON {
            self.report(
                Code::Narrowing,
                start,
                end,
                &[
                    ("from", from),
                    ("expr", expr),
                    ("to", to),
                    ("what", what),
                    ("field", name),
                    ("clamp", clamp),
                ],
            );
        }
    }
}

/// D-NARROWING's clamp of `expr`, of type `from`, into `to`'s range, at
/// whichever bound `from` can pass: `min(total, 255)` for a `u16` into a
/// `u8`, `max(0, d)` for an `i8`, `clamp(h, 0, 255)` for an `i16`.
pub(crate) fn int_clamp(expr: &str, from: IntTy, to: IntTy) -> String {
    let (lo, hi) = (to.min(), to.max());
    if from.min() >= lo {
        format!("min({expr}, {hi})")
    } else if from.max() <= hi {
        format!("max({lo}, {expr})")
    } else {
        format!("clamp({expr}, {lo}, {hi})")
    }
}
