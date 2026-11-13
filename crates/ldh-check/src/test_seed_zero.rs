//! D-RNG-SEED-ZERO at a test's `seed 0` (rulings ▸ Seventy-first round 2):
//! the seed is the default stream's state, and the xorshift keeps state 0
//! at 0, as it does for `rng … seeded 0` (items.rs ▸ rng_seed).

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::TokenKind;
use ldh_syntax::ast::{Item, StmtKind};

use crate::check::Checker;

/// The remedy for a test's seed: the catalog's names `seeded`, the `rng`
/// item's word, and the catalog holds one remedy per code (08 ▸
/// D-RNG-SEED-ZERO). The elaborator reports the same words.
pub(crate) const REMEDY: &str = "seed it with any other value, such as seed 1";

/// The diagnostic for a test's seed of 0 over `span`, in the row's second
/// wording, which names no stream.
pub(crate) fn diagnostic(span: ldh_diag::Span) -> Diagnostic {
    Diagnostic::from_catalog_also(Code::RngSeedZero, span, &[])
        .expect("08's second wording, which has no holes")
        .with_remedy(REMEDY)
}

impl<'a> Checker<'a, '_> {
    /// Reports each `seed 0` among test `item`'s statements. A test's
    /// statements stand only at the top of its block (02; the parser's
    /// `test_block`), so its script is all there is to read.
    #[inline(never)]
    pub(crate) fn test_seed_zero(&mut self, item: &Item<'a>) {
        for s in item.script() {
            let node = s.syntax();
            if s.kind() != StmtKind::Test || node.words().next().map(|w| w.text) != Some("seed") {
                continue;
            }
            let Some(t) = node.tokens().find(|t| t.kind == TokenKind::Int) else {
                continue;
            };
            if crate::expr::parse_int(t.text(node.source)) == Some(0) {
                let d = diagnostic(self.parse.span(t.start, t.end()));
                let d = if self.label.is_empty() {
                    d
                } else {
                    d.with_item(self.label.clone())
                };
                self.out.diags.push(d);
            }
        }
    }
}
