//! Which patterns match every value, and D-LET-REFUTABLE: a `let` with no
//! `else` must have one (rulings ▸ Twenty-ninth round 8, open question 39).

use ldh_diag::Code;
use ldh_syntax::ast::{LetStmt, Pattern, PatternShape};

use crate::check::Checker;

/// Whether `p` matches every value: `_`, a single name (a binder), or a
/// tuple of those. Decided by the pattern's shape alone; a member of a
/// one-member enum is not special-cased.
pub(crate) fn irrefutable(p: Pattern<'_>) -> bool {
    match p.shape() {
        PatternShape::Wildcard => true,
        PatternShape::Path { path, subs: None } => path.len() == 1,
        PatternShape::Tuple(subs) => subs.into_iter().all(irrefutable),
        _ => false,
    }
}

impl<'a> Checker<'a, '_> {
    /// D-LET-REFUTABLE at the pattern of `l`, a `let` with no `else`, when
    /// the pattern may fail: what to do then is the author's, so no fix.
    pub fn let_refutable(&mut self, l: LetStmt<'a>) {
        let Some(p) = l.pattern() else { return };
        if irrefutable(p) {
            return;
        }
        let value = l.value().map_or("", |v| v.syntax().text());
        self.report_at(
            Code::LetRefutable,
            p.syntax(),
            &[("pattern", p.syntax().text()), ("value", value)],
        );
    }
}
