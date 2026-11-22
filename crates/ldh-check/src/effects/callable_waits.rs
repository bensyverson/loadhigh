//! D-PROC-WAITS for a `fn` as for a `proc`: neither may wait (03 ▸
//! Callables; 08 Revision 1366). A `proc`'s wait is its own or one it
//! awaits; a `fn`'s is its own, or one it reaches through **any** call of a
//! fn or proc, since a call costs no tick and the callee's wait has nowhere
//! to suspend in the fn's frame. A `fn`'s `text` in a variable font is
//! D-VARIABLE-FONT-NO-WAIT's (fontwait.rs).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::Body;
use super::callables::{Context, head};
use super::calls::{Callee, call_waits};
use super::facts::Waits;
use super::local::Local;
use super::proc_task::{calls_that_cannot_await, proc_remedy, proc_to_task};
use crate::symbols::Def;

/// Which of D-PROC-WAITS's two kinds of callable waits, and so which of
/// 08's wordings names it.
#[derive(Clone, Copy)]
pub(super) enum Waiter {
    Fn,
    Proc,
}

pub(super) fn callable_waits(
    ctx: &Context<'_, '_>,
    body: &Body<'_>,
    local: &Local<'_>,
    kind: Waiter,
) -> Option<Diagnostic> {
    // An await is reported from its keyword.
    let from = |n: Node<'_>| {
        let (start, end) = n.range();
        let src = body.parse.source();
        let before = src[..start].trim_end();
        let start = before.strip_suffix("await").map_or(start, |b| b.len());
        (start, end)
    };
    // A wait of its own is named as written, its `await` too; a call by
    // its callee (diagnostics audit ▸ Part 1).
    let wait = local
        .waits
        .iter()
        .find(|w| w.node.kind() != NodeKind::TextStmt)
        .map(|w| {
            let (start, end) = from(w.node);
            ((start, end), head(&body.parse.source()[start..end]), false)
        });
    // A `proc` may not `await`, so an awaited call is refused twice
    // (D-AWAIT-NOT-TASK); a `fn` reaches a callee's waits through a bare
    // call too. A bare call of a `task` is D-TASK-WITHOUT-AWAIT's alone,
    // and one of a default D-FN-IMPURE's. A callee whose facts are
    // incomplete (a cycle D-RECURSION refuses, an unknown name) is not
    // judged: its `Timed` is the upper bound, not a wait this program shows
    // (facts.rs's contract).
    let awaited = local.calls.iter().find_map(|c| {
        let waits = call_waits(c, ctx.effects_of(c).map(|e| e.waits));
        let through_call = match kind {
            Waiter::Proc => c.await_kw.is_some() && waits != Waits::Never,
            Waiter::Fn => {
                let awaited_callee = c.await_kw.is_some() && waits != Waits::Never;
                // A callee whose only wait is a variable-font `text` carries
                // that fault where it stands (D-VARIABLE-FONT-NO-WAIT), so
                // it is not reported again here (review rv233 F3).
                let known_waiter = matches!(c.callee, Callee::User(Def::Fn | Def::Proc))
                    && ctx
                        .callable(c.name)
                        .is_some_and(|e| e.complete && e.waits != Waits::Never && !e.waits_by_text);
                awaited_callee || known_waiter
            }
        };
        through_call.then(|| (from(c.node), c.name.to_owned(), true))
    });
    let ((start, end), via, through_call) = [wait, awaited]
        .into_iter()
        .flatten()
        .min_by_key(|((s, _), ..)| *s)?;
    let line = body.line(start).to_string();
    let call = format!("{}({})", body.name, body.params.join(", "));
    let d = match (kind, through_call) {
        // 08's first wording: a callable's wait of its own.
        (Waiter::Proc, false) => body.diagnostic(
            Code::ProcWaits,
            start,
            end,
            &[
                ("proc", body.name),
                ("line", &line),
                ("via", &via),
                ("call", &call),
            ],
        ),
        // The `fn` wordings (08 Revision 1366).
        (Waiter::Fn, false) => Diagnostic::from_catalog_alternative(
            Code::ProcWaits,
            1,
            body.parse.span(start, end),
            &[
                ("fn_name", body.name),
                ("line", &line),
                ("via", &via),
                ("call", &call),
            ],
        )
        .expect("08's third wording for D-PROC-WAITS")
        .with_item(body.label.clone()),
        (waiter, true) => {
            let (also, name_key, name) = match waiter {
                Waiter::Proc => (0, "proc", body.name),
                Waiter::Fn => (2, "fn_name", body.name),
            };
            Diagnostic::from_catalog_alternative(
                Code::ProcWaits,
                also,
                body.parse.span(start, end),
                &[
                    (name_key, name),
                    ("line", &line),
                    ("callee", &via),
                    ("call", &call),
                ],
            )
            .expect("08's wording for D-PROC-WAITS's call")
            .with_item(body.label.clone())
        }
    };
    // A `proc` becomes a task, awaited at each call; a `fn` gets no fix,
    // since its call stands in an expression where `await` cannot
    // (proc_task.rs). Where some call cannot await, the catalogue's
    // "declare it task, and call it with await" is the edit the fix
    // withholds, so the remedy names the move each call site must make
    // instead (leaf 6oTqDy, review rv237 F2).
    match kind {
        Waiter::Proc => {
            let reasons = calls_that_cannot_await(ctx, body);
            if reasons.is_empty() {
                Some(proc_to_task(ctx, body, local, d))
            } else {
                Some(d.with_remedy(proc_remedy(body.name, &reasons, false)))
            }
        }
        Waiter::Fn => Some(proc_to_task(ctx, body, local, d)),
    }
}
