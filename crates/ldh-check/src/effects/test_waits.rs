//! D-TEST-WAITS (leaf `OQYSd0`, review rv250 F2): a test's statements run
//! between ticks, outside every trail (03 Revision 1369), and only its own
//! statements let ticks pass, so a form that waits written in a test is
//! refused at the statement: a `wait` of every kind, `yield`, a `cut`, an
//! `await` that waits (of a task that waits, or of `say`, `menu`,
//! `dialog` or `fade`), and a `race` or `par` whose branches wait. One
//! whose branches never wait is accepted, as in a proc body (08 Revision
//! 1384; corrected 2026-11-22, review rv252 F2). An `await` that does not wait is another code's: on a
//! proc, a fn or a built-in D-AWAIT-NOT-TASK's, on a task that never waits
//! D-TASK-NEVER-WAITS's. `text` in a variable font is
//! D-VARIABLE-FONT-NO-WAIT's (fontwait.rs). A refused statement is not
//! walked into, so a race's branches' waits, legal once the race moves into
//! a script, are not reported again; a cut's body stays a cut body for
//! cut_waits.rs. Walked with an explicit stack, as cut_waits.rs is.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::Body;
use super::callables::{Context, head};
use super::calls::{Callee, call_waits};
use super::facts::Waits;
use super::local::Local;
use super::walk::id;

/// D-TEST-WAITS at each statement of test `body` that waits.
pub(super) fn check(ctx: &Context<'_, '_>, body: &Body<'_>, local: &Local<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let mut stack: Vec<Node<'_>> = body.stmts.iter().rev().map(|s| s.syntax()).collect();
    while let Some(n) = stack.pop() {
        let refused = match n.kind() {
            NodeKind::WaitStmt | NodeKind::YieldStmt | NodeKind::CutStmt => true,
            NodeKind::RaceStmt | NodeKind::ParStmt => {
                crate::cut_waits::holds_wait_where(n, |m| await_waits(ctx, local, m))
            }
            NodeKind::AwaitStmt | NodeKind::AwaitExpr => await_waits(ctx, local, n),
            _ => false,
        };
        match refused {
            true => out.push(diagnostic(body, n)),
            false => {
                let mut kids: Vec<Node<'_>> = n.children().collect();
                kids.reverse();
                stack.extend(kids);
            }
        }
    }
    out
}

/// Whether the await form `n` waits: an awaited call's callee waits by
/// its facts (a declared callable's, or the safe side for one whose facts
/// are unknown), an unknown callee's name being D-UNKNOWN-NAME's alone, and
/// an `await` with no recorded call is `say`, `menu`, `dialog` or `fade`,
/// which count ticks.
fn await_waits(ctx: &Context<'_, '_>, local: &Local<'_>, n: Node<'_>) -> bool {
    let mut stack = vec![n];
    while let Some(m) = stack.pop() {
        if let Some(&i) = local.awaited.get(&id(m)) {
            let c = &local.calls[i];
            if matches!(c.callee, Callee::Unknown) {
                return false;
            }
            return call_waits(c, ctx.effects_of(c).map(|e| e.waits)) != Waits::Never;
        }
        stack.extend(m.children());
    }
    true
}

/// D-TEST-WAITS at `n` in test `body`.
fn diagnostic(body: &Body<'_>, n: Node<'_>) -> Diagnostic {
    let (start, end) = n.range();
    let stmt = head(n.text());
    body.diagnostic(
        Code::TestWaits,
        start,
        end,
        &[("stmt", &stmt), ("owner", &body.label)],
    )
}
