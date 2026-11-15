//! Review rv104: probes of 4c505122 (the Eighty-eighth round's checker
//! refusals) and b25464f7 (D-EXCLUSIVITY's read half only through a
//! write through the parameter). Each test here is red: it states what
//! the rulings want and fails on the code as reviewed.

use super::rv101_probes::all;

fn drawn(decls: &str, stmt: &str) -> String {
    format!("{decls}scene S {{\n  {stmt}\n  wait 1\n}}\nstart S\n")
}

/// F1: D-TEXT-OUTSIDE-MAP counts a text's source characters, so an escape
/// (`\"`, `\u{7B}`, `\}`; 02 ▸ Literals: each is one character) counts as
/// two to eight glyphs, and a text that ends on the map's last cell is
/// refused. text_bounds.rs ▸ glyph_width counts `TKind::Text` and
/// `TemplatePart::Text`, which hold the string as written
/// (literal.rs ▸ unquoted; desugar/expr.rs).
#[test]
fn f1_an_escaped_character_is_one_glyph() {
    let decls = "var n: u8 = 0\n";
    for stmt in [
        // 8 glyphs, `SAY "HI"`, from (24, 31): its last on (31, 31).
        "text \"SAY \\\"HI\\\"\" at (24, 31)",
        // 2 glyphs from (30, 31).
        "text \"\\u{7B}\\u{7B}\" at (30, 31)",
        // 4 glyphs from (28, 31).
        "text \"{n:3}\\}\" at (28, 31)",
    ] {
        assert_eq!(all(&drawn(decls, stmt)), Vec::<String>::new(), "{stmt}");
    }
}

/// F2: a stored template's holes are read where it is shown (rulings ▸
/// Forty-third round 9; const_let.rs does not search them for that
/// reason), not when the top-level initializer runs at power-on, so a
/// `let` or `var` holding a template that names a scene's field, shown in
/// that scene, is not D-SCENE-NOT-CURRENT. 4c505122 made each top-level
/// initializer a caller in scene_current_calls.rs, whose steps reach into
/// template holes.
#[test]
fn f2_a_template_hole_in_a_top_level_initializer_is_read_where_shown() {
    for (word, name) in [("let", "MSG"), ("var", "msg")] {
        let src = format!(
            "scene Level {{\n  score: u8 = 0\n  text {name} at (0, 0)\n  wait 1\n}}\nstart Level\n{word} {name}: text = \"SCORE {{Level.score}}\"\n"
        );
        assert_eq!(all(&src), Vec::<String>::new(), "{word}");
    }
}

/// F3: a top-level `let` whose initializer calls a `fn` that names a
/// scene's field gets two errors at one span, D-LET-NOT-CONSTANT (which
/// already follows the fn's reads) and the new D-SCENE-NOT-CURRENT; the
/// same `let` naming the field directly gets one.
#[test]
fn f3_a_let_calling_a_fn_that_names_a_scene_field_is_one_error() {
    let src = "scene Level {\n  won: bool = false\n  wait 1\n}\nstart Level\nfn seen() -> bool {\n  return Level.won\n}\nlet K: bool = seen()\n";
    let got = all(src);
    assert_eq!(got.len(), 1, "{got:#?}");
}
