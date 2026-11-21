//! L-EVERY-AWAIT-CADENCE (08 ▸ Lint catalog; informs): `every N { await
//! t() }` fires every N ticks whatever `t` waits, so an author who wants
//! N plus `t`'s wait between the starts gets N.
//!
//! Reach: each `every N` handler of an actor or a scene whose body, at its
//! top level, waits only in one `await t()` of a task whose wait has one
//! length M, with 0 < M < N (from M = N on, the next firing comes while
//! the handler still waits and is dropped, 04 §2, so the period is not N
//! and the message would be wrong). A task's length is the sum of its
//! top-level `wait K` (K a literal or a folded constant) and the lengths
//! of the tasks it awaits there; a wait or a `return` under a branch or a
//! loop, a wait on a parameter or a condition, an `await` of anything but
//! a task, or a cycle of tasks has no one length, and is not judged.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::{CallableId, Callee, ExprKind, Stmt, StmtKind, Trigger, Wait, WaitFor};

use crate::Ctx;
use crate::owned;
use crate::walk::{self, Visit};

#[derive(Clone, Copy, PartialEq)]
enum Length {
    NotYet,
    Working,
    Unknown,
    Known(u32),
}

/// Whether a statement returns anywhere inside it.
#[derive(Default)]
struct Returns(bool);

impl<'a> Visit<'a> for Returns {
    fn enter(&mut self, s: &'a Stmt) {
        self.0 |= matches!(s.kind, StmtKind::Return(_));
    }
}

/// The task an `await` statement awaits.
fn awaited_task(s: &Stmt) -> Option<CallableId> {
    match &s.kind {
        StmtKind::Await(Wait::Task(c)) => match c.callee {
            Callee::Task(t) => Some(t),
            _ => None,
        },
        _ => None,
    }
}

/// Each task's one wait length, memoized, so each body is read once.
struct Lengths<'a, 'c> {
    cx: &'c Ctx<'a>,
    memo: Vec<Length>,
}

impl Lengths<'_, '_> {
    fn of(&mut self, t: CallableId) -> Option<u32> {
        let i = t.0 as usize;
        match self.memo.get(i).copied()? {
            Length::Known(m) => return Some(m),
            Length::Working | Length::Unknown => return None,
            Length::NotYet => {}
        }
        self.memo[i] = Length::Working;
        let body = &self.cx.typed.callables[i].body.block;
        let mut total: Option<u32> = Some(0);
        for s in body {
            let Some(sum) = total else { break };
            total = self.step(s).and_then(|m| sum.checked_add(m));
        }
        self.memo[i] = total.map_or(Length::Unknown, Length::Known);
        total
    }

    /// What one top-level statement of a task waits, if it has one length.
    fn step(&mut self, s: &Stmt) -> Option<u32> {
        if let StmtKind::Wait(WaitFor::Frames(e)) = &s.kind {
            return match &owned::bare(e).kind {
                ExprKind::Const(v) => u32::try_from(v.raw()).ok(),
                _ => None,
            };
        }
        if let Some(t) = awaited_task(s) {
            return self.of(t);
        }
        let mut r = Returns::default();
        walk::stmt(s, &mut r);
        (owned::first_wait_in(s).is_none() && !r.0).then_some(0)
    }
}

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut lengths = Lengths {
        cx,
        memo: vec![Length::NotYet; cx.typed.callables.len()],
    };
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let Some(h) = u.handler else { continue };
        let Trigger::Every(n) = h.trigger else {
            continue;
        };
        let mut waits = u
            .body
            .block
            .iter()
            .filter(|s| owned::first_wait_in(s).is_some());
        let (Some(s), None) = (waits.next(), waits.next()) else {
            continue;
        };
        let Some(t) = awaited_task(s) else { continue };
        let Some(m) = lengths.of(t) else { continue };
        if m == 0 || m >= n || !cx.own(s.origin) || !cx.own(h.origin) {
            continue;
        }
        let call = cx.text(s.origin).trim().trim_start_matches("await").trim();
        let task = &cx.typed.callables[t.0 as usize].name;
        let (n, m, sum) = (n.to_string(), m.to_string(), (n + m).to_string());
        let line = cx.line(h.origin).to_string();
        out.push(
            cx.diag(
                Code::EveryAwaitCadence,
                s.origin,
                &[
                    ("n", &n),
                    ("call", call),
                    ("line", &line),
                    ("task", task),
                    ("m", &m),
                    ("sum", &sum),
                ],
            )
            .with_item(u.label.clone()),
        );
    }
    out
}
