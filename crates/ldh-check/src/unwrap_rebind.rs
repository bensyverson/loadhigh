//! D-UNWRAP-NOT-LOCAL's suggestion (diagnostics audit ▸ Part 1 §5): `if
//! let target {` binds a new local, `if let t = target {`, and each read
//! of `target` the unwrap covers reads `t`: the rest of an `if`'s
//! condition and its block, or what follows a `guard` in its block, its
//! `else` left out. None where one of those writes or lends the name,
//! which would then write the local; `self.NAME` written or lent is such
//! a write of the name. Added after the two checkers'
//! reports are merged, so it reads the one diagnostic each site keeps.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Node;
use ldh_syntax::{NodeKind, Parse};

use crate::renames::{Stands, has_word, self_written, stands};

/// Adds the rebinding suggestion to each D-UNWRAP-NOT-LOCAL in `diags`.
pub(crate) fn suggest(files: &[Parse], diags: &mut [Diagnostic]) {
    for d in diags.iter_mut() {
        if d.code != Code::UnwrapNotLocal || !d.suggestions.is_empty() {
            continue;
        }
        let Some(parse) = files.iter().find(|p| p.file_name() == d.primary.file) else {
            continue;
        };
        if let Some(with) = rebound(d, parse) {
            *d = with;
        }
    }
}

/// `d` with the suggestion, where one fits.
fn rebound(d: &Diagnostic, parse: &Parse) -> Option<Diagnostic> {
    let src = parse.source();
    let (start, end) = (d.primary.start, d.primary.end);
    let name = src.get(start..end)?;
    let nodes: Vec<Node<'_>> = parse
        .root()
        .descendants()
        .into_iter()
        .map(|n| Node::new(n, src))
        .collect();
    let within = |n: &Node<'_>, at: usize| {
        let (s, e) = n.range();
        s <= at && at < e
    };
    // The innermost `if` or `guard` whose own clause unwraps the name.
    let stmt = nodes
        .iter()
        .filter(|n| matches!(n.kind(), NodeKind::IfStmt | NodeKind::GuardStmt))
        .filter(|n| {
            n.children()
                .any(|c| c.kind() == NodeKind::UnwrapClause && within(&c, start))
        })
        .min_by_key(|n| n.range().1 - n.range().0)?;
    let region = match stmt.kind() {
        NodeKind::IfStmt => (
            end,
            stmt.children()
                .find(|c| c.kind() == NodeKind::Block)?
                .range()
                .1,
        ),
        _ => {
            let block = nodes
                .iter()
                .filter(|n| n.kind() == NodeKind::Block && within(n, start))
                .filter(|n| n.range() != stmt.range())
                .min_by_key(|n| n.range().1 - n.range().0)?;
            (end, block.range().1)
        }
    };
    let skipped = match stmt.kind() {
        NodeKind::GuardStmt => stmt.child(NodeKind::Block).map(|b| b.range()),
        _ => None,
    };
    let new = ["t", "s", "u", "v"]
        .into_iter()
        .filter(|w| *w != name)
        .find(|w| !has_word(src, w))?;
    let mut reads = Vec::new();
    for n in nodes.iter().filter(|n| n.kind() != NodeKind::Error) {
        for t in n.tokens() {
            let (s, e) = (t.start, t.end());
            if s < region.0 || e > region.1 || &src[s..e] != name {
                continue;
            }
            if skipped.is_some_and(|(bs, be)| bs <= s && e <= be) {
                continue;
            }
            match stands(src, s, e) {
                Stands::Read => reads.push((s, e)),
                Stands::Written => return None,
                Stands::Member if self_written(src, s, e) => return None,
                Stands::Member | Stands::Label => {}
            }
        }
    }
    reads.sort_unstable();
    reads.dedup();
    let mut out = d
        .clone()
        .with_suggestion(parse.span(start, start), "", format!("{new} = "))
        .ok()?;
    for (s, e) in reads {
        out = out.with_suggestion(parse.span(s, e), name, new).ok()?;
    }
    Some(out)
}
