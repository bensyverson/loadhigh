//! L-WAIT-UNTIL-SPIN (08 ▸ Lint catalog, Revision 1881; paint DX): a
//! `loop` whose only wait is a `wait until` on buttons alone. A button
//! reads the same for the whole tick and no statement of the body writes
//! one, so once the condition holds, the next round's `wait until` holds
//! at once, in the same tick, and the loop never leaves it: the tick runs
//! until the interpreter's step budget stops it or, on the ROM, forever.
//!
//! Reach: each `loop` (a `while` of constant true, no `max`) in any body of
//! the program's own files whose body has, directly among its statements,
//! a `wait until` of a condition read only from `held`, `pressed` and
//! `released` buttons joined by `&&`, `||` and `!`, and holds no other
//! wait of any kind (`wait n`, `wait press`, `yield`, `await`, `cut`,
//! `race`, `par`) and no `break`, `return` or `goto` anywhere in it. A
//! condition that reads a field, a `var` or a call is not judged: the
//! body may change it.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{BinaryOp, Expr, ExprKind, KillTarget, Stmt, StmtKind, UnaryOp, WaitFor};

use crate::Ctx;
use crate::walk::{self, Visit};

/// A condition made of buttons alone.
fn buttons_only(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Button { .. } => true,
        ExprKind::Unary {
            op: UnaryOp::Not,
            operand,
        } => buttons_only(operand),
        ExprKind::Binary {
            op: BinaryOp::And | BinaryOp::Or,
            lhs,
            rhs,
            ..
        } => buttons_only(lhs) && buttons_only(rhs),
        _ => false,
    }
}

/// What a loop's body holds that could leave the tick or the loop.
#[derive(Default)]
struct Body {
    waits: u32,
    exits: bool,
}

impl<'a> Visit<'a> for Body {
    fn enter(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Wait(_)
            | StmtKind::Await(_)
            | StmtKind::Cut { .. }
            | StmtKind::Race { .. }
            | StmtKind::Par { .. } => self.waits += 1,
            StmtKind::Break
            | StmtKind::Return(_)
            | StmtKind::Goto { .. }
            | StmtKind::Kill(KillTarget::SelfActor) => self.exits = true,
            _ => {}
        }
    }

    fn expr(&mut self, e: &'a Expr) {
        if matches!(e.kind, ExprKind::Await(_)) {
            self.waits += 1;
        }
    }
}

struct Spins<'a> {
    found: Vec<(&'a Stmt, &'a Expr)>,
}

impl<'a> Visit<'a> for Spins<'a> {
    fn enter(&mut self, s: &'a Stmt) {
        let StmtKind::While {
            cond,
            max: None,
            body,
        } = &s.kind
        else {
            return;
        };
        if !matches!(&cond.kind, ExprKind::Const(v) if v.raw() != 0) {
            return;
        }
        let Some((wait, until)) = body.iter().find_map(|b| match &b.kind {
            StmtKind::Wait(WaitFor::Until(c)) if buttons_only(c) => Some((b, c)),
            _ => None,
        }) else {
            return;
        };
        let mut all = Body::default();
        walk::block(body, &mut all);
        if all.waits == 1 && !all.exits {
            self.found.push((wait, until));
        }
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let mut spins = Spins { found: Vec::new() };
        walk::unit(&u, &mut spins);
        for (wait, until) in spins.found {
            if !cx.own(wait.origin) {
                continue;
            }
            let line = cx.line(wait.origin).to_string();
            out.push(
                cx.diag(
                    Code::WaitUntilSpin,
                    wait.origin,
                    &[("cond", cx.text(until.origin).trim()), ("line", &line)],
                )
                .with_item(u.label.clone()),
            );
        }
    }
    out
}
