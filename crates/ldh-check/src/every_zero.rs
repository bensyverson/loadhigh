//! D-WAIT-ZERO at a handler's `every 0` (04 §3 ▸ `every N`; leaf
//! `1RMWGH`): its count is a literal (the grammar takes an integer or
//! `frame`), and a count of 0 would come due without end in one tick, as
//! `wait 0` waits nothing. A count past `u32` is D-LITERAL-RANGE, as a
//! wait's is (wait_counts.rs; leaf `RZoSi3`).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::ItemKind;
use ldh_syntax::{Parse, TokenKind};

use crate::expr::parse_int;
use crate::wait_counts::count_past_u32;

/// D-WAIT-ZERO at every handler's `every 0` in `files`, and
/// D-LITERAL-RANGE at a count past `u32`.
pub(crate) fn check(files: &[Parse]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in files {
        for item in parse.file().items() {
            let owner = match item.kind {
                ItemKind::Actor => "actor",
                ItemKind::Scene => "scene",
                _ => continue,
            };
            let name = item.name().map_or("", |n| n.text);
            for h in item.handlers() {
                let Some(t) = h.trigger() else { continue };
                let source = t.0.source;
                let mut toks = t.0.tokens();
                let every = toks.next().is_some_and(|k| k.text(source) == "every");
                let Some(count) = toks.next().filter(|c| every && c.kind == TokenKind::Int) else {
                    continue;
                };
                let span = parse.span(count.start, count.end());
                let item = format!("{owner} {name}, handler {}", t.0.text());
                let d = match parse_int(count.text(source)) {
                    Some(0) => Diagnostic::from_catalog_also(Code::WaitZero, span, &[])
                        .expect("08's second wording")
                        .with_remedy("write every frame, or a count from 1"),
                    // A count is at most a `u32`, as a wait's (question 342).
                    Some(v) if v <= i64::from(u32::MAX) => continue,
                    _ => count_past_u32(
                        Diagnostic::from_catalog(
                            Code::LiteralRange,
                            span,
                            &[
                                ("value", count.text(source)),
                                ("ty", "a count of ticks"),
                                ("max", "4294967295"),
                                ("place", &format!("every {}", count.text(source))),
                            ],
                        )
                        .expect("08's template"),
                    ),
                };
                out.push(d.with_item(item));
            }
        }
    }
    out
}
