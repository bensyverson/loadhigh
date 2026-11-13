//! Recycling pools in today's checker (04 §3 ▸ Recycling pools; rulings ▸
//! Thirty-first round 1): a spawn into a `recycle` pool cannot fail, so it
//! is the kind, not `K?` (expr.rs ▸ spawn), and an `else` on it never runs:
//! W-UNREACHABLE at the `else` block, whether it follows a spawn statement
//! (`spawn K() in p else { … }`) or a `let` of one (`let b = spawn K() in p
//! else { … }`). That a kind held in such a pool is killable for
//! D-REF-ACROSS-WAIT is effects/refwait.rs ▸ killable's.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Block, Node};

use crate::check::Checker;

/// The remedy for an `else` on a spawn that cannot fail.
const REMEDY: &str =
    "delete the else: a spawn into a recycle pool replaces its oldest member when it is full";

impl<'a> Checker<'a, '_> {
    /// W-UNREACHABLE at `otherwise`, the `else` of spawn `spawn`, when the
    /// spawn is into a declared `recycle` pool. Out of line: `stmt` is on
    /// every statement's recursion (project/gotchas.md).
    #[inline(never)]
    pub(crate) fn recycling_else(&mut self, spawn: Node<'a>, otherwise: Block<'a>) {
        let Some(pool) = self.recycling_pool(spawn) else {
            return;
        };
        let (start, block_start) = (spawn.range().0, otherwise.0.range().0);
        let (_, end) = otherwise.0.range();
        // The spawn as written, up to its own `else` when it has one.
        let text = spawn.text();
        let upto = block_start.saturating_sub(start).min(text.len());
        let written = text[..upto].trim_end();
        let written = written.strip_suffix("else").unwrap_or(written).trim_end();
        let span = self.parse.span(block_start, end);
        let message = format!(
            "the else at :{} never runs: {written} cannot fail, since {} is a recycle pool",
            span.line, pool.text
        );
        let mut d = Diagnostic::new(Code::Unreachable, span, message).with_remedy(REMEDY);
        if !self.label.is_empty() {
            d = d.with_item(self.label.clone());
        }
        self.out.diags.push(d);
    }
}
