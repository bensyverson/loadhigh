//! L-HANDLER-WAITS (08 ▸ Lint catalog; 04 §2 ▸ Handlers can wait): while
//! a handler waits its trigger is ignored, so an `on hit` or `on press`
//! handler that waits drops the hits or presses that come meanwhile.
//!
//! Reach: each `on hit` and `on press` handler of an actor or a scene
//! whose body holds a `wait` or an `await` (a statement, or an `await`
//! inside one) at any depth, at its first wait in source order. A called
//! proc cannot wait (D-PROC-WAITS) and a task is only ever awaited, so the
//! body's own waits are all of them. `on release`, `every`, `when` and an
//! event's handler are not 08's row; a `race` or `par` waits through the
//! waits in its branches, which the walk finds.

use ldh_diag::{Code, Diagnostic};
use ldh_ir::ast::Trigger;

use crate::Ctx;
use crate::owned;
use crate::walk;

pub(crate) fn check(cx: &Ctx<'_>) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for u in walk::units(cx) {
        let Some(h) = u.handler else { continue };
        let what = match h.trigger {
            Trigger::Hit { .. } => "hits",
            Trigger::Press(_) => "presses",
            _ => continue,
        };
        let Some(w) = owned::first_wait(&u.body.block) else {
            continue;
        };
        if !cx.own(w.origin) {
            continue;
        }
        let line = cx.line(w.origin).to_string();
        out.push(
            cx.diag(
                Code::HandlerWaits,
                w.origin,
                &[
                    ("handler", &walk::handler_name(cx, h)),
                    ("wait", w.text(cx)),
                    ("line", &line),
                    ("what", what),
                ],
            )
            .with_item(u.label.clone()),
        );
    }
    out
}
