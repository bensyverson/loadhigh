//! Whether a `kill` ends the trail it runs on (04 §3; rulings ▸ Forty-ninth
//! round 8): the one judgment the flow walk (optional_stmts.rs ▸ leaves)
//! and the effects CFG (effects/cfg.rs) both make, so a statement after it
//! is unreachable and no path goes on from it.

use ldh_syntax::ast::{Expr, Node, exprs_of};

/// Whether `kill` statement `n` kills its own trail's owner: `kill self`,
/// `kill (self)`, or `kill` with no target. A `kill` of another actor goes
/// on.
pub(crate) fn kills_self(n: Node<'_>) -> bool {
    exprs_of(n).next().is_none_or(is_self)
}

fn is_self(e: Expr<'_>) -> bool {
    match e {
        Expr::Name(name) => name.name().is_some_and(|w| w.text == "self"),
        Expr::Paren(p) => p.inner().is_some_and(is_self),
        _ => false,
    }
}
