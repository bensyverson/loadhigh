//! What the checks moved here from the walk over the CST share (design
//! part 12 ▸ Where the checks no judge owns live; question 428): the CST
//! node a Core node stands for, which those checks read as the walk did,
//! and their reporting.

use ldh_diag::Diagnostic;
use ldh_ir::ast::Origin;
use ldh_syntax::ast::Node;

use super::Elab;

/// A file's CST nodes by (start, end, kind); the outermost node wins
/// where nested ones share all three, as a descent from the root found.
pub(crate) type CstIndex<'a> = std::collections::HashMap<(usize, usize, u16), Node<'a>>;

/// `parse`'s index, in one walk of its tree. An empty node (a damaged
/// form's missing part) is left out, with what it holds, all empty too:
/// [`Node::range`] gives each (0, 0), so it would answer a lookup at 0..0
/// with a node that has no text.
fn cst_index(parse: &ldh_syntax::Parse) -> CstIndex<'_> {
    let mut index = CstIndex::new();
    let mut stack = vec![Node::new(parse.root(), parse.source())];
    while let Some(node) = stack.pop() {
        if node.node.first_token().is_none() {
            continue;
        }
        let (s, e) = node.range();
        index.entry((s, e, node.kind() as u16)).or_insert(node);
        let children: Vec<Node<'_>> = node.children().collect();
        stack.extend(children.into_iter().rev());
    }
    index
}

impl<'a> Elab<'a, '_> {
    /// The CST node `origin` links. None for a hidden node.
    pub(super) fn cst_node(&self, origin: Origin) -> Option<Node<'a>> {
        let key = origin.cst_key()?;
        self.indexed_node(key.file, key.start, key.end, key.kind.0)
    }

    /// The CST node of `kind` spanning exactly `origin`'s span, hidden or
    /// not: a hidden copy's statement (a `let … else`'s clause).
    pub(super) fn cst_node_spanning(
        &self,
        origin: Origin,
        kind: ldh_syntax::NodeKind,
    ) -> Option<Node<'a>> {
        let (start, end) = (origin.span.start as usize, origin.span.end as usize);
        self.indexed_node(origin.file.0 as usize, start, end, kind as u16)
    }

    /// The node at (start, end, kind) in `file`, through the file's index,
    /// built in one walk of its tree on the first lookup.
    fn indexed_node(&self, file: usize, start: usize, end: usize, kind: u16) -> Option<Node<'a>> {
        let parse = self.files.get(file)?;
        let mut cache = self.cst_index.borrow_mut();
        if cache.len() <= file {
            cache.resize_with(file + 1, || None);
        }
        let index = cache[file].get_or_insert_with(|| cst_index(parse));
        index.get(&(start, end, kind)).copied()
    }

    /// Reports `diags`, each naming the item, as checks the walk no longer
    /// runs: the checker keeps them whatever else it reports (owners.rs ▸
    /// merge). D-RESERVED-NAME names no item, as every other report of it
    /// (the resolver's, the declarations') does not.
    pub(super) fn report_moved(&mut self, diags: Vec<Diagnostic>) {
        if self.quiet {
            return;
        }
        for d in diags {
            let d = if self.label.is_empty() || d.code == ldh_diag::Code::ReservedName {
                d
            } else {
                d.with_item(self.label.clone())
            };
            let key = format!("{:?}", (&d.code, &d.primary, &d.message, &d.remedy));
            if self.out.seen.insert(key) {
                self.out.kept.push(d.clone());
                self.out.diags.push(d);
            }
        }
    }

    /// Reports `d` as [`Self::report_moved`] does: kept whatever else is
    /// reported.
    pub(super) fn report_kept(&mut self, d: Diagnostic) -> super::Reported {
        self.report_moved(vec![d]);
        super::Reported::issued()
    }

    /// Whether a check moved from the walk reported an error within
    /// `origin`'s span.
    pub(super) fn moved_error_within(&self, origin: Origin) -> bool {
        let Some(parse) = self.files.get(origin.file.0 as usize) else {
            return false;
        };
        let (start, end) = (origin.span.start as usize, origin.span.end as usize);
        self.out.kept.iter().any(|d| {
            d.severity == ldh_diag::Severity::Error
                && d.primary.file == parse.file_name()
                && start <= d.primary.start
                && d.primary.end <= end
        })
    }
}

#[cfg(test)]
mod tests {
    /// An empty node (a damaged trailing `let`'s pattern) has no span, and
    /// `Node::range` gives it (0, 0): it must not answer a lookup at 0..0,
    /// which a descent from the root never reached.
    #[test]
    fn an_empty_node_is_not_indexed() {
        let parse = ldh_syntax::check("t.ldh", "proc p() {\n  let");
        let index = super::cst_index(&parse);
        let empty: Vec<_> = index
            .values()
            .filter(|n| n.node.first_token().is_none())
            .map(|n| n.kind())
            .collect();
        assert!(empty.is_empty(), "{empty:?}");
        assert!(!index.is_empty());
    }
}
