//! D-VARIABLE-FONT-NO-WAIT (04 §7 ▸ Fonts in text): `text` in a variable
//! font is a primitive wait, so it is refused where waiting is: in a `fn`,
//! a `proc`, a `finally` and a `cut` body. 04 §7 also names a raster band,
//! but a band holds only an expression (02 ▸ raster), where no `text`
//! statement can stand.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::{Node, StmtKind};

use super::body::{Body, BodyKind};
use super::callables::Context;
use super::calls::Call;
use super::local::Local;
use super::proc_task::{
    NoAwait, calls_that_cannot_await, no_await_block, proc_remedy, proc_to_task,
};
use super::site::CallPos;

/// The font a `text` statement names, the word after `font`; None for the
/// game font, which is fixed.
pub(crate) fn text_font<'a>(n: Node<'a>) -> Option<&'a str> {
    let mut words = n.words().skip_while(|w| w.text != "font");
    words.next()?;
    words.next().map(|w| w.text)
}

/// Where waiting is refused, and how the diagnostic names it. The
/// innermost enclosing construct wins: a text in a cut body inside a proc
/// is the cut body's, with the cut body's remedy.
#[derive(Clone, Copy)]
enum NoWait {
    /// A `fn`'s whole body: a fn cannot wait, and it cannot draw at all
    /// (D-FN-IMPURE), so neither half of 08's first remedy is legal in one.
    Fn,
    /// A `proc`'s whole body: a proc cannot wait, and it may draw.
    Proc,
    Finally,
    CutBody,
}

pub(crate) fn check(body: &Body<'_>, local: &Local<'_>, cx: &Context<'_, '_>) -> Vec<Diagnostic> {
    let top = match body.kind {
        BodyKind::Fn => Some(NoWait::Fn),
        BodyKind::Proc => Some(NoWait::Proc),
        _ => None,
    };
    let mut out = Vec::new();
    let mut stack: Vec<(Node<'_>, Option<NoWait>)> =
        body.stmts.iter().rev().map(|s| (s.syntax(), top)).collect();
    while let Some((n, ctx)) = stack.pop() {
        if n.kind() == NodeKind::TextStmt
            && local.primitive_wait(n)
            && let Some(ctx) = ctx
        {
            out.push(report(body, local, cx, n, ctx));
        }
        let blocks = n.children().filter(|c| c.kind() == NodeKind::Block).count();
        let finally = matches!(n.kind(), NodeKind::RaceStmt | NodeKind::ParStmt)
            && n.tokens().any(|t| t.text(n.source) == "finally");
        let at = stack.len();
        let mut block = 0;
        for c in n.children() {
            let inner = if c.kind() != NodeKind::Block {
                ctx
            } else {
                block += 1;
                match n.kind() {
                    // A cut body and a finally each refuse a wait in turn,
                    // whatever encloses them: the innermost construct the
                    // text stands in is the one that names it. A `fn` is
                    // the exception: a fn cannot draw at all, so the two
                    // blocks' remedies are no use in one, and it keeps its
                    // own wording and remedy (Revision 1373 scopes these
                    // wordings to a proc; review rv237 F3).
                    NodeKind::CutStmt => match ctx {
                        Some(NoWait::Fn) => ctx,
                        _ => Some(NoWait::CutBody),
                    },
                    _ if finally && block == blocks => match ctx {
                        Some(NoWait::Fn) => ctx,
                        _ => Some(NoWait::Finally),
                    },
                    _ => ctx,
                }
            };
            stack.push((c, inner));
        }
        stack[at..].reverse();
    }
    out
}

/// 08's remedy for a context that cannot become a task. Its first half,
/// "make {name} a task and await it", is a dead end in a `finally` or a
/// cut body: the `await` there is D-FINALLY-EFFECT or D-CUT-BODY-WAITS,
/// so 08 gives each a remedy it can follow. In a `fn` the first half is a
/// dead end too (a fn cannot await, and making it a task changes every
/// caller), and so is the second as written: a fn may not draw at all, a
/// draw writing the background (D-FN-IMPURE), so the fixed font is legal
/// only once the drawing is a proc's.
const FN_REMEDY: &str = "return the text to the caller, which draws it where waiting is allowed, or make it a proc and draw the text in a fixed font";
/// A `fn` whose calls cannot all stand as a proc's: a call in an expression
/// is D-PROC-IN-EXPRESSION, and one in a `fn` or a default would be
/// D-FN-IMPURE for a drawing proc. This is the return half where every
/// call's caller can draw the returned text where the call stands or on
/// the next statement: a `text`'s argument, a statement, a whole
/// right-hand side.
const FN_RETURN_REMEDY: &str =
    "return the text to the caller, which draws it where waiting is allowed";
const FINALLY_REMEDY: &str =
    "draw the text in a fixed font, or move the text out of the finally block";
const CUT_BODY_REMEDY: &str = "draw the text in a fixed font, or move it out of the cut body: write it after the cut, where its trail resumes";

/// Whether a `fn`'s every call can stand as a proc's: a statement or a
/// whole right-hand side, outside a `fn` or a default, which a drawing
/// proc would make impure (D-FN-IMPURE), and in a body at all — a call the
/// pass holds no body for (strays.rs) can stand as a proc's only where its
/// place allows one (a test's statement or whole right-hand side, a scene's
/// field default's whole value), and a band, a top-level start, a map index
/// or a legend argument refuses one (reviews rv237 F1, rv240 F1 and F3).
fn can_be_a_proc(cx: &Context<'_, '_>, body: &Body<'_>) -> bool {
    cx.strays_of(body.name).all(|s| s.proc_may_stand())
        && cx.calls_of(body.name).all(|(b, c)| {
            c.pos.proc_may_stand() && !matches!(b.kind, BodyKind::Fn | BodyKind::Default)
        })
}

/// The return half where a call stands somewhere its caller cannot draw:
/// the text still comes back, but the remedy names the caller's own shape,
/// so its author knows what to restructure (review rv233 F3). One phrase
/// per shape, in call order.
fn return_remedy(cx: &Context<'_, '_>, body: &Body<'_>) -> String {
    let mut shapes: Vec<String> = Vec::new();
    for (caller, call) in cx.calls_of(body.name) {
        if let Some(shape) = cannot_draw(caller, call)
            && !shapes.contains(&shape)
        {
            shapes.push(shape);
        }
    }
    // A call in no body cannot draw where it stands, unless its place takes
    // a whole statement or right-hand side (a test's or a field default's),
    // which the proc half covers (review rv237 F1, rv240 F3).
    for stray in cx.strays_of(body.name) {
        if stray.proc_may_stand() {
            continue;
        }
        let shape = stray.place().to_owned();
        if !shapes.contains(&shape) {
            shapes.push(shape);
        }
    }
    if shapes.is_empty() {
        return FN_RETURN_REMEDY.to_owned();
    }
    let subject = if shapes.len() == 1 {
        format!("the call stands in {}", shapes[0])
    } else {
        format!("its calls stand in {}", join_and(&shapes))
    };
    format!(
        "return the text to the caller, and draw it where waiting is allowed: {subject}, which cannot draw"
    )
}

/// Where `call` stands, when its caller cannot draw its result there: the
/// construct to name in the remedy. None where the caller draws it where
/// it stands (a `text`'s argument, a template hole) or on the next
/// statement (a statement, a whole right-hand side).
fn cannot_draw(caller: &Body<'_>, call: &Call<'_>) -> Option<String> {
    if caller.kind == BodyKind::Fn {
        return Some(format!("fn {}", caller.name));
    }
    if caller.kind == BodyKind::Default {
        return Some("a default".to_owned());
    }
    // Neither a cut body nor a finally may draw, whatever the call's
    // position in it.
    match no_await_block(caller, call.node) {
        Some(NoAwait::CutBody) => return Some("a cut body".to_owned()),
        Some(NoAwait::Finally) => return Some("a finally".to_owned()),
        _ => {}
    }
    match call.pos {
        CallPos::Whole => None,
        CallPos::Arm => Some("a match arm".to_owned()),
        CallPos::Inner => {
            if call.site.hole.is_some() {
                return None;
            }
            if caller.conds.iter().any(|c| contains(*c, call.node)) {
                return Some("a `when` condition".to_owned());
            }
            match innermost_statement(caller, call.node).map(|s| s.kind()) {
                Some(NodeKind::TextStmt) => None,
                Some(NodeKind::WaitStmt) => Some("a `wait until` condition".to_owned()),
                Some(NodeKind::IfStmt) => Some("an `if` condition".to_owned()),
                Some(NodeKind::WhileStmt) => Some("a `while` condition".to_owned()),
                Some(NodeKind::MatchStmt) => Some("a match arm".to_owned()),
                _ => Some("an expression".to_owned()),
            }
        }
    }
}

/// Whether `n`'s byte range holds `inner`'s start.
fn contains(n: Node<'_>, inner: Node<'_>) -> bool {
    let (start, _) = inner.range();
    let (a, b) = n.range();
    a <= start && start < b
}

/// The innermost statement of `body` holding `n`, conditions excepted.
fn innermost_statement<'a>(body: &Body<'a>, n: Node<'a>) -> Option<Node<'a>> {
    let (at, _) = n.range();
    let mut best: Option<Node<'a>> = None;
    let mut stack: Vec<Node<'a>> = body.stmts.iter().map(|s| s.syntax()).collect();
    while let Some(s) = stack.pop() {
        let (a, b) = s.range();
        if !(a <= at && at < b) {
            continue;
        }
        if StmtKind::of(s.kind()).is_some() && best.is_none_or(|b| a > b.range().0) {
            best = Some(s);
        }
        stack.extend(s.children());
    }
    best
}

fn join_and(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

fn report(
    body: &Body<'_>,
    local: &Local<'_>,
    cx: &Context<'_, '_>,
    n: Node<'_>,
    ctx: NoWait,
) -> Diagnostic {
    let stmt = n
        .children()
        .next()
        .map_or("text".to_owned(), |s| format!("text {}", s.text()));
    let font = text_font(n).unwrap_or("");
    let (owner, kind, name) = match ctx {
        NoWait::Fn => (body.label.clone(), "fn", body.name),
        NoWait::Proc => (body.label.clone(), "proc", body.name),
        // 08's remedy names a callable to make a task; a `finally` or a cut
        // body is none, so it names the drawing to move into one.
        NoWait::Finally => (
            format!("the finally block of {}", body.label),
            "finally",
            "the drawing",
        ),
        NoWait::CutBody => (
            format!("the cut body in {}", body.label),
            "cut body",
            "the drawing",
        ),
    };
    let args: [(&str, &str); 5] = [
        ("stmt", &stmt),
        ("owner", &owner),
        ("font", font),
        ("kind", kind),
        ("name", name),
    ];
    match ctx {
        // A `fn`'s text keeps 08's first wording; the proc half stands only
        // where every call can be a proc's, and otherwise the return half
        // names the caller's shape wherever the caller cannot draw.
        NoWait::Fn => {
            let remedy = if can_be_a_proc(cx, body) {
                FN_REMEDY.to_owned()
            } else {
                return_remedy(cx, body)
            };
            body.at(Code::VariableFontNoWait, n, &args)
                .with_remedy(remedy)
        }
        // A proc becomes a task where every call can await; else only the
        // remedy, which names where the call must move.
        NoWait::Proc => {
            let d = body.at(Code::VariableFontNoWait, n, &args);
            let reasons = calls_that_cannot_await(cx, body);
            if reasons.is_empty() {
                proc_to_task(cx, body, local, d)
            } else {
                d.with_remedy(proc_remedy(body.name, &reasons, true))
            }
        }
        // Neither context can wait, even as a task, so the second wording
        // says why and the remedy is one its author can follow.
        NoWait::Finally => body
            .at_also(Code::VariableFontNoWait, n, &args)
            .with_remedy(FINALLY_REMEDY),
        NoWait::CutBody => body
            .at_also(Code::VariableFontNoWait, n, &args)
            .with_remedy(CUT_BODY_REMEDY),
    }
}
