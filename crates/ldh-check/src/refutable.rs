//! Which patterns match every value, and D-LET-REFUTABLE: a `let` with no
//! `else` must have one (rulings ▸ Twenty-ninth round 8, open question 39).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{LetStmt, Name, Pattern, PatternShape};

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

/// The reserved words `true`, `false`, `none` and `back` that stand as
/// `p` or as a part of its tuples: where a binder could stand.
fn keywords_as_binders<'a>(p: Pattern<'a>, out: &mut Vec<Name<'a>>) {
    match p.shape() {
        PatternShape::Keyword(k) => out.push(k),
        PatternShape::Tuple(subs) => {
            for s in subs {
                keywords_as_binders(s, out);
            }
        }
        _ => {}
    }
}

/// [`irrefutable`], with a keyword where a binder could stand counted as
/// one: it was reported as the reserved name it is.
fn irrefutable_but_keywords(p: Pattern<'_>) -> bool {
    match p.shape() {
        PatternShape::Keyword(_) => true,
        PatternShape::Tuple(subs) => subs.into_iter().all(irrefutable_but_keywords),
        _ => irrefutable(p),
    }
}

impl<'a> Checker<'a, '_> {
    /// D-LET-REFUTABLE at the pattern of `l`, a `let` with no `else`, when
    /// the pattern may fail: what to do then is the author's, so no fix.
    /// A literal `true`, `false`, `none` or `back` where a binder could
    /// stand is D-RESERVED-NAME instead, as after `var` (leaf `rCQjxT`):
    /// with no `else`, a test that binds nothing is not what was meant.
    pub fn let_refutable(&mut self, l: LetStmt<'a>) {
        let Some(p) = l.pattern() else { return };
        if irrefutable(p) {
            return;
        }
        let mut keywords = Vec::new();
        keywords_as_binders(p, &mut keywords);
        for k in &keywords {
            let span = self.parse.span(k.token.start, k.token.end());
            let d = Diagnostic::new(
                Code::ReservedName,
                span,
                format!("`{}` is a reserved word", k.text),
            )
            .with_remedy("rename it");
            self.out.diags.push(d);
        }
        if !keywords.is_empty() && irrefutable_but_keywords(p) {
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
