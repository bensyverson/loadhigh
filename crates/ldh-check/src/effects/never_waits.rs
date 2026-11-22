//! D-TASK-NEVER-WAITS (03 ▸ Callables): a task whose facts say it never
//! waits, with its fix, `task` → `proc` and every `await` of it dropped.
//! The fix is withheld, and the remedy names the move that makes it
//! followable, wherever one of the task's calls stands where a proc cannot:
//! in no body at all (strays.rs; 08 Revision 1381), or in a body inside an
//! expression or in a default but as a field's whole value (08 Revision
//! 1440), or as a record's or payload's whole default that a start outside
//! every trail reaches (decl_calls/start_tasks.rs; 08 Revision
//! 1462). D-FN-IMPURE's `fn` → `proc` fix reads the same places
//! (callables.rs ▸ fn_impure).

use ldh_diag::{Code, Diagnostic};

use super::body::{Body, BodyKind};
use super::callables::{Context, callee_start};
use super::calls::Call;

pub(super) fn task_never_waits(ctx: &Context<'_, '_>, body: &Body<'_>) -> Diagnostic {
    let (start, end) = body.head;
    let name = body.name;
    let mut d = body.diagnostic(Code::TaskNeverWaits, start, end, &[("task", name)]);
    if let Some(stray) = ctx.strays_of(name).find(|s| !s.proc_may_stand()) {
        // A call no body holds where a proc cannot stand (strays.rs) makes
        // the conversion introduce D-PROC-IN-EXPRESSION there (leaf
        // `yBwCvW`), so the remedy asks for the move instead and no fix is
        // offered. A test's statement or a scene's field default's whole
        // value may hold a proc, so it withholds nothing (review rv240).
        d.message.push_str(&format!(
            "; not fixable: {name}() is called in {}",
            stray.place()
        ));
        return d.with_remedy(format!(
            "move the call {}, then declare it proc and call it without await",
            stray.out_of()
        ));
    }
    // So does a call a body holds where a proc cannot stand (08 Revision
    // 1440); D-FN-IMPURE withholds its own conversion there too.
    if let Some((b, c)) = ctx
        .calls_of(name)
        .find(|(b, c)| !proc_may_stand_at(ctx, b, c))
    {
        let (place, remedy) = if b.kind == BodyKind::Default {
            let start = ctx.start_calls.get(&(b.file, c.node.range()));
            (
                match start {
                    Some(start) => format!("in {}, which {start} runs", b.label),
                    None => format!("in {}", b.label),
                },
                "move the call out of the default, then declare it proc and call it without await"
                    .to_owned(),
            )
        } else {
            (
                format!("inside an expression at :{}", b.line(c.node.range().0)),
                format!(
                    "move the call to a statement of its own, then declare it proc and call it without await: let v = {name}()"
                ),
            )
        };
        d.message
            .push_str(&format!("; not fixable: {name}() is called {place}"));
        return d.with_remedy(remedy);
    }
    d = d
        .with_fix(body.parse.span(start, end), "task", "proc")
        .expect("a task keyword");
    // A test's `await` goes with the body's: on the proc it would be
    // D-AWAIT-NOT-TASK (review rv242 F1).
    for (b, call) in ctx.calls_of(name).chain(ctx.test_calls_of(name)) {
        if let Some((kw, _)) = call.await_kw {
            let to = callee_start(call.node);
            let old = &b.parse.source()[kw..to];
            d = d
                .with_fix(b.parse.span(kw, to), old, "")
                .expect("an await before its callee");
        }
    }
    d
}

/// Whether a proc may be called where call `c` of body `b` stands (03 ▸
/// Where a proc may be called): in a body, a statement, a whole right-hand
/// side or a match arm's expression; in a default, its whole value, as a
/// field's (question 413; decl_calls.rs), never a parameter's, which is an
/// argument of every call that leaves it out, nor a record's or payload's
/// that a start outside every trail reaches (a `var`'s, a map index, a
/// legend argument, a band; question 558 (b), leaf `6na0mV`). A default is
/// walked as a condition (starts.rs ▸ body), so its calls' own positions
/// say nothing.
fn proc_may_stand_at(ctx: &Context<'_, '_>, b: &Body<'_>, c: &Call<'_>) -> bool {
    if b.kind != BodyKind::Default {
        return c.pos.proc_may_stand();
    }
    !ctx.param_defaults.contains(&b.key)
        && b.conds.first().is_some_and(|e| e.range() == c.node.range())
        && !ctx.start_calls.contains_key(&(b.file, c.node.range()))
}
