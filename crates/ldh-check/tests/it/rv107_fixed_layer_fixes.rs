//! Review rv107's F1 and F5, both in `clear(fixed)`'s size
//! (effects/fixed_layer.rs), fixed with question 570 (c)'s declaration
//! (rulings ▸ Eighty-ninth round 1). The probes are rv107's
//! (crates/ldh-check/tests/it/rv107_probes.rs in its worktree), F1's
//! restated for the declaration: the rows `clear(fixed)` clears are no
//! longer inferred from texts, so the checker and the interpreter read one
//! fact, the declared overlay, and the one place a text's row is still
//! read (D-FIXED-ROW-UNDECLARED) folds it as the elaborator folds every
//! constant.

use super::core_elab_stmts::probe;
use super::rv101_probes::all;

fn budget_codes(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter(|d| d.contains("D-WRITES-EXCEED-BUDGET"))
        .collect()
}

/// F1: six overlay rows and the HUD are 7 × 25 + 8 = 183, past B = 170,
/// whatever rows the texts are written at; a row written `2 + 6` is row 8,
/// in the overlay, as the typed AST folds it.
#[test]
fn f1_clear_fixed_counts_the_declared_rows_and_a_folded_text_row_is_in_them() {
    let src = "scene S {\n  hud top 1 overlay 3..9\n  text \"A\" at (0, 3) on fixed\n  text \"F\" at (0, 2 + 6) on fixed\n  wait 1\n  clear(fixed)\n  wait 1\n}\nstart S\n";
    let got = all(src);
    assert_eq!(budget_codes(src).len(), 1, "{got:?}");
    assert!(
        !got.iter().any(|d| d.contains("D-FIXED-ROW-UNDECLARED")),
        "{got:?}"
    );
    let p = probe(&src.replace("start S\n", ""));
    let printed = p.program.expect("a typed AST");
    assert!(printed.contains("hud top 1 overlay 3..9"), "{printed}");
    assert!(printed.contains("at (0u8, 8u8) on fixed"), "{printed}");
}

/// F1: a folded row outside the overlay is refused as a literal one is.
#[test]
fn f1_a_folded_row_outside_the_overlay_is_refused() {
    let src = "scene S {\n  hud top 1 overlay 3..9\n  text \"F\" at (0, 2 + 7) on fixed\n  wait 1\n}\nstart S\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(
        got[0].contains("D-FIXED-ROW-UNDECLARED: text at row 9"),
        "{got:?}"
    );
}

fn time_clears(n: usize) -> std::time::Duration {
    let body: String = "  wait 1\n  clear(fixed)\n".repeat(n);
    let src = format!("scene S {{\n  hud top 1\n{body}  wait 1\n}}\nstart S\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let start = std::time::Instant::now();
    let _ = ldh_check::check(&parses);
    start.elapsed()
}

/// F5: D-WRITES-EXCEED-BUDGET read a scene's fixed layer by walking every
/// file's items and the scene's whole tree once per `clear(fixed)`, so n
/// clears cost n walks of a tree of size n. The layer is now read from the
/// scene's settings alone, once per body. Linear is 8x from n to 8n,
/// quadratic 64x; the bound is linear.rs's 24x. Measured before the fix
/// (rv107, debug build, 2026-11-15): 250 to 2,000 clears 55 ms to 2.2 s,
/// 40x.
#[test]
#[ignore = "pre-release: measures time (rv107 F5, clear(fixed) sizing grows linearly)"]
fn prerelease_timing_rv107_f5_clear_fixed_sizing_grows_linearly() {
    const BASE: usize = 250;
    let mut attempts = Vec::new();
    for _ in 0..3 {
        let times: Vec<_> = (0..4).map(|k| time_clears(BASE << k)).collect();
        let ratio = times[3].as_secs_f64() / times[0].as_secs_f64().max(1e-6);
        if ratio < 24.0 {
            return;
        }
        attempts.push(format!("{times:?}: {ratio:.1}x"));
    }
    panic!(
        "{BASE} to {} clears grew more than 24x: {attempts:#?}",
        BASE * 8
    );
}
