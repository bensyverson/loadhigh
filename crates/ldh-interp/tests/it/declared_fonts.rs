//! Text in a declared fixed font (04 §7 ▸ Fonts in text; 09 ▸ Fonts; leaf
//! zjIUwe): `text … font NAME` draws in that font, `say` and `dialog` in
//! the message box's (`messages … font NAME`), and every other text in the
//! game font, side by side on one screen. A cell keeps the font it was
//! written in, so the framebuffer draws each glyph from its own font; a
//! `text … font` naming the game font is the game font's text. A variable
//! font is the next leaf's, so a text or box in one still stops by name.

use std::collections::BTreeMap;

use gbcli_protocol::{FontAsset, FontGlyph, GlyphOrigin};
use ldh_interp::{Art, Framebuffer, Interp, TestOutcome};

use crate::support::{check, parse_clean};
use crate::waits::{outcomes, passes};

/// A font of `keys`, each glyph 8 wide with `row` in each of its rows.
fn font(label: &str, keys: &[&str], row: u8) -> FontAsset {
    FontAsset {
        source: format!("assets/fonts/{}.yaff", label.to_lowercase()),
        label: label.to_owned(),
        fixed: true,
        glyphs: keys
            .iter()
            .map(|k| FontGlyph {
                key: (*k).to_owned(),
                width: 8,
                rows: [row; 8],
                origin: GlyphOrigin::Drawn,
            })
            .collect(),
    }
}

/// `main`, the game font, inks each glyph's left column; `talk` its
/// right, and has no `X`.
fn art() -> Art {
    Art {
        shades: Vec::new(),
        palettes: Default::default(),
        images: BTreeMap::new(),
        fonts: BTreeMap::from([
            ("main".to_owned(), font("Main", &["H", "I", "X"], 0x80)),
            (
                "talk".to_owned(),
                font("Talk", &["H", "I", "\u{25BC}"], 0x01),
            ),
        ]),
    }
}

const FONTS: &str = "game G { target: dmg, edition: 1, font: main }
font main fixed from \"assets/fonts/main.yaff\"
font talk fixed from \"assets/fonts/talk.yaff\"
";

fn frame_after(src: &str, ticks: u32) -> Framebuffer {
    let files = parse_clean("t.ldh", &format!("{FONTS}{src}"));
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    for _ in 0..ticks {
        interp.tick(&[]).unwrap_or_else(|e| panic!("{e:?}"));
    }
    interp.frame(&art())
}

/// The shades of pixel row `y` from `x`, `w` wide.
fn row(f: &Framebuffer, x: u16, y: u16, w: u16) -> Vec<u8> {
    (x..x + w).map(|x| f.shade(x, y)).collect()
}

/// Ink in column `ink` of each of two 8-pixel cells.
fn two_cells(ink: u16) -> Vec<u8> {
    (0..16u16)
        .map(|x| if x % 8 == ink { 3 } else { 0 })
        .collect()
}

#[test]
fn a_text_in_a_declared_font_draws_beside_the_game_fonts() {
    let f = frame_after(
        "scene S {
  text \"HI\" at (0, 0)
  text \"HI\" at (0, 1) font talk
  wait 99
}
start S
",
        2,
    );
    assert_eq!(row(&f, 0, 0, 16), two_cells(0), "the game font's HI");
    assert_eq!(row(&f, 0, 8, 16), two_cells(7), "talk's HI");
    assert!(f.missing_glyphs.is_empty(), "{:?}", f.missing_glyphs);
}

/// A glyph the declared font lacks draws blank and is reported missing,
/// though the game font has it.
#[test]
fn a_glyph_the_declared_font_lacks_is_missing() {
    let f = frame_after(
        "scene S {
  text \"HX\" at (0, 0) font talk
  wait 99
}
start S
",
        2,
    );
    assert_eq!(f.missing_glyphs, vec!['X']);
    assert_eq!(row(&f, 8, 0, 8), vec![0; 8]);
}

#[test]
fn a_say_in_a_boxs_declared_font_draws_in_it() {
    let f = frame_after(
        "scene S {
  messages rows 2 at row 16 font talk
  await say \"HI\" speed max
  wait 99
}
start S
",
        3,
    );
    // The box's text from column 1 of row 16, ▼ in column 19 of row 17.
    assert_eq!(row(&f, 8, 128, 16), two_cells(7), "talk's HI");
    assert_eq!(row(&f, 152, 136, 8), two_cells(7)[..8].to_vec(), "talk's ▼");
}

/// A say in a box in a declared fixed font runs as one in the game font:
/// its letters typed, ▼, and A ends it (the interpreter stopped it as
/// not built before leaf zjIUwe).
#[test]
fn a_say_and_a_dialog_in_a_declared_fixed_font_run() {
    passes(
        "font talk fixed from \"assets/fonts/talk.yaff\"
var done: u8 = 0
var picked: u8 = 9
scene S {
  messages rows 4 at row 14 font talk
  await say \"HI\"
  let c = await dialog \"KEY?\" choice [\"YES\", \"NO\"]
  match c {
    .Pick(i) => { picked = i }
    .Back => { picked = 50 }
  }
  done = 1
  wait 100
}
start S
test T \"talk\" in S {
  tick 3
  expect shown(\"HI\")
  expect shown(\"▼\")
  press a
  tick 1
  press a
  expect shown(\"KEY?\")
  expect shown(\"▶YES  NO\")
  press right
  press a
  expect done == 1
  expect picked == 1
}
",
    );
}

/// The variable font's renderer is the next leaf's (Wd6vYo): a box in one
/// still stops the run by name, while a fixed one runs.
#[test]
fn a_box_in_a_variable_font_still_stops_as_not_built() {
    let got = outcomes(
        "font talk variable from \"assets/fonts/talk.yaff\"
scene S {
  messages rows 4 at row 14 font talk
  await say \"HI\"
  wait 100
}
start S
test T \"variable\" in S {
  tick 2
}
",
    );
    match &got[0].1 {
        TestOutcome::Stopped { error, .. } => {
            assert!(format!("{error:?}").contains("variable font"), "{error:?}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_text_in_a_variable_font_stops_as_not_built() {
    let got = outcomes(
        "font talk variable from \"assets/fonts/talk.yaff\"
scene S {
  text \"HI\" at (0, 0) font talk
  wait 100
}
start S
test T \"variable\" in S {
  tick 2
}
",
    );
    match &got[0].1 {
        TestOutcome::Stopped { error, .. } => {
            assert!(format!("{error:?}").contains("variable font"), "{error:?}");
        }
        other => panic!("{other:?}"),
    }
}
