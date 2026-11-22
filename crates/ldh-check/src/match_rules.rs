//! The rules on a `match` as a whole and on a `let`'s pattern alone
//! (pattern_rules.rs has the rest): D-MATCH-NOT-EXHAUSTIVE, with its fix,
//! and D-LET-REFUTABLE with D-RESERVED-NAME for a keyword where a binder
//! could stand.

use std::collections::HashMap;

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{LetStmt, MatchStmt, Name, Pattern, PatternShape};

use crate::implicit::Members;
use crate::pattern_rules::{Qualifier, Rules};
use crate::ty::Ty;

impl<'a> Rules<'a, '_> {
    /// D-MATCH-NOT-EXHAUSTIVE: a match on a union, an enum or a table's
    /// rows names every variant, or has a catch-all arm. A guarded arm
    /// covers nothing. Its fix adds the missing arms with empty bodies
    /// (question 361 (a)).
    pub fn exhaustive(&mut self, m: MatchStmt<'a>, ty: &Ty) {
        let mut fields = HashMap::new();
        let (tname, names): (&str, Vec<&str>) = match ty {
            Ty::Union(u) => match self.syms.unions.get(u.as_str()) {
                Some(vs) => {
                    fields.extend(vs.iter().map(|v| (v.name, v.fields.len())));
                    (u, vs.iter().map(|v| v.name).collect())
                }
                None => return,
            },
            Ty::Enum(e) => match self.syms.enum_members(e.as_str()) {
                Some(ms) => (e, ms.clone()),
                None => return,
            },
            // A table's rows, as an enum's members (question 300).
            Ty::Row(t, _) => match self.syms.tables.get(t.as_str()) {
                Some(s) if !s.names.is_empty() => (t, s.names.clone()),
                _ => return,
            },
            _ => return,
        };
        let mut covered: Vec<&str> = Vec::new();
        for arm in m.arms() {
            if arm.syntax().has_word("if") {
                continue;
            }
            let Some(p) = arm.pattern() else { continue };
            let (last, subs, bare) = match p.shape() {
                PatternShape::Wildcard => return,
                // A qualifier that names nothing is D-UNKNOWN-NAME; counting
                // its arm missing too would report the one slip twice.
                PatternShape::Path { path, subs } => match self.qualifier(&path) {
                    Qualifier::Untyped => return,
                    // A qualified pattern of another type matches nothing.
                    Qualifier::Typed(q, _) if Members::of(&q).map(Members::name) != Some(tname) => {
                        continue;
                    }
                    _ => match path.last() {
                        Some(last) => (last.text, subs, path.len() == 1),
                        None => continue,
                    },
                },
                PatternShape::Member { name, subs } => (name.text, subs, false),
                _ => continue,
            };
            // A sub-pattern that does not match every value narrows the
            // arm, which then covers nothing (rulings ▸ Twenty-fifth round 3).
            if subs
                .as_ref()
                .is_some_and(|s| !s.iter().all(|p| irrefutable(*p)))
            {
                continue;
            }
            if names.contains(&last) {
                // A bare member is D-BARE-MEMBER, and still counts for its
                // member, so the slip reports once.
                covered.push(last);
            } else if bare && subs.is_none() {
                return; // a binder catches everything
            }
        }
        let missing: Vec<&str> = names.into_iter().filter(|n| !covered.contains(n)).collect();
        if !missing.is_empty() {
            let arms: Vec<String> = missing
                .iter()
                .map(|n| match fields.get(n) {
                    Some(&k) if k > 0 => format!(".{n}({})", vec!["_"; k].join(", ")),
                    _ => format!(".{n}"),
                })
                .collect();
            let missing = missing.join(", ");
            // A row type is named `foe_kinds.Row`, its table `foe_kinds`.
            let shown = ty.to_string();
            let (start, end) = m.syntax().range();
            let mut d = self.catalog(
                Code::MatchNotExhaustive,
                start,
                end,
                &[("ty", &shown), ("missing", &missing)],
            );
            if let Some((s, e, text)) = self.arms_fix(m, &arms) {
                let old = &self.parse.source()[s..e];
                d = d
                    .with_fix(self.parse.span(s, e), old, text)
                    .expect("D-MATCH-NOT-EXHAUSTIVE is fixable");
            }
            self.diags.push(d);
        }
    }

    /// The edit that adds `arms`, each `ARM => { }`, before the closing
    /// brace of `m`: on lines of their own, indented as its arms are (or a
    /// step in from the `match` when they share its line); a comma ending
    /// the last arm on the brace's line goes, since a line ends it.
    fn arms_fix(&self, m: MatchStmt<'a>, arms: &[String]) -> Option<(usize, usize, String)> {
        let src = self.parse.source();
        let (start, end) = m.syntax().range();
        let close = end.checked_sub(1)?;
        if src.as_bytes().get(close) != Some(&b'}') {
            return None;
        }
        let match_indent = indent_of(src, start);
        let arm_indent = m
            .arms()
            .last()
            .map(|a| a.syntax().range().0)
            .filter(|&a| src[line_start(src, a)..a].trim().is_empty())
            .map_or_else(
                || format!("{match_indent}  "),
                |a| indent_of(src, a).to_owned(),
            );
        let lines: Vec<String> = arms
            .iter()
            .map(|a| format!("{arm_indent}{a} => {{ }}"))
            .collect();
        let brace_line = line_start(src, close);
        if src[brace_line..close].trim().is_empty() {
            let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
            return Some((brace_line, brace_line, text));
        }
        let before = src[..close].trim_end();
        let from = if before.ends_with(',') {
            before.len() - 1
        } else {
            before.len()
        };
        Some((
            from,
            close,
            format!("\n{}\n{match_indent}", lines.join("\n")),
        ))
    }

    /// D-LET-REFUTABLE at the pattern of `l`, a `let` with no `else`, when
    /// the pattern may fail: what to do then is the author's, so no fix.
    /// A literal `true`, `false`, `none` or `back` where a binder could
    /// stand is D-RESERVED-NAME instead, as after `var` (leaf `rCQjxT`):
    /// with no `else`, a test that binds nothing is not what was meant.
    pub fn let_refutable(&mut self, l: LetStmt<'a>) {
        if l.else_block().is_some() {
            return;
        }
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
            self.diags.push(d);
        }
        if !keywords.is_empty() && irrefutable_but_keywords(p) {
            return;
        }
        let value = l.value().map_or("", |v| v.syntax().text());
        let (start, end) = p.syntax().range();
        let d = self.catalog(
            Code::LetRefutable,
            start,
            end,
            &[("pattern", p.syntax().text()), ("value", value)],
        );
        // ` else { return }` leaves where the pattern fails, in a body
        // with no result (diagnostics audit ▸ Part 1).
        let d = match l.value() {
            Some(v) if crate::insertion::bare_return_leaves(self.parse, start) => {
                let at = v.syntax().range().1;
                d.clone()
                    .with_suggestion(self.parse.span(at, at), "", " else { return }")
                    .unwrap_or(d)
            }
            _ => d,
        };
        self.diags.push(d);
    }
}

/// Where the line holding byte `at` of `src` starts.
fn line_start(src: &str, at: usize) -> usize {
    src[..at].rfind('\n').map_or(0, |i| i + 1)
}

/// The spaces and tabs that start the line holding byte `at`.
fn indent_of(src: &str, at: usize) -> &str {
    let line = &src[line_start(src, at)..];
    let n = line.len() - line.trim_start_matches([' ', '\t']).len();
    &line[..n]
}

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
