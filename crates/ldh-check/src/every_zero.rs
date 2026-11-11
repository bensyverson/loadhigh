//! D-WAIT-ZERO at a handler's `every 0` (04 §3 ▸ `every N`; leaf
//! `1RMWGH`): its count is a literal (the grammar takes an integer or
//! `frame`), and a count of 0 would come due without end in one tick, as
//! `wait 0` waits nothing.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::ItemKind;
use ldh_syntax::{Parse, TokenKind};

use crate::expr::parse_int;

/// D-WAIT-ZERO at every handler's `every 0` in `files`.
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
                if parse_int(count.text(source)) != Some(0) {
                    continue;
                }
                let d = Diagnostic::from_catalog_also(
                    Code::WaitZero,
                    parse.span(count.start, count.end()),
                    &[],
                )
                .expect("08's second wording")
                .with_remedy("write every frame, or a count from 1")
                .with_item(format!("{owner} {name}, handler {}", t.0.text()));
                out.push(d);
            }
        }
    }
    out
}
