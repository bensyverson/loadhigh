//! The fix D-PROC-WAITS and D-VARIABLE-FONT-NO-WAIT share (rulings ▸
//! Hundred-twenty-first round 8; 08 Revisions 1281 and 1282): a proc that
//! waits becomes a task, awaited at each call.

use ldh_diag::Diagnostic;
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::Body;
use super::callables::Context;
use super::local::Local;
use super::site::CallPos;
use super::strays;

/// Why `await` cannot stand at one of a callable's calls, so making the
/// callable a task would move the refusal rather than clear it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoAwait {
    /// The call is inside an expression, or a match arm's expression.
    Expression,
    /// The call stands in a `proc`'s, a `fn`'s or a default's body.
    CannotWait,
    /// The call stands in a `finally`.
    Finally,
    /// The call stands in a cut body.
    CutBody,
    /// The call stands in no body at all (strays.rs): a raster band, a
    /// top-level `var`'s or `let`'s start, a test, a scene's map index, a
    /// legend spawn's argument or a scene's field default. None may await.
    Outside(strays::Stray),
}

/// Why `await` cannot stand at each call of `body`'s callable, in call
/// order, deduplicated; empty when every call may await.
pub(crate) fn calls_that_cannot_await(ctx: &Context<'_, '_>, body: &Body<'_>) -> Vec<NoAwait> {
    let mut out = Vec::new();
    for (b, c) in ctx.calls_of(body.name) {
        let why = if c.pos != CallPos::Whole {
            Some(NoAwait::Expression)
        } else if !b.kind.may_wait() {
            Some(NoAwait::CannotWait)
        } else {
            no_await_block(b, c.node)
        };
        if let Some(why) = why
            && !out.contains(&why)
        {
            out.push(why);
        }
    }
    // Calls the pass holds no body for are in no list above, and none of
    // their places may await either (review rv237 F1): a test cannot await,
    // and neither can a scene's field default, whatever the call's position
    // there (review rv240 F1 and F3).
    for stray in ctx.strays_of(body.name) {
        let why = NoAwait::Outside(stray);
        if !out.contains(&why) {
            out.push(why);
        }
    }
    out
}

/// A `proc`'s remedy where some call cannot await: the move that makes the
/// task fix followable, one every call site can make. `font` adds
/// D-VARIABLE-FONT-NO-WAIT's fixed-font half, which a proc that only waits
/// does not have. A call in no body (strays.rs) leaves only the move: the
/// conversion cannot be awaited there even after the proc becomes a task,
/// and `ldh fix` withholds it.
pub(crate) fn proc_remedy(name: &str, reasons: &[NoAwait], font: bool) -> String {
    let mut moves: Vec<&str> = Vec::new();
    for reason in reasons {
        let why = match reason {
            NoAwait::Finally => "out of the finally",
            NoAwait::CutBody => "out of the cut body",
            NoAwait::Expression => "to a statement of its own",
            NoAwait::CannotWait => "to a task, a script or a handler",
            NoAwait::Outside(stray) => stray.out_of(),
        };
        if !moves.contains(&why) {
            moves.push(why);
        }
    }
    let moves = moves.join(" and ");
    let first = if font {
        "draw the text in a fixed font, or move the call "
    } else {
        "move the call "
    };
    if reasons.iter().any(|r| matches!(r, NoAwait::Outside(_))) {
        format!("{first}{moves}")
    } else {
        format!("{first}{moves}, then make {name} a task and await it")
    }
}

/// The innermost block in `call`'s body that refuses an `await`, when
/// `call` stands in one: a cut body, or a race's or par's `finally`. The
/// font remedy asks it too: neither place can draw.
pub(crate) fn no_await_block(body: &Body<'_>, call: Node<'_>) -> Option<NoAwait> {
    let (start, _) = call.range();
    no_await_blocks(body)
        .into_iter()
        .filter(|(range, _)| range.0 <= start && start < range.1)
        // The innermost: the last to start.
        .max_by_key(|(range, _)| range.0)
        .map(|(_, why)| why)
}

/// Every cut body and every `finally` in `body`, with its byte range.
fn no_await_blocks(body: &Body<'_>) -> Vec<((usize, usize), NoAwait)> {
    let mut out = Vec::new();
    let mut stack: Vec<Node<'_>> = body.stmts.iter().rev().map(|s| s.syntax()).collect();
    while let Some(n) = stack.pop() {
        let blocks: Vec<Node<'_>> = n
            .children()
            .filter(|c| c.kind() == NodeKind::Block)
            .collect();
        match n.kind() {
            NodeKind::CutStmt => {
                if let Some(b) = blocks.first() {
                    out.push((b.range(), NoAwait::CutBody));
                }
            }
            NodeKind::RaceStmt | NodeKind::ParStmt
                if n.tokens().any(|t| t.text(n.source) == "finally") =>
            {
                if let Some(b) = blocks.last() {
                    out.push((b.range(), NoAwait::Finally));
                }
            }
            _ => {}
        }
        stack.extend(n.children());
    }
    out
}

/// Whether `body` holds a variable-font `text` in a cut body or a
/// `finally`, which making the body a task cannot make legal: D-VARIABLE-
/// FONT-NO-WAIT would remain after the fix.
fn nested_text_remains(body: &Body<'_>, local: &Local<'_>) -> bool {
    let blocks = no_await_blocks(body);
    local.waits.iter().any(|w| {
        w.node.kind() == NodeKind::TextStmt
            && blocks.iter().any(|(range, _)| {
                let (start, _) = w.node.range();
                range.0 <= start && start < range.1
            })
    })
}

/// `d`, which says proc `body` waits, with the fix that makes it a task
/// and awaits each call (rulings ▸ Hundred-twenty-first round 8): the
/// mirror of D-TASK-NEVER-WAITS's, safe since the program did not compile
/// before. Only where every call is a statement or a whole right-hand side
/// in a body that may wait (a task, a script, a handler), outside any cut
/// body or finally and in a body at all (strays.rs), where `await` can
/// stand, and where the body holds no text in one that the conversion
/// would leave refused; `d` unchanged otherwise.
pub(crate) fn proc_to_task(
    ctx: &Context<'_, '_>,
    body: &Body<'_>,
    local: &Local<'_>,
    d: Diagnostic,
) -> Diagnostic {
    let (start, end) = body.head;
    let src = body.parse.source();
    if src.get(start..end) != Some("proc") {
        return d;
    }
    if !calls_that_cannot_await(ctx, body).is_empty() || nested_text_remains(body, local) {
        return d;
    }
    let calls: Vec<_> = ctx.calls_of(body.name).collect();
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
