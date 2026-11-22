//! D-BREAK-OUTSIDE-LOOP (review rv29 F7): a `break` or `continue` leaves
//! the innermost `loop`, `while`, `repeat` or `for` around it in its own
//! body, and one with none is refused. A `race`'s or `par`'s `finally` is a
//! proc body (04 §4: it "must not wait (checked: it's a proc body)"), so a
//! loop around its statement is not around it: a `break` there that would
//! leave the `finally` gets the second wording. A `cut`'s body is a proc
//! body too (04 §7 ▸ `cut`), so a `break` there that would leave it for a
//! loop around the `cut` gets the third (review rv153 F3). A loop written
//! inside the `finally` or the body is its own. Walked with an explicit
//! stack, so nesting costs no frames.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Node;
use ldh_syntax::{NodeKind, Parse};

/// Where a node sits: how many loops are open around it in its body, and
/// the proc body that body is, if it is one.
#[derive(Clone, Copy)]
struct At {
    loops: u32,
    body: Body,
}

/// The kind of body a `break` would have to leave.
#[derive(Clone, Copy)]
enum Body {
    /// A callable, a handler or a script.
    Own,
    /// The `finally` of a `race` or `par`.
    Finally(&'static str),
    /// A `cut`'s body, with a loop around the `cut` or none.
    Cut { looped: bool },
}

/// The block that is `n`'s `finally`, when `n` is a `race` or `par` with
/// one: its last block.
fn finally_block<'a>(n: Node<'a>) -> Option<Node<'a>> {
    if !n.tokens().any(|t| t.text(n.source) == "finally") {
        return None;
    }
    n.children().filter(|c| c.kind() == NodeKind::Block).last()
}

/// A `cut`'s body: its block.
fn cut_body<'a>(n: Node<'a>) -> Option<Node<'a>> {
    n.children().find(|c| c.kind() == NodeKind::Block)
}

/// D-BREAK-OUTSIDE-LOOP at every `break` and `continue` in `files` with
/// no loop around it in its body.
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
            let top = At {
                loops: 0,
                body: Body::Own,
            };
            let mut stack = vec![(Node::new(item.syntax(), source), top)];
            // The statements that end a match arm's block.
            let mut arm_tails = Vec::new();
            while let Some((n, at)) = stack.pop() {
                match n.kind() {
                    NodeKind::Arm => {
                        if let Some(last) = n
                            .children()
                            .find(|c| c.kind() == NodeKind::Block)
                            .and_then(|b| b.children().last())
                        {
                            arm_tails.push(last.range());
                        }
                    }
                    NodeKind::BreakStmt | NodeKind::ContinueStmt if at.loops == 0 => {
                        let d = outside(parse, n, at.body);
                        // C's `switch` habit: a `break` closing a match arm
                        // with no loop around ends nothing, and deleting it
                        // keeps the arm (diagnostics audit ▸ Part 1).
                        let d = if n.kind() == NodeKind::BreakStmt
                            && matches!(at.body, Body::Own)
                            && arm_tails.contains(&n.range())
                        {
                            let (s, e) = n.range();
                            let src = parse.source();
                            let (s, e) = crate::deletion::range(src, s, e);
                            d.clone()
                                .with_suggestion(parse.span(s, e), &src[s..e], "")
                                .unwrap_or(d)
                        } else {
                            d
                        };
                        out.push(match &label {
                            Some(l) => d.with_item(l.clone()),
                            None => d,
                        });
                        continue;
                    }
                    _ => {}
                }
                let inner = match n.kind() {
                    NodeKind::LoopStmt
                    | NodeKind::WhileStmt
                    | NodeKind::RepeatStmt
                    | NodeKind::ForStmt => At {
                        loops: at.loops + 1,
                        ..at
                    },
                    _ => at,
                };
                let fin = match n.kind() {
                    NodeKind::RaceStmt => finally_block(n).map(|f| (f, Body::Finally("race"))),
                    NodeKind::ParStmt => finally_block(n).map(|f| (f, Body::Finally("par"))),
                    NodeKind::CutStmt => cut_body(n).map(|b| {
                        let looped = at.loops > 0;
                        (b, Body::Cut { looped })
                    }),
                    _ => None,
                };
                for c in n.children() {
                    let child_at = match fin {
                        Some((f, body)) if std::ptr::eq(c.node, f.node) => At { loops: 0, body },
                        _ => inner,
                    };
                    stack.push((c, child_at));
                }
            }
        }
    }
    out
}

/// The diagnostic for `n`, a `break` or `continue` with no loop around it
/// in `body`.
fn outside(parse: &Parse, n: Node<'_>, body: Body) -> Diagnostic {
    let word = n.tokens().next().map_or("break", |t| t.text(n.source));
    let (s, e) = n.range();
    let span = parse.span(s, s + word.len().min(e - s));
    match body {
        Body::Cut { looped: true } => {
            Diagnostic::from_catalog_alternative(Code::BreakOutsideLoop, 1, span, &[("word", word)])
                .expect("08's third wording")
                .with_remedy(format!(
                    "set a flag in the body and test it after the cut: if flag {{ {word} }}"
                ))
        }
        Body::Finally(stmt) => Diagnostic::from_catalog_also(
            Code::BreakOutsideLoop,
            span,
            &[("word", word), ("stmt", stmt)],
        )
        .expect("08's second wording")
        .with_remedy(format!(
            "set a flag in the finally and test it after the {stmt}: if flag {{ {word} }}"
        )),
        Body::Own | Body::Cut { looped: false } => {
            Diagnostic::from_catalog(Code::BreakOutsideLoop, span, &[("word", word)])
                .expect("08's template")
        }
    }
}
