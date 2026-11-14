//! An `if` standing as an operand, judged value by value (review rv36 F9;
//! 03 ▸ Inference, Revision 93): one whose values have no one type was
//! Unknown, so it met any operand unchecked, and one whose values are all
//! literals was typed as one literal, so a literal among them the partner
//! does not hold went unjudged or was reported at the whole `if` (review
//! rv40 F2, P1). Each value is judged as the operand would be, against
//! each value of the other operand (itself an `if` or not; review rv40
//! F5), so `n + (if c { w } else { m })` is D-MIXED-TYPES as `n + w` is,
//! and `n + (if c { 1 } else { 300 })` is D-LITERAL-RANGE at `300`; where
//! every pair meets in one type, that is the result's.

use ldh_syntax::ast::Expr;

/// `e` with its parentheses taken off.
pub(crate) fn unparen(mut e: Expr<'_>) -> Expr<'_> {
    while let Expr::Paren(p) = e {
        match p.inner() {
            Some(i) => e = i,
            None => break,
        }
    }
    e
}
