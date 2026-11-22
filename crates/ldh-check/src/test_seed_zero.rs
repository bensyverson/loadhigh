//! D-RNG-SEED-ZERO at a test's `seed 0` (rulings ▸ Seventy-first round 2):
//! the seed is the default stream's state, and the xorshift keeps state 0
//! at 0, as it does for `rng … seeded 0`. The post-pass reports both
//! (decl_checks.rs), and the elaborator a test's too (elab/stmt_forms.rs).

use ldh_diag::{Code, Diagnostic};

/// The remedy for a test's seed: the catalog's names `seeded`, the `rng`
/// item's word, and the catalog holds one remedy per code (08 ▸
/// D-RNG-SEED-ZERO). The elaborator reports the same words.
pub(crate) const REMEDY: &str = "seed it with any other value, such as seed 1";

/// The diagnostic for a test's seed of 0, the literal `old` over `span`,
/// in the row's second wording, which names no stream.
pub(crate) fn diagnostic(span: ldh_diag::Span, old: &str) -> Diagnostic {
    let d = Diagnostic::from_catalog_also(Code::RngSeedZero, span.clone(), &[])
        .expect("08's second wording, which has no holes")
        .with_remedy(REMEDY);
    seed_1(d, span, old)
}

/// `d` with the suggestion that seeds 1 in place of the literal `old` over
/// `span`: another stream, so a suggestion (diagnostics audit ▸ Part 1).
pub(crate) fn seed_1(d: Diagnostic, span: ldh_diag::Span, old: &str) -> Diagnostic {
    d.clone().with_suggestion(span, old, "1").unwrap_or(d)
}
