//! D-BREAK-OUTSIDE-LOOP (review rv29 F7): a `break` or `continue` leaves
//! the innermost `loop`, `while`, `repeat` or `for` around it in its own
//! body, and one with none is refused. A `race`'s or `par`'s `finally` is a
//! proc body (04 §4: it "must not wait (checked: it's a proc body)"), so a
//! loop around its statement is not around it: a `break` there that would
//! leave the `finally` gets the second wording. A loop written inside the
//! `finally` is its own. Walked with an explicit stack, so nesting costs no
//! frames.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::Node;
use ldh_syntax::{NodeKind, Parse};

/// Where a node sits: how many loops are open around it in its body, and
/// the `race` or `par` whose `finally` that body is, if it is one.
#[derive(Clone, Copy)]
struct At {
    loops: u32,
    finally_of: Option<&'static str>,
}

/// The block that is `n`'s `finally`, when `n` is a `race` or `par` with
/// one: its last block.
fn finally_block<'a>(n: Node<'a>) -> Option<Node<'a>> {
    if !n.tokens().any(|t| t.text(n.source) == "finally") {
        return None;
    }
    n.children().filter(|c| c.kind() == NodeKind::Block).last()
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
                finally_of: None,
            };
            let mut stack = vec![(Node::new(item.syntax(), source), top)];
            while let Some((n, at)) = stack.pop() {
                match n.kind() {
                    NodeKind::BreakStmt | NodeKind::ContinueStmt if at.loops == 0 => {
                        let d = outside(parse, n, at.finally_of);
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
                    NodeKind::RaceStmt => finally_block(n).map(|f| (f, "race")),
                    NodeKind::ParStmt => finally_block(n).map(|f| (f, "par")),
                    _ => None,
                };
                for c in n.children() {
                    let child_at = match fin {
                        Some((f, stmt)) if std::ptr::eq(c.node, f.node) => At {
                            loops: 0,
                            finally_of: Some(stmt),
                        },
                        _ => inner,
                    };
                    stack.push((c, child_at));
                }
            }
        }
    }
    out
}

/// The diagnostic for `n`, a `break` or `continue` with no loop around it,
/// in the `finally` of a `stmt` when `finally_of` names one.
fn outside(parse: &Parse, n: Node<'_>, finally_of: Option<&str>) -> Diagnostic {
    let word = n.tokens().next().map_or("break", |t| t.text(n.source));
    let (s, e) = n.range();
    let span = parse.span(s, s + word.len().min(e - s));
    match finally_of {
        Some(stmt) => Diagnostic::from_catalog_also(
            Code::BreakOutsideLoop,
            span,
            &[("word", word), ("stmt", stmt)],
        )
        .expect("08's second wording")
        .with_remedy(format!(
            "set a flag in the finally and test it after the {stmt}: if flag {{ {word} }}"
        )),
        None => Diagnostic::from_catalog(Code::BreakOutsideLoop, span, &[("word", word)])
            .expect("08's template"),
    }
}
