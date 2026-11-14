//! What the checks moved here from the walk over the CST share (design
//! part 12 ▸ Where the checks no judge owns live; question 428): the CST
//! node a Core node stands for, which those checks read as the walk did,
//! and their reporting.

use ldh_diag::Diagnostic;
use ldh_ir::ast::Origin;
use ldh_syntax::ast::Node;

use super::Elab;

impl<'a> Elab<'a, '_> {
    /// The CST node `origin` links: found by descending from its file's
    /// root through the nodes whose range holds it, so the cost is the
    /// node's depth times its ancestors' widths. None for a hidden node.
    pub(super) fn cst_node(&self, origin: Origin) -> Option<Node<'a>> {
        let key = origin.cst_key()?;
        let parse = self.files.get(key.file)?;
        let mut node = Node::new(parse.root(), parse.source());
        loop {
            let (start, end) = node.range();
            if (start, end) == (key.start, key.end) && node.kind() as u16 == key.kind.0 {
                return Some(node);
            }
            node = node.children().find(|c| {
                let (s, e) = c.range();
                s <= key.start && key.end <= e
            })?;
        }
    }

    /// The CST node of `kind` spanning exactly `origin`'s span, hidden or
    /// not: a hidden copy's statement (a `let … else`'s clause).
    pub(super) fn cst_node_spanning(
        &self,
        origin: Origin,
        kind: ldh_syntax::NodeKind,
    ) -> Option<Node<'a>> {
        let parse = self.files.get(origin.file.0 as usize)?;
        let (start, end) = (origin.span.start as usize, origin.span.end as usize);
        let mut node = Node::new(parse.root(), parse.source());
        loop {
            if node.range() == (start, end) && node.kind() == kind {
                return Some(node);
            }
            node = node.children().find(|c| {
                let (s, e) = c.range();
                s <= start && end <= e
            })?;
        }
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
