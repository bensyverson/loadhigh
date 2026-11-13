//! A test of an optional against `none`: `s != none` or `s == none`, either
//! side. It is a `bool` and narrows nothing (rulings ▸ Seventy-sixth round
//! 1); D-NEVER-NONE judges it on a name known to exist
//! (optional_never.rs), and an early exit on `== none` picks
//! D-OPTIONAL-UNCHECKED's remedy (early_exit.rs).

use ldh_syntax::ast::{BinOp, Expr, LitKind};

fn is_none(e: Option<Expr<'_>>) -> bool {
    matches!(e, Some(Expr::Literal(l)) if l.kind() == LitKind::None)
}

/// `s != none` or `s == none` (either side): the side that is not `none`,
/// and whether the operator is `!=`.
pub(crate) fn none_test(b: ldh_syntax::ast::BinExpr<'_>) -> Option<(Expr<'_>, bool)> {
    let ne = match b.op()? {
        BinOp::Ne => true,
        BinOp::Eq => false,
        _ => return None,
    };
    let (l, r) = (b.lhs(), b.rhs());
    let s = if is_none(r) {
        l
    } else if is_none(l) {
        r
    } else {
        None
    };
    Some((s?, ne))
}
