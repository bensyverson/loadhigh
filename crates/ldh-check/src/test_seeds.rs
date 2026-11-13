//! A seed is a `u16` literal from 1 to 65535: a test's `seed N`, the game's
//! rng state (part 12 Revision 31; 04 ▸ 6), and an rng's `seeded N`
//! (rulings ▸ Thirty-fourth round 4). A seed past it, or past what any
//! integer holds (`99999999999999999999`, which `parse_int` cannot read),
//! is D-LITERAL-RANGE at the number, in both checkers (review rv62 S3,
//! rv63 F9: today's checker read neither, and the elaborator recorded
//! only a defect). A judge's code, so today's checker drops its emission
//! in shadow mode and the elaborator's stands (shadow.rs). A zero seed
//! (rulings ▸ Twenty-eighth round 7, Seventy-first round 2) is
//! D-RNG-SEED-ZERO's, a rule of its own beside this one.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::ast::{Item, ItemKind, Node, StmtKind};
use ldh_syntax::{Parse, Token, TokenKind};

use crate::check::Checker;

/// D-LITERAL-RANGE where seed `t`, an integer token of `parse`'s file,
/// does not fit a `u16`; None where it fits.
fn past_u16(parse: &Parse, t: Token, source: &str) -> Option<Diagnostic> {
    let text = t.text(source);
    if crate::expr::parse_int(text).is_some_and(|v| u16::try_from(v).is_ok()) {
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

/// D-LITERAL-RANGE where `node`, a test statement of `parse`'s file, is a
/// `seed` whose integer does not fit a `u16`; None for any other
/// statement, and for a seed that fits.
pub(crate) fn seed_past_u16(parse: &Parse, node: Node<'_>) -> Option<Diagnostic> {
    if node.words().next()?.text != "seed" {
        return None;
    }
    let t = node.tokens().find(|t| t.kind == TokenKind::Int)?;
    past_u16(parse, t, node.source)
}

/// D-LITERAL-RANGE where `item`, an `rng` of `parse`'s file, is seeded
/// with an integer that does not fit a `u16`; None for a seed that fits,
/// and for an rng with none.
pub(crate) fn rng_seed_past_u16(parse: &Parse, item: &Item<'_>) -> Option<Diagnostic> {
    let node = Node::new(item.syntax(), item.source_text());
    let t = node.tokens().find(|t| t.kind == TokenKind::Int)?;
    past_u16(parse, t, item.source_text())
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

impl<'a> Checker<'a, '_> {
    /// `rng name seeded N`'s seed: D-RNG-SEED-ZERO for 0, which would never
    /// change (rulings ▸ Twenty-eighth round 7), and D-LITERAL-RANGE past a
    /// `u16`.
    pub(crate) fn rng_seed(&mut self, item: &Item<'a>, name: &str) {
        let node = Node::new(item.syntax(), item.source_text());
        let source = item.source_text();
        let seed = node.tokens().find(|t| t.kind == TokenKind::Int);
        if let Some(t) = seed
            && t.text(source).bytes().all(|b| b == b'0')
        {
            self.report(Code::RngSeedZero, t.start, t.end(), &[("stream", name)]);
        } else if let Some(d) = rng_seed_past_u16(self.parse, item) {
            let d = d.with_item(self.label.clone());
            crate::shadow::judge_site(&mut self.out.diags, d);
        }
    }
}
