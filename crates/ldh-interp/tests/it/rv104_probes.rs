//! Review rv104: interpreter probes of 4c505122. Red: each states what the
//! design wants and fails on the code as reviewed.

use crate::support::{check, input, parse_clean, run};

/// F1's interpreter half: an escape is one character (02 ▸ Literals), so
/// `"\u{41}"` is one glyph and fits on the map's last cell. The typed
/// AST's text holds the string as written, and draw.rs ▸ glyphs counts its
/// source characters, six here, so the run stops with TextOutsideMap; the
/// checker's D-TEXT-OUTSIDE-MAP counts the same way (the ldh-check probe
/// rv104_probes::f1_an_escaped_character_is_one_glyph). The column is a
/// `var`, so the checker cannot judge the text and accepts the program.
#[test]
fn f1_an_escaped_character_is_one_glyph_on_the_map() {
    let src = "game T { target: dmg, edition: 1 }\nvar c: u8 = 31\nscene S {\n  text \"\\u{41}\" at (c, 31)\n  loop { yield }\n}\nstart S\n";
    let files = parse_clean("t.ldh", src);
    let errors: Vec<String> = check(&files)
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "the checker refuses it: {errors:#?}");
    let got = run(&files, &input(3, &[]))
        .map(|_| ())
        .map_err(|e| format!("{e:?}"));
    assert_eq!(got, Ok(()));
}
