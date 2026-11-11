//! D-ELSE-MUST-LEAVE (rulings ▸ Forty-seventh round 9; 03 ▸ Optional
//! references): the `else` block of a `guard` or of a `let … else` runs
//! where its clauses failed, so the code after it may read their bindings
//! and narrowings only if no path through the `else` reaches its end.
//!
//! What leaves is what the flow walk (optional_flow.rs) counts: `return`,
//! `break`, `continue` and `goto` end a path; an `if` completes when one of
//! its blocks does or it has no `else`; a `match` when one of its arms
//! does; a `loop` only by a `break` of its own; a `race` when one of its
//! branches does and a `par` when every branch does (`finally` decides
//! neither); every other statement completes.

use ldh_diag::Code;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Block, Node, Stmt, StmtKind};

use crate::check::Checker;

/// Whether some path through `b` reaches its end.
pub(crate) fn completes(b: Block<'_>) -> bool {
    b.stmts().all(stmt_completes)
}

fn opt_completes(b: Option<Block<'_>>) -> bool {
    b.is_none_or(completes)
}

fn stmt_completes(s: Stmt<'_>) -> bool {
    match s {
        Stmt::If(i) => {
            let branches = i.if_branches();
            let has_else = branches.last().is_some_and(|b| b.clauses.is_empty());
            !has_else || branches.into_iter().any(|b| completes(b.block))
        }
        Stmt::IfLet(i) => {
            i.else_block().is_none()
                || completes_some(i.then_block())
                || opt_completes(i.else_block())
        }
        Stmt::Match(m) => {
            let mut arms = m.arms().peekable();
            arms.peek().is_none() || arms.any(|a| opt_completes(a.block()))
        }
        _ => match s.kind() {
            StmtKind::Return | StmtKind::Break | StmtKind::Continue | StmtKind::Goto => false,
            StmtKind::Loop => s.blocks().next().is_none_or(|b| breaks_out(b.0)),
            StmtKind::Race | StmtKind::Par => {
                let n = s.syntax();
                let mut blocks: Vec<Block<'_>> = s.blocks().collect();
                if n.tokens().any(|t| t.text(n.source) == "finally") {
                    blocks.pop();
                }
                if s.kind() == StmtKind::Race {
                    blocks.into_iter().any(completes)
                } else {
                    blocks.into_iter().all(completes)
                }
            }
            _ => true,
        },
    }
}

fn completes_some(b: Option<Block<'_>>) -> bool {
    b.is_some_and(completes)
}

/// Whether a `break` of the loop whose body is `body` stands in it, not
/// inside a loop nested in it.
fn breaks_out(body: Node<'_>) -> bool {
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        for c in n.children() {
            match c.kind() {
                NodeKind::BreakStmt => return true,
                NodeKind::WhileStmt
                | NodeKind::LoopStmt
                | NodeKind::RepeatStmt
                | NodeKind::ForStmt
                | NodeKind::Handler => {}
                _ => stack.push(c),
            }
        }
    }
    false
}

impl<'a> Checker<'a, '_> {
    /// Checks the `else` block `b` of statement `s` (a `guard`, or a `let
    /// … else`), then D-ELSE-MUST-LEAVE where a path reaches its end.
    #[inline(never)]
    pub(crate) fn else_block(&mut self, s: Node<'a>, b: Block<'a>) {
        self.block(b);
        if !completes(b) {
            return;
        }
        let head = &s.text()[..b.0.range().0.saturating_sub(s.range().0)];
        let form = head.trim_end().strip_suffix("else").unwrap_or(head).trim();
        self.report_at(Code::ElseMustLeave, b.0, &[("form", form)]);
    }
}
