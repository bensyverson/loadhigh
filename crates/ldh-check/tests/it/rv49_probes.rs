//! Review rv49's probes of compound widening, the manifest's and a scene's
//! map's typing (commit 35c3dd2) and rv48's inference fixes (bb9ef7a). Each
//! probe asserts what the design or today's checker says.
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).

use super::core_elab_stmts::{DECLS, probe};

/// Today's checker's error diagnostics.
fn old_diags(src: &str) -> Vec<String> {
    let src = format!("{DECLS}{src}\n");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

// ---- compound widening ------------------------------------------------------

/// `clamp(v, lo, hi)` desugars to `min(max(v, lo), hi)` whose inner `max`
/// call has a hidden-copy origin (desugar/args.rs ▸ clamp). Rulings ▸
/// Sixty-fourth round 1 widens only `x op= y`; `max`'s arguments meet as
/// `+`'s operands do and two integer types are D-MIXED-TYPES, as today's
/// checker says.
#[test]
fn rv49_clamps_inner_max_does_not_widen_as_a_compound() {
    let src = "proc go() {\n  w = clamp(w, x, 300)\n}";
    let old = old_diags(src);
    let p = probe(src);
    assert!(
        p.diags.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
        "old: {old:?}\nnew: {:?}\nprogram: {:?}",
        p.diags,
        p.program
    );
}

// ---- emit ---------------------------------------------------------------------

/// An `emit` of another count still types its values: today's checker
/// types them before it compares the count (events.rs ▸ `vals`) and gives
/// both.
#[test]
fn rv49_an_emit_of_another_count_still_judges_its_values() {
    let src = "actor H 8x8 {\n  on E(v, u) { w = v }\n  loop { yield }\n}\n\
proc e() {\n  emit E(w, w)\n  emit E(w + x)\n}";
    let old = old_diags(src);
    assert!(
        old.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
        "{old:?}"
    );
    let new = probe(src).diags;
    assert!(
        new.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
        "old {old:?}\nnew {new:?}"
    );
}

// ---- event inference: cost --------------------------------------------------------

// ---- a failed place ---------------------------------------------------------------

/// After a failed place, a tuple or `rand(a, b)` value's own error is
/// still said: only the D-ANNOTATION-NEEDED a bare `(1, 2)` would draw is
/// kept off (rv48 F4); `w + x` inside the tuple and `rand(w, x)`'s typed
/// bounds are independent errors today's checker reports beside the
/// place's (D-MIXED-TYPES).
#[test]
fn rv49_a_tuples_own_error_is_said_after_a_failed_place() {
    for s in [
        "p.nope = (w + x, 1)",
        "K = (w + x, 1)",
        "p.nope = rand(w, x)",
    ] {
        let src = format!("let K: v2 = (0, 0)\nvar p: v2 = (0, 0)\nproc go() {{\n  {s}\n}}");
        let old = old_diags(&src);
        assert!(
            old.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
            "{old:?}"
        );
        let new = probe(&src).diags;
        assert!(
            new.iter().any(|d| d.starts_with("D-MIXED-TYPES")),
            "{s}\nold {old:?}\nnew {new:?}"
        );
    }
}

/// What only the failed place could type still adds nothing to the
/// place's one report, inside a tuple too (rv48 F4 kept).
#[test]
fn rv49_a_value_only_its_place_could_type_stays_quiet_after_a_failed_place() {
    for s in [
        "p.nope = rand(1, 5)",
        "p.nope = (1, (2, 3))",
        "p.nope = (.left, 1)",
        "p.nope = .left",
    ] {
        let src = format!("var p: v2 = (0, 0)\nproc go() {{\n  {s}\n}}");
        let new = probe(&src).diags;
        assert!(
            new.len() == 1 && new[0].starts_with("D-UNKNOWN-NAME"),
            "{s}\n{new:?}"
        );
    }
}
