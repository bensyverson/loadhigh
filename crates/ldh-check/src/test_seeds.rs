//! A test's `seed N` is a `u16` literal, the game's rng state (part 12
//! Revision 31; 04 ▸ 6): a seed past it is D-LITERAL-RANGE at the number,
//! in both checkers (review rv62 S3: today's checker read no seed, and the
//! elaborator recorded only a defect). A judge's code, so today's checker
//! drops its emission in shadow mode and the elaborator's stands
//! (shadow.rs). A zero seed (rulings ▸ Seventy-first round 2) is
//! D-RNG-SEED-ZERO's, a rule of its own beside this one.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{ItemKind, Node, StmtKind};
use ldh_syntax::{Parse, TokenKind};

/// D-LITERAL-RANGE where `node`, a test statement of `parse`'s file, is a
/// `seed` whose integer does not fit a `u16`; None for any other
/// statement, and for a seed that fits.
pub(crate) fn seed_past_u16(parse: &Parse, node: Node<'_>) -> Option<Diagnostic> {
    if node.words().next()?.text != "seed" {
        return None;
    }
    let t = node.tokens().find(|t| t.kind == TokenKind::Int)?;
    let text = t.text(node.source);
    let value = crate::expr::parse_int(text)?;
    if u16::try_from(value).is_ok() {
        return None;
    }
    let max = u16::MAX.to_string();
    let d = Diagnostic::from_catalog(
        Code::LiteralRange,
        parse.span(t.start, t.end()),
        &[
            ("value", text),
            ("ty", "u16"),
            ("max", &max),
            ("place", "seed"),
        ],
    )
    .expect("08's D-LITERAL-RANGE");
    Some(d.with_remedy(format!("write a seed from 1 to {max}")))
}

/// Today's checker's: every test's seeds past a `u16`, after the walk.
pub(crate) fn check(files: &[Parse]) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for parse in files {
        for item in parse.file().items().filter(|i| i.kind == ItemKind::Test) {
            let source = item.source_text();
            let name = item.name().map_or("", |n| n.text);
            for d in item.syntax().descendants() {
                if StmtKind::of(d.kind) != Some(StmtKind::Test) {
                    continue;
                }
                if let Some(diag) = seed_past_u16(parse, Node::new(d, source)) {
                    let diag = diag.with_item(format!("test {name}"));
                    crate::shadow::judge_site(&mut out, diag);
                }
            }
        }
    }
    out
}
