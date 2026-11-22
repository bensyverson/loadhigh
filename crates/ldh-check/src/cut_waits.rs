//! D-CUT-BODY-WAITS (04 §7 ▸ `cut`; review rv221 F1 and F2): a cut's
//! body is its trail's proc body, which runs between ticks and never
//! waits, so every statement form that waits is refused written in one,
//! at the statement: a `wait`, `yield`, every `await`, a nested `cut`,
//! and a `race` or `par`. A race or par is refused even when its branches
//! hold no wait — it runs on the tick's walk, and a cut body runs between
//! ticks, so it cannot run there at all (review rv228 F1) — and 08 gives
//! that case a wording of its own; one whose branches do hold a wait
//! takes the first wording (review rv231 F2). `text` in a variable font
//! waits but is D-VARIABLE-FONT-NO-WAIT's alone (effects/fontwait.rs),
//! and a `goto` and a `return` are legal in a body. `ldh check` accepted
//! all of these, and the two executors disagreed: the interpreter silently
//! truncated the body at its wait (cut.rs ▸ run_body) and stopped only on
//! the nested cut, while the ROM resumed the body's rest at the trail's
//! next turn (patterns.md Errata 84). Walked with an explicit stack, as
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

/// Whether `n` holds a statement that waits in one of its own branch
/// blocks: a `wait`, `yield`, an `await`, or a `cut`. A `finally` is no
/// branch (a wait there is D-FINALLY-EFFECT's, and the race or par does
/// not wait because of it), and a nested `race` or `par` is no wait of its
/// own, though a wait inside its branches is one.
pub(crate) fn holds_wait(n: Node<'_>) -> bool {
    holds_wait_where(n, |_| true)
}

/// [`holds_wait`], with `await_waits` judging whether each `await` form in
/// the branches waits (a caller that knows the callees' facts).
pub(crate) fn holds_wait_where(n: Node<'_>, await_waits: impl Fn(Node<'_>) -> bool) -> bool {
    let mut blocks: Vec<Node<'_>> = n
        .children()
        .filter(|c| c.kind() == NodeKind::Block)
        .collect();
    if n.tokens().any(|t| t.text(n.source) == "finally") {
        blocks.pop();
    }
    let mut stack = blocks;
    while let Some(m) = stack.pop() {
        match m.kind() {
            NodeKind::WaitStmt | NodeKind::YieldStmt | NodeKind::CutStmt => return true,
            NodeKind::AwaitStmt | NodeKind::AwaitExpr if await_waits(m) => return true,
            _ => {}
        }
        stack.extend(m.children());
    }
    false
}

/// D-CUT-BODY-WAITS at `n`, a statement that waits in the item `label`
/// names. A `race` or `par` whose branches hold no wait takes 08's second
/// wording: it runs on the tick's walk and cannot run between ticks; one
/// whose branches do hold a wait takes the first (review rv231 F2).
fn refused(parse: &Parse, n: Node<'_>, label: Option<&str>) -> Diagnostic {
    let (s, e) = n.range();
    let owner = label.unwrap_or("the program");
    let args: &[(&str, &str)] = &[("stmt", &head(n.text())), ("owner", owner)];
    let span = parse.span(s, e);
    let d = match n.kind() {
        NodeKind::RaceStmt | NodeKind::ParStmt if !holds_wait(n) => {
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
