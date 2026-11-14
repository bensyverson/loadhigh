//! Which operand cannot be typed alone, so its partner's type types it
//! (part 12 ▸ Typing, judge 2; operands.rs).

use ldh_syntax::ast::BinOp as SOp;

use super::super::tree::{Expr, ExprKind};

/// Whether `e` cannot be typed alone, so its partner's type types it: a
/// `.member`, a tuple, or `rand(a, b)`.
pub(super) fn needs_context(e: &Expr<'_>) -> bool {
    match &e.kind {
        ExprKind::Member(_) | ExprKind::Tuple(_) => true,
        ExprKind::Call(c) => c.callee.is_rand(),
        _ => false,
    }
}

/// Whether `e`, an operand of `op`, is typed by its partner: what
/// [`needs_context`] says, or `.V(…)` beside `==` or `!=`, so that its
/// payload is judged (12 Revision 79). Beside any other operator it is
/// typed alone, its one fault D-ANNOTATION-NEEDED, not also a
/// D-TYPE-MISMATCH at its span (review rv81).
pub(super) fn operand_needs_context(op: SOp, e: &Expr<'_>) -> bool {
    needs_context(e)
        || (matches!(op, SOp::Eq | SOp::Ne)
            && matches!(&e.kind, ExprKind::Call(c) if c.callee.is_variant()))
}
