//! Stored texts shown within stored texts (rulings ▸ Hundred-seventeenth
//! round 3; review rv185 F1): 8 levels is the language's limit, as 128
//! glyphs is, the ROM's TEXT_DEPTH (ldh-gb textstore.asm), so a text shown
//! more than 8 deep stops the run with the debug check `text_too_deep`.
//! The outermost stored text shown is the first level, and each text place
//! a hole of it names, read when shown, one more.

use ldh_interp::{DebugCheck, RunError};

use crate::support::{input, parse_clean, run_shaped};

/// `depth` stored texts, `t1` holding `AB{n}` and each `tk` a letter and
/// `{t(k-1)}`, then the scene running `show` (which may name `t{depth}`
/// as `TOP`), with a message box when it says.
fn nested(depth: usize, show: &str) -> String {
    let mut vars = String::from("var n: u8 = 7\nvar t1: text = \"AB{n}\"\n");
    for k in 2..=depth {
        vars += &format!("var t{k}: text = \"C{{t{}}}\"\n", k - 1);
    }
    let boxed = if show.contains("say") {
        "  messages rows 4 at row 14\n"
    } else {
        ""
    };
    let show = show.replace("TOP", &format!("t{depth}"));
    format!(
        "game G {{ target: dmg, edition: 1 }}\n{vars}scene S {{\n{boxed}  wait 1\n  {show}\n  wait 100\n}}\nstart S\n"
    )
}

/// The debug check that stopped `src` in its first 3 ticks, if any.
fn stop(src: &str) -> Option<DebugCheck> {
    let files = parse_clean("t.ldh", src);
    run_shaped(&files, &input(3, &[]), ldh_interp::TraceShape::default())
        .err()
        .as_ref()
        .and_then(RunError::debug_check)
        .cloned()
}

const DEEP: DebugCheck = DebugCheck::TextTooDeep { limit: 8 };

#[test]
fn eight_nested_texts_in_a_template_are_shown() {
    assert_eq!(stop(&nested(8, "text \"{TOP}\" at (0, 0)")), None);
}

#[test]
fn nine_nested_texts_in_a_template_stop() {
    assert_eq!(stop(&nested(9, "text \"{TOP}\" at (0, 0)")), Some(DEEP));
}

#[test]
fn eight_nested_texts_shown_by_name_are_shown() {
    assert_eq!(stop(&nested(8, "text TOP at (0, 0)")), None);
}

#[test]
fn nine_nested_texts_shown_by_name_stop() {
    assert_eq!(stop(&nested(9, "text TOP at (0, 0)")), Some(DEEP));
}

#[test]
fn nine_nested_texts_centered_stop() {
    assert_eq!(stop(&nested(9, "center(TOP, 2)")), Some(DEEP));
}

#[test]
fn nine_nested_texts_in_a_say_stop() {
    assert_eq!(stop(&nested(9, "await say TOP")), Some(DEEP));
}

#[test]
fn eight_nested_texts_in_a_say_are_shown() {
    assert_eq!(stop(&nested(8, "await say TOP")), None);
}

/// The debug check's name and wording, as `ldh run` and `--json` give them.
#[test]
fn the_check_is_named_text_too_deep() {
    assert_eq!(DEEP.name(), "text_too_deep");
    assert_eq!(
        DEEP.to_string(),
        "a stored text is shown within stored texts more than 8 deep, past the 8 levels a shown text may nest"
    );
}
