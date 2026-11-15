//! Which operand cannot be typed alone, so its partner's type types it
//! (part 12 ▸ Typing, judge 2; operands.rs).

use ldh_syntax::ast::BinOp as SOp;

use super::super::tree::{Expr, ExprKind};
use super::operands::At;
use super::{Elab, Val};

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
/// D-TYPE-MISMATCH at its span (review rv81). Beside `==` or `!=`, an
/// `if` with such an operand for a value is typed by its partner too, so
/// `.Move` in `a == (if k { .Move } else { .Idle })` is judged as a value
/// of `a`'s union (review rv85 F4).
pub(super) fn operand_needs_context(op: SOp, e: &Expr<'_>) -> bool {
    needs_context(e) || (matches!(op, SOp::Eq | SOp::Ne) && compared_by_partner(e))
}

/// Whether `e`, a side of `==` or `!=`, is `.V(…)`, or an `if` one of
/// whose values is (or is a `.member`), at any depth.
fn compared_by_partner(e: &Expr<'_>) -> bool {
    match &e.kind {
        ExprKind::Call(c) => c.callee.is_variant(),
        ExprKind::If(_, a, b) => [a, b]
            .iter()
            .any(|v| needs_context(v) || compared_by_partner(v)),
        // `xs == [.A, .B]`: a list of such values is an array of the
        // partner's type, as two arrays compare (review rv103 F3).
        ExprKind::List(items) => items
            .iter()
            .any(|v| needs_context(v) || compared_by_partner(v)),
        _ => false,
    }
}

impl<'a> Elab<'a, '_> {
    /// The right side `r` typed beside the left, typed `l`: both values.
    pub(super) fn right_side(&mut self, at: &At, l: Val, r: &Expr<'a>) -> (Val, Val) {
        // A name that names nothing is typed by its typed partner on the
        // left, which may make it a member written bare (bare_members.rs).
        let bare = matches!(l, Val::Typed(_)) && self.unresolved_name_or_callee(r);
        if bare || operand_needs_context(at.op, r) {
            let l = self.settle(l);
            let rv = self.typed_by(at, r, &l);
            return (l, rv);
        }
        let rv = self.synth_beside(r, &l);
        (l, rv)
    }
}
