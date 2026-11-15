//! Review rv104's fixes beyond its probes (rv104_probes.rs): a text's
//! width counts its glyphs, escapes read, `\g{name}` one glyph and a base
//! with its mark one (F1); a top-level initializer's template holes are
//! read where it is shown (F2); a `let` calling a `fn` that names a scene's
//! field is one error, as naming it directly is (F3).

use super::rv101_probes::all;

fn drawn(decls: &str, stmt: &str) -> String {
    format!("{decls}scene S {{\n  {stmt}\n  wait 1\n}}\nstart S\n")
}

// ---- F1: glyphs, not characters as written ---------------------------------

/// A named glyph is one glyph, whatever its name's length.
#[test]
fn a_named_glyph_is_one_glyph() {
    assert_eq!(
        all(&drawn("", "text \"\\g{heart}\\g{heart}\" at (30, 31)")),
        Vec::<String>::new()
    );
    let got = all(&drawn("", "text \"\\g{heart}\\g{heart}\" at (31, 31)"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("a text of 2 glyphs"), "{got:#?}");
}

/// A base and the mark the table joins to it are one glyph (02 ▸ NFC),
/// written as characters or as escapes.
#[test]
fn a_base_and_its_mark_are_one_glyph() {
    for stmt in [
        "text \"e\u{301}\" at (31, 31)",
        "text \"e\\u{301}\" at (31, 31)",
    ] {
        assert_eq!(all(&drawn("", stmt)), Vec::<String>::new(), "{stmt}");
    }
}

/// A text that does run past the map's last cell is refused with its
/// glyphs counted, not its characters as written.
#[test]
fn a_refusal_counts_glyphs() {
    let got = all(&drawn("", "text \"\\u{41}\\u{41}\\u{41}\" at (30, 31)"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("a text of 3 glyphs"), "{got:#?}");
}

/// A template's text between holes is read the same way.
#[test]
fn a_template_text_run_counts_glyphs() {
    let decls = "var n: u8 = 0\n";
    assert_eq!(
        all(&drawn(decls, "text \"\\u{41}{n:3}\" at (28, 31)")),
        Vec::<String>::new()
    );
    let got = all(&drawn(decls, "text \"\\u{41}\\\"{n:3}\" at (28, 31)"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("a text of 5 glyphs"), "{got:#?}");
}

/// `center` takes its column from the glyphs: 32 escaped quotes are as
/// wide as the map, from column 0 of its last row, and end on its last
/// cell; one more runs past it.
#[test]
fn center_counts_glyphs() {
    let quotes = |n: usize| "\\\"".repeat(n);
    let fits = format!("center(\"{}\", 31)", quotes(32));
    assert_eq!(all(&drawn("", &fits)), Vec::<String>::new());
    let past = format!("center(\"{}\", 31)", quotes(33));
    let got = all(&drawn("", &past));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("a text of 33 glyphs"), "{got:#?}");
}

// ---- F2: a stored template's holes are read where it is shown --------------

/// A template passed to a `fn` in a top-level initializer is stored too,
/// so its holes are passed over; the `fn` itself names no field.
#[test]
fn a_hole_inside_a_call_in_an_initializer_is_read_where_shown() {
    let src = "scene Level {\n  score: u8 = 0\n  text pick(MSG) at (0, 0)\n  wait 1\n}\nstart Level\nfn pick(t: text) -> text {\n  return t\n}\nlet MSG: text = pick(\"SCORE {Level.score}\")\n";
    assert_eq!(all(src), Vec::<String>::new());
}

/// Outside a hole the initializer is still judged: the field named
/// beside the template is refused, the one in its hole is not counted.
#[test]
fn a_field_beside_a_template_in_an_initializer_is_still_refused() {
    let src = "scene Level {\n  score: u8 = 0\n  wait 1\n}\nstart Level\nvar msg: text = if Level.score > 0 { \"S {Level.score}\" } else { \"NONE\" }\n";
    assert_eq!(
        all(src),
        [
            "t.ldh:6:20 D-SCENE-NOT-CURRENT: the initializer of var msg names Level.score, which exists only while Level is current"
        ]
    );
}

/// A scene's body still names a field in a hole of a template it shows.
#[test]
fn a_hole_in_another_scenes_body_is_still_refused() {
    let src = "scene Level {\n  score: u8 = 0\n  wait 1\n}\nscene Title {\n  text \"S {Level.score}\" at (0, 0)\n  wait 1\n}\nstart Level\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].contains("D-SCENE-NOT-CURRENT"), "{got:#?}");
}

/// A template a called `fn` returns is still followed into its holes,
/// until question 578 is ruled.
#[test]
fn a_hole_in_a_template_a_called_fn_returns_is_counted_until_question_578() {
    let src = "scene Level {\n  score: u8 = 0\n  text M at (0, 0)\n  wait 1\n}\nstart Level\nfn msg() -> text {\n  return \"S {Level.score}\"\n}\nlet M: text = msg()\n";
    assert_eq!(
        all(src),
        [
            "t.ldh:10:15 D-SCENE-NOT-CURRENT: the initializer of let M names Level.score, which exists only while Level is current"
        ]
    );
}

// ---- F3: one error for a `let` calling a fn that names a scene field -------

/// The fn's other run-time reads are still D-LET-NOT-CONSTANT's.
#[test]
fn a_let_calling_a_fn_that_reads_a_var_too_is_refused_for_the_var() {
    let src = "scene Level {\n  won: bool = false\n  wait 1\n}\nstart Level\nvar g: bool = false\nfn seen() -> bool {\n  return Level.won && g\n}\nlet K: bool = seen()\n";
    let got = all(src);
    assert!(
        got.iter()
            .any(|d| d.contains("D-LET-NOT-CONSTANT") && d.contains("var g")),
        "{got:#?}"
    );
    assert!(
        got.iter().any(|d| d.contains("D-SCENE-NOT-CURRENT")),
        "{got:#?}"
    );
}

/// A `fn` reading an actor's field is still D-LET-NOT-CONSTANT's.
#[test]
fn a_let_calling_a_fn_that_reads_an_actor_field_is_refused() {
    let src = "actor Ball 8x8 {\n  hp: u8 = 0\n  wait 1\n}\nfn count() -> u8 {\n  return Ball.hp\n}\nlet K: u8 = count()\nscene S {\n  wait 1\n}\nstart S\n";
    let got = all(src);
    assert!(
        got.iter().any(|d| d.contains("D-LET-NOT-CONSTANT")),
        "{got:#?}"
    );
}
