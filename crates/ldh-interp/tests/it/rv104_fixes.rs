//! Review rv104 F1's interpreter half: a text's escapes are read before it
//! is drawn (02 ▸ Literals; 09 ▸ Fonts: a string's length counts glyphs),
//! so `text`, `center`, `say` and `shown` draw and count the characters
//! the escapes stand for, never the backslash sequences as written.

use ldh_interp::{RunError, TraceShape};

use crate::support::{input, parse_clean, run, run_shaped};
use crate::waits::passes;

/// `text` draws the escaped characters: `A`, `B` from `\u{42}`, and a
/// quote, not the eight characters written.
#[test]
fn text_draws_what_its_escapes_stand_for() {
    passes(
        "scene S {\n  text \"A\\u{42}\\\"\" at (0, 0)\n  wait 9\n}\nstart S\n\
test T \"escapes\" in S {\n  tick 1\n  expect shown(\"AB\")\n  expect !shown(\"u\")\n}\n",
    );
}

/// A template's text between holes is read the same way.
#[test]
fn a_template_draws_what_its_escapes_stand_for() {
    passes(
        "var n: u8 = 7\nscene S {\n  text \"\\{ {n} \\u{7D}\" at (0, 0)\n  wait 9\n}\nstart S\n\
test T \"escapes\" in S {\n  tick 1\n  expect shown(\"{ 7 }\")\n  expect !shown(\"u\")\n}\n",
    );
}

/// `say` types the escaped character as one letter.
#[test]
fn say_types_an_escape_as_one_letter() {
    passes(
        "scene S {\n  messages rows 4 at row 14\n  await say \"\\u{48}I\"\n  wait 100\n}\nstart S\n\
test T \"say\" in S {\n  tick 3\n  expect shown(\"HI\")\n}\n",
    );
}

/// `center` counts glyphs: 32 escaped quotes are as wide as the map, from
/// column 0 of the last row, so they end on its last cell; counted as
/// written they would be 64 and stop the run.
#[test]
fn center_counts_an_escape_as_one_glyph() {
    let quotes = "\\\"".repeat(32);
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\nvar r: u8 = 31\nscene S {{\n  center(\"{quotes}\", r)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let got = run(&files, &input(3, &[])).map(|_| ());
    assert!(got.is_ok(), "{got:?}");
}

/// A named glyph has no character for the interpreter's cells yet, so a
/// text holding one is not drawn, rather than drawn as `\g{heart}`; as
/// with every text the renderer cannot render yet, only a run whose
/// record carries `display` stops (draw.rs ▸ text_glyphs).
#[test]
fn a_named_glyph_is_not_drawn_as_its_escape() {
    passes(
        "scene S {\n  text \"\\g{heart}\" at (0, 0)\n  wait 9\n}\nstart S\n\
test T \"named\" in S {\n  tick 1\n  expect !shown(\"g\")\n}\n",
    );
    let src = "game T { target: dmg, edition: 1 }\nscene S {\n  text \"\\g{heart}\" at (0, 0)\n  wait 9\n}\nstart S\n";
    let files = parse_clean("t.ldh", src);
    let shape = TraceShape {
        display: true,
        ..TraceShape::default()
    };
    let got = run_shaped(&files, &input(2, &[]), shape);
    assert!(
        matches!(&got, Err(RunError::Unsupported(u)) if format!("{u:?}").contains("named glyph")),
        "{got:?}"
    );
}
