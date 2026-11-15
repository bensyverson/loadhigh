//! D-LEGEND-SPAWN-SINGLE (08 Revision 331, leaf `6YbD35`): a legend entry
//! that spawns a kind with no `in <pool>` makes the kind's one actor (04
//! §3: a single actor is a one-slot pool), so on more than one cell of its
//! map every cell past the first made nothing, with no diagnostic and no
//! run error. A map's cells are its declaration's text (09 ▸ Map), so they
//! are counted here, its `{c*n}` runs expanded; a row asset_maps.rs cannot
//! read is its gap, and counts nothing.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Node;
use ldh_syntax::{Parse, TokenKind};

use super::Elab;
use super::asset_maps::{char_of, expand, grid_lines};

impl Elab<'_, '_> {
    /// D-LEGEND-SPAWN-SINGLE for each of `entries`, map `node`'s legend
    /// entries, that spawns a kind with no pool on more than one cell.
    pub(super) fn legend_single(
        &self,
        parse: &Parse,
        node: Node<'_>,
        name: &str,
        entries: &[Node<'_>],
    ) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        for e in entries.iter().copied() {
            let words: Vec<&str> = e.words().map(|w| w.text).collect();
            let Some(i) = words.iter().position(|w| *w == "spawn") else {
                continue;
            };
            let Some(kind) = words.get(i + 1).copied() else {
                continue;
            };
            if words.get(i + 2) == Some(&"in") || self.decls.kinds.id(kind).is_none() {
                continue;
            }
            let Some(at) = e.tokens().find(|t| t.kind == TokenKind::Char) else {
                continue;
            };
            let ch_text = at.text(node.source);
            let Some(ch) = char_of(ch_text) else { continue };
            let cells = cells_of(node, ch);
            if cells < 2 {
                continue;
            }
            let cells_text = cells.to_string();
            let fallback = pool_name(kind);
            let pool = self.pool_of(kind);
            let d = Diagnostic::from_catalog(
                Code::LegendSpawnSingle,
                parse.span(at.start, at.end()),
                &[
                    ("ch", ch_text),
                    ("map", name),
                    ("kind", kind),
                    ("cells", &cells_text),
                    ("pool", pool.unwrap_or(&fallback)),
                ],
            )
            .expect("08's template for D-LEGEND-SPAWN-SINGLE");
            out.push(match pool {
                Some(p) => {
                    d.with_remedy(format!("spawn into a pool of {kind}: spawn {kind} in {p}"))
                }
                None => d,
            });
        }
        out
    }

    /// The first pool of `kind` by name, if the program declares one.
    fn pool_of(&self, kind: &str) -> Option<&str> {
        self.decls
            .syms
            .pools
            .iter()
            .filter(|(_, p)| p.kind == kind)
            .map(|(n, _)| *n)
            .min()
    }
}

/// How many cells of map `node` hold `ch`: none where its text is missing
/// or a row has a malformed run.
fn cells_of(node: Node<'_>, ch: char) -> usize {
    let Some(raw) = node
        .tokens()
        .find(|t| t.kind == TokenKind::RawString)
        .map(|t| t.text(node.source))
    else {
        return 0;
    };
    let mut n = 0;
    for line in grid_lines(raw) {
        let Some(row) = expand(line) else { return 0 };
        n += row.iter().filter(|c| **c == ch).count();
    }
    n
}

/// The pool name the remedy offers for `kind`: `Dot` gives `dots`.
fn pool_name(kind: &str) -> String {
    let mut cs = kind.chars();
    let first: String = cs
        .next()
        .map(|c| c.to_lowercase().collect())
        .unwrap_or_default();
    format!("{first}{}s", cs.as_str())
}
