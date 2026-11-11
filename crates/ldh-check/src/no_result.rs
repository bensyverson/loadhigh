//! D-NO-RESULT (rulings ▸ Forty-sixth round 9, question 180): a call that
//! declares no result, typed `()`, where a value stands. Every value is
//! typed through `Checker::expr`, and a call statement never is, so the
//! check sits there; a match arm's body, the one expression standing as a
//! statement, is typed by `statement_expr`, which skips it. Reported at
//! the call (or its `await`) only, so a paren or an `if` around it adds
//! nothing.

use ldh_diag::Code;
use ldh_syntax::ast::Expr;

use crate::check::Checker;

/// Reports D-NO-RESULT at `e`, typed `()`, when it is a call or an await.
#[inline(never)]
pub(crate) fn no_result<'a>(c: &mut Checker<'a, '_>, e: Expr<'a>) {
    if !matches!(e, Expr::Call(_) | Expr::Await(_)) {
        return;
    }
    let node = e.syntax();
    c.report_at(Code::NoResult, node, &[("call", node.text())]);
}
