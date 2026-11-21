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
use super::proc_task::proc_to_task;

/// The font a `text` statement names, the word after `font`; None for the
/// game font, which is fixed.
pub(crate) fn text_font<'a>(n: Node<'a>) -> Option<&'a str> {
    let mut words = n.words().skip_while(|w| w.text != "font");
    words.next()?;
    words.next().map(|w| w.text)
}

/// Where waiting is refused, and how the diagnostic names it.
#[derive(Clone, Copy)]
enum NoWait {
    /// The whole body: a `fn` or a `proc`.
    Callable(&'static str),
    Finally,
    CutBody,
}

pub(crate) fn check(body: &Body<'_>, local: &Local<'_>, cx: &Context<'_, '_>) -> Vec<Diagnostic> {
    let top = match body.kind {
        BodyKind::Fn => Some(NoWait::Callable("fn")),
        BodyKind::Proc => Some(NoWait::Callable("proc")),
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
            let d = report(body, n, ctx);
            // A proc's own text: the proc becomes a task, as D-PROC-WAITS's
            // fix makes it (rulings ▸ Hundred-twenty-first round 8).
            out.push(match ctx {
                NoWait::Callable("proc") => proc_to_task(cx, body, d),
                _ => d,
            });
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
                    NodeKind::CutStmt => ctx.or(Some(NoWait::CutBody)),
                    _ if finally && block == blocks => ctx.or(Some(NoWait::Finally)),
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
/// so 08 gives each a remedy it can follow.
const FINALLY_REMEDY: &str =
    "draw the text in a fixed font, or move the text out of the finally block";
const CUT_BODY_REMEDY: &str = "draw the text in a fixed font, or move it out of the cut body: write it after the cut, where its trail resumes";

fn report(body: &Body<'_>, n: Node<'_>, ctx: NoWait) -> Diagnostic {
    let stmt = n
        .children()
        .next()
        .map_or("text".to_owned(), |s| format!("text {}", s.text()));
    let font = text_font(n).unwrap_or("");
    let (owner, kind, name) = match ctx {
        NoWait::Callable(kind) => (body.label.clone(), kind, body.name),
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
        // A `proc` keeps 08's first wording and its fix; a `fn` takes the
        // first too, with no fix (Revision 1282).
        NoWait::Callable(_) => body.at(Code::VariableFontNoWait, n, &args),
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
