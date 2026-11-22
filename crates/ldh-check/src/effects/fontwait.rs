//! D-VARIABLE-FONT-NO-WAIT (04 §7 ▸ Fonts in text): `text` in a variable
//! font is a primitive wait, so it is refused where waiting is: in a `fn`,
//! a `proc`, a `finally` and a `cut` body. 04 §7 also names a raster band,
//! but a band holds only an expression (02 ▸ raster), where no `text`
//! statement can stand.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

use super::body::{Body, BodyKind};
use super::callables::Context;
use super::local::Local;
use super::proc_task::{NoAwait, calls_that_cannot_await, proc_to_task};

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
                    // text stands in is the one that names it.
                    NodeKind::CutStmt => Some(NoWait::CutBody),
                    _ if finally && block == blocks => Some(NoWait::Finally),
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
/// D-FN-IMPURE for a drawing proc.
const FN_RETURN_REMEDY: &str =
    "return the text to the caller, which draws it where waiting is allowed";
const FINALLY_REMEDY: &str =
    "draw the text in a fixed font, or move the text out of the finally block";
const CUT_BODY_REMEDY: &str = "draw the text in a fixed font, or move it out of the cut body: write it after the cut, where its trail resumes";

/// Whether a `fn`'s every call can stand as a proc's: a statement or a
/// whole right-hand side, outside a `fn` or a default, which a drawing
/// proc would make impure (D-FN-IMPURE).
fn can_be_a_proc(cx: &Context<'_, '_>, body: &Body<'_>) -> bool {
    cx.calls_of(body.name)
        .all(|(b, c)| c.pos.proc_may_stand() && !matches!(b.kind, BodyKind::Fn | BodyKind::Default))
}

/// A `proc`'s remedy where some call cannot await: the fixed font, or the
/// move that makes the task fix followable, one every call site can make.
fn proc_remedy(body: &Body<'_>, reasons: &[NoAwait]) -> String {
    let mut moves: Vec<&str> = Vec::new();
    for reason in reasons {
        let why = match reason {
            NoAwait::Finally => "out of the finally",
            NoAwait::CutBody => "out of the cut body",
            NoAwait::Expression => "to a statement of its own",
            NoAwait::CannotWait => "to a task, a script or a handler",
        };
        if !moves.contains(&why) {
            moves.push(why);
        }
    }
    let moves = moves.join(" and ");
    format!(
        "draw the text in a fixed font, or move the call {moves}, then make {} a task and await it",
        body.name
    )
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
        // A `fn`'s text keeps 08's first wording; a `fn` whose calls allow
        // a proc keeps the proc half of its remedy.
        NoWait::Fn => {
            let can_be_proc = can_be_a_proc(cx, body);
            body.at(Code::VariableFontNoWait, n, &args)
                .with_remedy(if can_be_proc {
                    FN_REMEDY
                } else {
                    FN_RETURN_REMEDY
                })
        }
        // A proc becomes a task where every call can await; else only the
        // remedy, which names where the call must move.
        NoWait::Proc => {
            let d = body.at(Code::VariableFontNoWait, n, &args);
            let reasons = calls_that_cannot_await(cx, body);
            if reasons.is_empty() {
                proc_to_task(cx, body, local, d)
            } else {
                d.with_remedy(proc_remedy(body, &reasons))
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
