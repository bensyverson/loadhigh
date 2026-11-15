//! A stored template's holes are read where it is shown (03 ▸ Templates;
//! Revision 206, confirmed in rulings ▸ Eighty-ninth round 6), so a hole
//! naming a scene's field is judged in the code that reads the template:
//! a top-level `let`'s or `var`'s, a table row's, or one a field default
//! holds (review rv107 F3; D-SCENE-NOT-CURRENT).

use super::rv101_probes::{all, diags_files};

const LEVEL: &str = "scene Level {\n  score: u8 = 0\n  wait 1\n}\n";

/// rv107 F3's probe, copied from rv107_probes.rs.
#[test]
fn f3_a_stored_templates_hole_shown_in_another_scene_is_judged() {
    let src = "scene Level {\n  score: u8 = 0\n  wait 1\n}\nscene Title {\n  text MSG at (0, 0)\n  wait 1\n  goto Level\n}\nstart Title\nlet MSG: text = \"SCORE {Level.score}\"\n";
    let got = all(src);
    assert!(
        got.iter().any(|d| d.contains("D-SCENE-NOT-CURRENT")),
        "{got:#?}"
    );
}

#[test]
fn the_show_in_another_scene_is_refused_there_with_the_hole_labeled() {
    let src = format!(
        "{LEVEL}scene Title {{\n  text MSG at (0, 0)\n  wait 1\n  goto Level\n}}\nstart Title\nlet MSG: text = \"SCORE {{Level.score}}\"\n"
    );
    let d = diags_files(&[("t.ldh", &src)]);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!((d[0].primary.line, d[0].primary.col), (6, 8));
    assert_eq!(
        d[0].message,
        "Title names Level.score, which exists only while Level is current"
    );
    assert_eq!(d[0].secondary.len(), 1, "{d:#?}");
    assert_eq!(
        (d[0].secondary[0].span.line, d[0].secondary[0].span.col),
        (11, 25)
    );
    assert_eq!(d[0].secondary[0].message, "let MSG names Level.score");
}

/// Shown in its own scene, or by a proc only that scene calls, it is
/// clean, as the hole written there would be.
#[test]
fn the_show_in_the_fields_own_scene_is_clean() {
    let src = "scene Level {\n  score: u8 = 0\n  text MSG at (0, 0)\n  show()\n  wait 1\n}\nproc show() {\n  text MSG2 at (0, 1)\n}\nstart Level\nlet MSG: text = \"SCORE {Level.score}\"\nvar MSG2: text = \"S {Level.score}\"\n";
    assert_eq!(all(src), Vec::<String>::new());
}

/// A proc the other scene calls that shows it is judged at that call.
#[test]
fn a_proc_showing_it_is_judged_at_its_callers_call() {
    let src = format!(
        "{LEVEL}proc show() {{\n  text MSG at (0, 1)\n}}\nscene Title {{\n  show()\n  wait 1\n  goto Level\n}}\nstart Title\nvar MSG: text = \"SCORE {{Level.score}}\"\n"
    );
    let got = all(&src);
    assert_eq!(
        got,
        [
            "t.ldh:9:3 D-SCENE-NOT-CURRENT: Title names Level.score, which exists only while Level is current"
        ]
    );
}

/// A template copied into another top-level one is shown where that one
/// is, and the copy at power-on reads nothing.
#[test]
fn a_copy_in_a_top_level_initializer_is_judged_where_the_copy_is_shown() {
    let src = format!(
        "{LEVEL}var COPY: text = MSG\nscene Title {{\n  text COPY at (0, 0)\n  wait 1\n  goto Level\n}}\nstart Title\nlet MSG: text = \"SCORE {{Level.score}}\"\n"
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("t.ldh:7:8 D-SCENE-NOT-CURRENT: Title names Level.score"),
        "{got:#?}"
    );
}

/// A table row's template, read through the row's label or by index.
#[test]
fn a_table_rows_template_is_judged_where_it_is_read() {
    let rows = "record Line { t: text, n: u8 = 0 }\ntable lines: Line (t, n) {\n  A: \"S {Level.score}\" 1\n  B: \"PLAIN\" 2\n}\n";
    let shown = |stmt: &str| {
        format!(
            "{LEVEL}{rows}var i: u8 = 0\nscene Title {{\n  {stmt}\n  wait 1\n  goto Level\n}}\nstart Title\n"
        )
    };
    let got = all(&shown("text lines.A.t at (0, 0)"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("t.ldh:12:8 D-SCENE-NOT-CURRENT: Title names Level.score"),
        "{got:#?}"
    );
    assert!(
        all(&shown("text lines[i].t at (0, 0)"))
            .iter()
            .any(|d| d.contains("D-SCENE-NOT-CURRENT")),
    );
    // Row B's template holds no field.
    assert_eq!(
        all(&shown("text lines.B.t at (0, 0)")),
        Vec::<String>::new()
    );
}

/// A field default's template is shown where its construction runs; at a
/// `var`'s start it is the `var`'s stored template, judged where the `var`
/// is read.
#[test]
fn a_defaults_template_is_judged_where_it_is_shown() {
    let decls = "record Banner { t: text = \"S {Level.score}\" }\nvar b: Banner\n";
    let at_power_on =
        format!("{LEVEL}{decls}scene Title {{\n  wait 1\n  goto Level\n}}\nstart Title\n");
    assert_eq!(all(&at_power_on), Vec::<String>::new());
    let shown = format!(
        "{LEVEL}{decls}scene Title {{\n  text b.t at (0, 0)\n  wait 1\n  goto Level\n}}\nstart Title\n"
    );
    let got = all(&shown);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("t.ldh:8:8 D-SCENE-NOT-CURRENT: Title names Level.score"),
        "{got:#?}"
    );
}

/// Question 578 (a): a template a `fn` returns has its holes counted at
/// every call, a top-level initializer's included.
#[test]
fn a_fn_returned_templates_holes_still_count_at_the_call() {
    let src = format!(
        "{LEVEL}fn msg() -> text {{\n  return \"S {{Level.score}}\"\n}}\nvar m: text = msg()\nstart Level\n"
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "t.ldh:8:15 D-SCENE-NOT-CURRENT: the initializer of var m names Level.score"
        ),
        "{got:#?}"
    );
}
