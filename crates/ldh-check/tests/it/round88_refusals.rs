//! The Eighty-eighth round's refusals at a declaration or a drawing
//! statement (leaf `DJT2NR`): a band's line past the screen (questions 426
//! and 528), an edition this ldh does not build (427), a constant text
//! outside the hardware's tile map (465), a table whose columns leave out
//! a field with no default (530), and an empty dialog choice (531).

use super::rv101_probes::{all, diags_files};

fn remedy(src: &str) -> Option<String> {
    diags_files(&[("t.ldh", src)])
        .first()
        .and_then(|d| d.remedy.clone())
}

// ---- 426 and 528: a band's line past the screen ---------------------------

fn band(lines: &str) -> String {
    format!("var sky: u8 = 0\nraster curve scroll.x {{\n  lines {lines}: sky\n}}\n")
}

#[test]
fn a_bands_end_past_the_screen_is_out_of_range() {
    let src = band("140..160");
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:14 D-LITERAL-RANGE: 160 does not fit the screen's lines (max 144) in the lines of raster curve"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("write a line from 0 to 144, the screen's")
    );
}

/// `A..B` is half-open: its first line is the screen's last at most.
#[test]
fn a_bands_first_line_at_the_screens_height_is_out_of_range() {
    assert_eq!(
        all(&band("144..150")),
        [
            "t.ldh:3:9 D-LITERAL-RANGE: 144 does not fit the screen's lines (max 143) in the lines of raster curve"
        ]
    );
}

#[test]
fn a_band_ending_at_the_screens_height_is_clean() {
    for lines in ["0..144", "143..144", "16..100"] {
        assert_eq!(all(&band(lines)), Vec::<String>::new(), "{lines}");
    }
}

/// A line past a `u8` keeps the scanline type's wording (part 12 Revision
/// 48).
#[test]
fn a_line_past_a_u8_keeps_its_wording() {
    assert_eq!(
        all(&band("16..300")),
        ["t.ldh:3:13 D-LITERAL-RANGE: 300 does not fit u8 (max 255) in the lines of raster curve"]
    );
}

// ---- 427: the manifest's edition -------------------------------------------

fn game(edition: &str) -> String {
    format!("game G {{ target: dmg, edition: {edition} }}\nscene S {{\n  wait 1\n}}\nstart S\n")
}

#[test]
fn an_edition_this_ldh_does_not_build_is_refused() {
    let src = game("2");
    assert_eq!(
        all(&src),
        ["t.ldh:1:32 D-UNKNOWN-EDITION: game G: edition 2 is not an edition this ldh builds"]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("use an edition this ldh builds: 1")
    );
}

#[test]
fn an_edition_of_a_constant_is_judged_by_its_value() {
    let src = format!("let N: u8 = 0\n{}", game("N"));
    assert_eq!(
        all(&src),
        ["t.ldh:2:32 D-UNKNOWN-EDITION: game G: edition 0 is not an edition this ldh builds"]
    );
    assert_eq!(all(&game("(1)")), Vec::<String>::new());
    assert_eq!(all(&game("1")), Vec::<String>::new());
}

/// Beside another error the refusal stays (owners.rs ▸ merge).
#[test]
fn an_unknown_edition_is_kept_beside_another_error() {
    let src = format!("{}var x: u8 = true\n", game("7"));
    let got = all(&src);
    assert!(
        got.iter().any(|d| d.contains("D-UNKNOWN-EDITION")),
        "{got:#?}"
    );
    assert!(
        got.iter().any(|d| d.contains("D-TYPE-MISMATCH")),
        "{got:#?}"
    );
}

// ---- 465: a constant text outside the hardware's tile map -----------------

fn drawn(decls: &str, stmt: &str) -> String {
    format!("{decls}scene S {{\n  {stmt}\n  wait 1\n}}\nstart S\n")
}

#[test]
fn a_texts_column_past_the_map_is_refused_at_the_column() {
    let src = drawn("", "text \"HI\" at (32, 0)");
    assert_eq!(
        all(&src),
        [
            "t.ldh:2:17 D-TEXT-OUTSIDE-MAP: column 32 is outside the dmg tile map, whose columns run from 0 to 31"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("start the text at a cell from (0, 0) to (31, 31), with room for its glyphs")
    );
}

#[test]
fn a_texts_row_past_the_map_is_refused_at_the_row() {
    assert_eq!(
        all(&drawn("let R: u8 = 40\n", "text \"HI\" at (0, R) on fixed")),
        [
            "t.ldh:3:20 D-TEXT-OUTSIDE-MAP: row 40 is outside the dmg tile map, whose rows run from 0 to 31"
        ]
    );
}

#[test]
fn a_centered_texts_row_past_the_map_is_refused() {
    assert_eq!(
        all(&drawn("", "center(\"PRESS A\", 127)")),
        [
            "t.ldh:2:21 D-TEXT-OUTSIDE-MAP: row 127 is outside the dmg tile map, whose rows run from 0 to 31"
        ]
    );
}

#[test]
fn a_literal_running_past_the_maps_last_cell_is_refused_at_the_text() {
    assert_eq!(
        all(&drawn("", "text \"ABC\" at (30, 31)")),
        [
            "t.ldh:2:8 D-TEXT-OUTSIDE-MAP: a text of 3 glyphs from cell (30, 31) runs outside the dmg tile map, whose last cell is (31, 31)"
        ]
    );
}

/// A template of known width: each hole a width no value of its type
/// passes.
#[test]
fn a_template_of_known_width_running_past_the_last_cell_is_refused() {
    let got = all(&drawn("var n: u8 = 0\n", "text \"{n:3}\" at (30, 31)"));
    assert_eq!(
        got,
        [
            "t.ldh:3:8 D-TEXT-OUTSIDE-MAP: a text of 3 glyphs from cell (30, 31) runs outside the dmg tile map, whose last cell is (31, 31)"
        ]
    );
}

#[test]
fn a_centered_literal_wider_than_the_last_row_is_refused() {
    let wide = "A".repeat(33);
    let got = all(&drawn("", &format!("center(\"{wide}\", 31)")));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].contains("D-TEXT-OUTSIDE-MAP: a text of 33 glyphs from cell (0, 31)"),
        "{got:#?}"
    );
}

/// Rows past the screen stay legal (the camera can show them), a text that
/// ends on the last cell fits, and a width or a cell not known until the
/// run is the interpreter's debug check.
#[test]
fn texts_the_map_holds_or_that_are_not_constant_are_clean() {
    let decls = "var n: u8 = 0\nvar c: u8 = 40\nvar t: text = \"LONG\"\n";
    for stmt in [
        "text \"HI\" at (0, 20)",
        "text \"AB\" at (30, 31)",
        "text \"HI\" at (c, 0)",
        "text \"{n}\" at (31, 31)",
        "text \"{n:2}\" at (30, 31)",
        "text t at (31, 31)",
        "center(\"PRESS A\", 31)",
        "center(t, c)",
    ] {
        assert_eq!(all(&drawn(decls, stmt)), Vec::<String>::new(), "{stmt}");
    }
}

/// A `u16` hole's width 3 is a minimum, not its width.
#[test]
fn a_width_a_value_may_pass_is_no_known_width() {
    let got = all(&drawn("var n: u16 = 0\n", "text \"{n:3}\" at (29, 31)"));
    assert_eq!(got, Vec::<String>::new());
}

/// A fixed-point hole shows at most `-127.996` (8 glyphs) for an `fx` and
/// `-32767.996` (10) for a `px` (question 789), so a width that wide is
/// its width, and one narrower, or `.N`, which pads nothing, is not.
#[test]
fn a_fixed_point_holes_width_is_known_from_its_widest_decimal() {
    let refused = |w: u32| {
        format!(
            "t.ldh:4:8 D-TEXT-OUTSIDE-MAP: a text of {w} glyphs from cell (30, 31) runs outside the dmg tile map, whose last cell is (31, 31)"
        )
    };
    let decls = "var x: fx = 0\nvar p: px = 0\n";
    for (stmt, want) in [
        ("text \"{x:8}\" at (30, 31)", vec![refused(8)]),
        ("text \"{x:08}\" at (30, 31)", vec![refused(8)]),
        ("text \"{p:10}\" at (30, 31)", vec![refused(10)]),
        ("text \"{x:7}\" at (30, 31)", vec![]),
        ("text \"{p:9}\" at (30, 31)", vec![]),
        ("text \"{x:.1}\" at (30, 31)", vec![]),
    ] {
        assert_eq!(all(&drawn(decls, stmt)), want, "{stmt}");
    }
}

// ---- 530: a table whose columns leave out a field with no default ----------

#[test]
fn a_table_leaving_out_a_field_with_no_default_is_an_arg_count() {
    let src = "record R { a: u8, c: u8, d: u8 = 2 }\ntable tb: R (a) {\n  X: 1\n}\n";
    assert_eq!(
        all(src),
        [
            "t.ldh:2:14 D-ARG-COUNT: table tb: nothing is passed for c: u8, declared without a default"
        ]
    );
    assert_eq!(
        remedy(src).as_deref(),
        Some("add a column for c, or declare it with a default in record R")
    );
}

#[test]
fn a_table_naming_every_field_with_no_default_is_clean() {
    let src = "record R { a: u8, c: u8 = 0 }\ntable tb: R (a) {\n  X: 1\n}\n";
    assert_eq!(all(src), Vec::<String>::new());
}

// ---- 531: an empty dialog choice ------------------------------------------

fn dialog(choice: &str) -> String {
    format!(
        "scene S {{\n  messages rows 4 at row 14\n  let c = await dialog \"Key?\" choice {choice}\n  wait 1\n}}\nstart S\n"
    )
}

#[test]
fn an_empty_choice_is_refused() {
    let src = dialog("[]");
    assert_eq!(
        all(&src),
        [
            "t.ldh:3:38 D-TYPE-MISMATCH: expected a list of one text or more in argument choice of dialog, found an empty list ([])"
        ]
    );
    assert_eq!(
        remedy(&src).as_deref(),
        Some("write one option or more, as choice [\"YES\", \"NO\"]")
    );
}

/// A rule whose bounds meet, or are reversed (review rv103's note), is a
/// list of no texts too.
#[test]
fn an_empty_rule_is_an_empty_choice() {
    for (decls, choice) in [
        ("", "[for i in 0..0: \"A\"]"),
        ("let N: u8 = 5\n", "[for i in N..1: \"A\"]"),
        ("let N: u8 = 3\n", "[for i in N..N: \"A\"]"),
    ] {
        let got = all(&format!("{decls}{}", dialog(choice)));
        assert_eq!(got.len(), 1, "{choice}: {got:#?}");
        assert!(got[0].contains("found an empty list"), "{choice}: {got:#?}");
    }
}

#[test]
fn a_choice_of_one_text_is_clean() {
    assert_eq!(all(&dialog("[\"A\"]")), Vec::<String>::new());
}
