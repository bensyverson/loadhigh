//! The fix D-PROC-WAITS and D-VARIABLE-FONT-NO-WAIT share (rulings ▸
//! Hundred-twenty-first round 8; 08 Revisions 1281 and 1282): a proc that
//! waits becomes a task, awaited at each call.

use ldh_diag::Diagnostic;

use super::body::Body;
use super::callables::Context;
use super::site::CallPos;

/// `d`, which says proc `body` waits, with the fix that makes it a task
/// and awaits each call (rulings ▸ Hundred-twenty-first round 8): the
/// mirror of D-TASK-NEVER-WAITS's, safe since the program did not compile
/// before. Only where every call is a statement or a whole right-hand side
/// in a body that may wait (a task, a script, a handler), where `await`
/// can stand; `d` unchanged otherwise.
pub(crate) fn proc_to_task(ctx: &Context<'_, '_>, body: &Body<'_>, d: Diagnostic) -> Diagnostic {
    let (start, end) = body.head;
    let src = body.parse.source();
    if src.get(start..end) != Some("proc") {
        return d;
    }
    let calls: Vec<_> = ctx.calls_of(body.name).collect();
    if !calls
        .iter()
        .all(|(b, c)| c.pos == CallPos::Whole && b.kind.may_wait())
    {
        return d;
    }
    let Ok(mut out) = d
        .clone()
        .with_fix(body.parse.span(start, end), "proc", "task")
    else {
        return d;
    };
    for (b, call) in calls.iter().filter(|(_, c)| c.await_kw.is_none()) {
        let at = call.node.range().0;
        match out.with_fix(b.parse.span(at, at), "", "await ") {
            Ok(with) => out = with,
            Err(_) => return d,
        }
    }
    out
}
