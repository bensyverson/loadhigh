//! The nearest-name suggestion of D-UNKNOWN-NAME, and its report.

use ldh_diag::{Code, Diagnostic};

use crate::check::Checker;

impl Checker<'_, '_> {
    /// The declared names closest to `name` in spelling, for D-UNKNOWN-NAME,
    /// joined by `, `; empty when none is near.
    pub fn nearest(&self, name: &str) -> String {
        let names = self
            .syms
            .defs
            .keys()
            .copied()
            .chain(self.scopes.iter().flatten().map(|(n, _)| *n));
        closest(name, names).join(", ")
    }

    /// D-UNKNOWN-NAME for `name` over `start..end`, with the nearest names
    /// when `nearest` is not empty and 08's wording without them when it is
    /// (rulings ▸ Twenty-fourth round 1, open question 18).
    /// A std module's name or a brought name another file's `use` declares
    /// gets the `use` as its remedy and fix (use_scope.rs).
    pub fn report_unknown(&mut self, name: &str, nearest: &str, start: usize, end: usize) {
        let d = unknown_name(self.syms, self.parse, name, nearest, (start, end));
        let d = if self.label.is_empty() {
            d
        } else {
            d.with_item(self.label.clone())
        };
        self.out.diags.push(d);
    }

    /// D-UNKNOWN-NAME for a name not declared, suggesting the nearest.
    pub fn report_undeclared(&mut self, name: &str, start: usize, end: usize) {
        let nearest = self.nearest(name);
        self.report_unknown(name, &nearest, start, end);
    }
}

/// D-UNKNOWN-NAME for `name` over `start..end` in `parse`'s file, with the
/// nearest names when `nearest` is not empty and 08's wording without them
/// when it is (rulings ▸ Twenty-fourth round 1, open question 18); a std
/// module's name or a brought name another file's `use` declares gets the
/// `use` as its remedy and fix (use_scope.rs). Not yet naming the item.
pub(crate) fn unknown_name(
    syms: &crate::symbols::Symbols<'_>,
    parse: &ldh_syntax::Parse,
    name: &str,
    nearest: &str,
    (start, end): (usize, usize),
) -> Diagnostic {
    let d = if nearest.is_empty() {
        Diagnostic::from_catalog_also(Code::UnknownName, parse.span(start, end), &[("name", name)])
            .expect("08's second wording for D-UNKNOWN-NAME")
    } else {
        Diagnostic::from_catalog(
            Code::UnknownName,
            parse.span(start, end),
            &[("name", name), ("nearest", nearest)],
        )
        .expect("08's template for D-UNKNOWN-NAME")
    };
    match syms.missing_use(name) {
        Some(line) => missing_use_fix(d, parse, &line),
        None => d,
    }
}

/// `d`, D-UNKNOWN-NAME in `parse`'s file for a name `line` (a `use`)
/// declares: that `use` as its remedy, and as its fix, inserted where the
/// file's `use` lines stand (rulings ▸ Seventieth round 1;
/// [`use_insertion`]). Both checkers attach it; a file's second naming of
/// the name keeps the remedy and loses the fix ([`one_fix_per_use`]).
pub(crate) fn missing_use_fix(d: Diagnostic, parse: &ldh_syntax::Parse, line: &str) -> Diagnostic {
    let d = d.with_remedy(crate::use_scope::missing_use_remedy(line));
    let (at, text) = use_insertion(parse, line);
    d.with_fix(parse.span(at, at), "", text)
        .expect("D-UNKNOWN-NAME is fixable where a use declares the name")
}

/// Where a `use` line goes in `parse`'s file, and the text inserted there
/// (review rv62 S1: it went at byte 0, above a header comment and the
/// `game` manifest, where the corpus writes its `use` lines after both).
/// After the file's last `use`; else after its `game` manifest, set apart
/// by a blank line; else above its first declaration and the comment lines
/// touching it, which are that declaration's, below any header set apart.
fn use_insertion(parse: &ldh_syntax::Parse, line: &str) -> (usize, String) {
    use ldh_syntax::ast::ItemKind;
    let source = parse.source();
    let items: Vec<_> = parse.file().items().collect();
    let range = |i: &ldh_syntax::ast::Item<'_>| {
        ldh_syntax::ast::Node::new(i.syntax(), i.source_text()).range()
    };
    let anchor = |kind| items.iter().rev().find(|i| i.kind == kind);
    let after = |end: usize| {
        source[end..]
            .find('\n')
            .map_or(source.len(), |n| end + n + 1)
    };
    let at_end = |at: usize| at == source.len() && !source.ends_with('\n');
    if let Some(u) = anchor(ItemKind::Use) {
        let at = after(range(u).1);
        let lead = if at_end(at) { "\n" } else { "" };
        return (at, format!("{lead}{line}\n"));
    }
    if let Some(g) = anchor(ItemKind::Game) {
        let at = after(range(g).1);
        let lead = if at_end(at) { "\n\n" } else { "\n" };
        return (at, format!("{lead}{line}\n"));
    }
    let first = items.first().map_or(source.len(), |i| range(i).0);
    let mut at = source[..first].rfind('\n').map_or(0, |n| n + 1);
    while at > 0 {
        let above = source[..at - 1].rfind('\n').map_or(0, |n| n + 1);
        if !source[above..at].trim_start().starts_with("//") {
            break;
        }
        at = above;
    }
    (at, format!("{line}\n"))
}

/// `diags` with each `use` insertion kept on the first diagnostic of its
/// file that carries it (review rv62 S2: two namings of a module gave two
/// identical fixes, so applying a file's fixes together wrote the `use`
/// twice). The remedy stays on every one.
pub(crate) fn one_fix_per_use(diags: &mut [Diagnostic]) {
    let mut seen = std::collections::HashSet::new();
    for d in diags.iter_mut().filter(|d| d.code == Code::UnknownName) {
        d.fixes.retain(|f| {
            !f.replacement.trim_start().starts_with("use ")
                || seen.insert((f.span.file.clone(), f.span.start, f.replacement.clone()))
        });
    }
}

/// D-UNKNOWN-NAME's remedy for `.member` where a value of `ty`, a known
/// type with no members, is expected (`let x: u8 = .up`, `-facing == .up`
/// with `-facing` a `v2`): "declare it" cannot be followed, since nothing
/// declares a member of `ty` (review rv60 S4). Both checkers word it so.
pub(crate) fn memberless_remedy(ty: &str, member: &str) -> String {
    format!("{ty} has no members: write a value of {ty} in place of .{member}")
}

/// The candidates within two edits of `name`, the closest ones only, sorted.
pub(crate) fn closest<'n>(name: &str, candidates: impl Iterator<Item = &'n str>) -> Vec<&'n str> {
    let mut best: Vec<(usize, &str)> = candidates
        .map(|n| (distance(name, n), n))
        .filter(|(d, _)| *d <= 2)
        .collect();
    best.sort();
    best.dedup();
    let Some(&(top, _)) = best.first() else {
        return Vec::new();
    };
    best.into_iter()
        .filter(|(d, _)| *d == top)
        .map(|(_, n)| n)
        .collect()
}

/// Levenshtein distance, for the nearest-name suggestion.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}
