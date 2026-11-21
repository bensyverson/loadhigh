//! D-CUT-BODY-WAITS (04 §7 ▸ `cut`; review rv221 F1 and F2): a cut's
//! body is its trail's proc body, which runs between ticks and never
//! waits, so every statement form that waits is refused written in one,
//! at the statement: a `wait`, `yield`, every `await`, a nested `cut`,
//! and a `race` or `par`. A race or par is refused even when its branches
//! hold no wait — it cannot run between ticks there at all, and behind a
//! forced verdict the ROM never resumes the trail past such a body while
//! the interpreter runs it (review rv228 F1), so its wording names that
//! cause rather than a wait. `text` in a variable font waits but
//! is D-VARIABLE-FONT-NO-WAIT's alone (effects/fontwait.rs), and a `goto`
//! and a `return` are legal in a body. `ldh check` accepted all of these,
//! and the two executors disagreed: the interpreter silently truncated
//! the body at its wait (cut.rs ▸ run_body) and stopped only on the
//! nested cut, while the ROM resumed the body's rest at the trail's next
//! turn (patterns.md Errata 84). Walked with an explicit stack, as
//! loop_exits.rs is, so nesting costs no frames; each node is visited
//! once and no other pass gives the code, so a waiting statement is
//! reported once by construction.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::NodeKind;
use ldh_syntax::Parse;
use ldh_syntax::ast::Node;

/// A cut's body: its block.
fn cut_body<'a>(n: Node<'a>) -> Option<Node<'a>> {
    n.children().find(|c| c.kind() == NodeKind::Block)
}

/// Whether `n`'s form waits, in every form it takes: a wait statement,
/// `yield`, every `await`, a nested `cut`, and a `race`/`par`. A
/// `suspend`'s own body waits only through the waits in it, which this
/// names; `text` in a variable font is fontwait.rs's.
fn waits(n: Node<'_>) -> bool {
    matches!(
        n.kind(),
        NodeKind::WaitStmt
            | NodeKind::YieldStmt
            | NodeKind::AwaitStmt
            | NodeKind::AwaitExpr
            | NodeKind::CutStmt
            | NodeKind::RaceStmt
            | NodeKind::ParStmt
    )
}

/// D-CUT-BODY-WAITS at every statement that waits in a `cut` body in
/// `files`, in a trail and in a task alike.
pub(crate) fn check(files: &[Parse]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in files {
        for item in parse.file().items() {
            let source = item.source_text();
            let keyword = item.item_words().first().map(|w| w.text);
            let label = item
                .name()
                .zip(keyword)
                .map(|(n, k)| format!("{k} {}", n.text));
            let mut stack: Vec<(Node<'_>, bool)> = vec![(Node::new(item.syntax(), source), false)];
            while let Some((n, in_cut)) = stack.pop() {
                if in_cut && waits(n) {
                    out.push(refused(parse, n, label.as_deref()));
                }
                let body = (n.kind() == NodeKind::CutStmt)
                    .then(|| cut_body(n))
                    .flatten();
                for c in n.children() {
                    // The cut's block is its body; everything under it is
                    // in a cut body, a nested cut's own form included.
                    let inner = match &body {
                        Some(b) if std::ptr::eq(c.node, b.node) => true,
                        _ => in_cut,
                    };
                    stack.push((c, inner));
                }
            }
        }
    }
    out
}

/// D-CUT-BODY-WAITS at `n`, a statement that waits in the item `label`
/// names. A `race` or `par` takes 08's second wording: it need hold no
/// wait at all and still cannot run between ticks (review rv228 F1).
fn refused(parse: &Parse, n: Node<'_>, label: Option<&str>) -> Diagnostic {
    let (s, e) = n.range();
    let owner = label.unwrap_or("the program");
    let args: &[(&str, &str)] = &[("stmt", &head(n.text())), ("owner", owner)];
    let span = parse.span(s, e);
    let d = match n.kind() {
        NodeKind::RaceStmt | NodeKind::ParStmt => {
            Diagnostic::from_catalog_alternative(Code::CutBodyWaits, 0, span, args)
        }
        _ => Diagnostic::from_catalog(Code::CutBodyWaits, span, args),
    }
    .expect("08's template");
    match label {
        Some(_) => d.with_item(owner.to_owned()),
        None => d,
    }
}

/// A statement's text up to its first block or line break, as the message
/// names it.
fn head(text: &str) -> String {
    let cut = text.find(['{', '\n']).unwrap_or(text.len());
    text[..cut].trim().to_owned()
}
