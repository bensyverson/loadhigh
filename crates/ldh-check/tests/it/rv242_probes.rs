//! Review rv242's probes of 160f764e (a palette name gbcli refuses).
//!
//! F2: gbcli refuses two palettes, or a palette and an image, whose labels
//! are one symbol: a palette's label is `Palette` and each word between
//! `_`s capitalized, the `_`s dropped (gbcli crates/build/src/images/emit/
//! gbc.rs ▸ palette_names; find.rs ▸ palette_collision), so `x2` and `x_2`
//! are both `PaletteX2`, and a sprite whose stem is `palette` defines
//! `PaletteTilesEnd`, which a palette `tiles_end` defines too. `ldh check`
//! passes both and `ldh build` stops on gbcli's relayed `bad_request`, which
//! 09 ▸ Names and paths gbcli refuses says the check catches first.

use ldh_diag::{Diagnostic, Severity};

fn report(src: &str) -> (Vec<Diagnostic>, bool) {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        parses[0].errors().is_empty(),
        "{:?}\n{src}",
        parses[0].errors()
    );
    let checked = ldh_check::check(&parses);
    let accepted = checked.runnable().is_some();
    (checked.diagnostics, accepted)
}

fn errors(diags: &[Diagnostic]) -> Vec<String> {
    diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

const SCENE: &str = "scene Play {\n  wait 1\n}\nstart Play\n";

/// `ldh build` on Pong with these two palettes added: "the palette `x2` in
/// the manifest's palettes and the palette `x_2` in the manifest's palettes
/// would both define `PaletteX2` in the program" (exit 4).
#[test]
#[ignore = "red probe: rv242 F2"]
fn f2_two_palettes_of_one_gbcli_label_are_refused() {
    let src = format!(
        "palette x2 (white, lightgray, darkgray, black)\n\
         palette x_2 (white, lightgray, darkgray, black)\n{SCENE}"
    );
    let (diags, accepted) = report(&src);
    assert!(!accepted, "x2 and x_2 check clean:\n{diags:#?}");
}

/// `ldh build` on Pong with these added: "…/pad/palette.pixels and the
/// palette `tiles_end` in the manifest's palettes would both define
/// `PaletteTilesEnd` in the program" (exit 4).
#[test]
#[ignore = "red probe: rv242 F2"]
fn f2_a_palette_and_an_image_of_one_gbcli_label_are_refused() {
    let src = format!(
        "sprite pal_ette 8x8 (dot)\n\
         palette tiles_end (white, lightgray, darkgray, black)\n{SCENE}"
    );
    let (diags, accepted) = report(&src);
    assert!(!accepted, "pal_ette and tiles_end check clean:\n{diags:#?}");
}

/// The guard must not narrow: names of distinct labels stay legal.
#[test]
fn palettes_of_distinct_labels_stay_clean() {
    let src = format!(
        "palette x2 (white, lightgray, darkgray, black)\n\
         palette x_3 (white, lightgray, darkgray, black)\n\
         palette a_b_c (white, lightgray, darkgray, black)\n{SCENE}"
    );
    let (diags, accepted) = report(&src);
    assert!(accepted, "{:?}", errors(&diags));
}

/// 160f764e's rule as gbcli's `is_label` (protocol/src/palettes/rules.rs):
/// a lowercase letter, then lowercase letters, digits or `_`. A trailing or
/// doubled `_` is inside that alphabet and stays legal.
#[test]
fn the_name_rule_matches_gbclis_is_label() {
    for name in ["a", "a_", "a__b", "z9", "p_2_"] {
        assert!(ldh_ir::ast::is_palette_name(name), "{name}");
    }
    for name in ["", "_", "_a", "9a", "A", "aB", "a-b", "dmg", "é"] {
        assert!(!ldh_ir::ast::is_palette_name(name), "{name}");
    }
}
