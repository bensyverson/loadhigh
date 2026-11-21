//! Leaf Wd6vYo: a `say` in a message box declared in a variable font
//! lowers to a site the ROM types into owned tiles (ldh-lower
//! var_says.rs), placed right after the glyphs; what is not built is
//! refused by name. Lowered with no art, as the build first lowers, every
//! glyph is 0 px wide (the build lowers again with the font's glyphs).

use ldh_ir::lir::{OwnedTiles, TextWaitRun};
use ldh_lower::LowerError;

use crate::support::lower_text;

fn game(say: &str) -> String {
    format!(
        "game V {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
scene S {{
  messages rows 2 at row 16 font talk
  {say}
  text \"OK\" at (0, 0) on bg
  loop {{ yield }}
}}
start S
"
    )
}

#[test]
fn a_say_in_a_variable_font_lowers_to_owned_tiles_after_the_glyphs() {
    let p = lower_text("vs", &game("await say \"HI HI\" speed 3")).expect("lowers");
    let TextWaitRun::VarSay(s) = &p.text_waits[0].run else {
        panic!("a say in a variable font: {:?}", p.text_waits[0].run);
    };
    assert_eq!(s.every, 3);
    assert_eq!(s.rows, vec![0x9C00, 0x9C20]);
    // H, I and the space typed in order: glyph indexes from 1; ▼ next.
    assert_eq!(s.pages, vec![vec![vec![1, 2, 3, 1, 2]]]);
    assert_eq!(s.more, 4);
    assert_eq!(p.var_fonts.len(), 1);
    assert_eq!(p.var_fonts[0].name, "talk");
    // The game font's O and K are glyphs 1 and 2; the box's 40 tiles
    // follow.
    assert_eq!(p.font.len(), 2);
    assert_eq!(p.owned, Some(OwnedTiles { first: 3, len: 40 }));
}

#[test]
fn a_program_with_no_variable_font_owns_no_tiles() {
    let p = lower_text(
        "vs-fixed",
        "game V { target: dmg, edition: 1 }
scene S {
  messages rows 2 at row 16
  await say \"HI\"
  loop { yield }
}
start S
",
    )
    .expect("lowers");
    assert_eq!(p.owned, None);
    assert!(p.var_fonts.is_empty());
}

fn refused(say: &str, why: &str) {
    match lower_text("vs-no", &game(say)) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

#[test]
fn a_dialogs_choice_in_a_variable_font_is_refused_by_name() {
    refused(
        "let c = await dialog \"GO?\" choice [\"YES\", \"NO\"]",
        "a dialog's choice in a message box in a variable font",
    );
    // A dialog with no choice types as a say does.
    assert!(lower_text("vs-dialog", &game("await dialog \"GO\"")).is_ok());
}

#[test]
fn a_say_with_a_hole_in_a_variable_font_is_refused_by_name() {
    refused(
        "await say \"HI {ticks}\"",
        "a say in a variable font of a template with holes",
    );
}

/// A host handing art with a glyph past one tile: the wrap would use its
/// width and the ROM's table clamps it, so the lowering refuses it by name.
#[test]
fn a_glyph_wider_than_a_tile_in_a_say_is_refused_by_name() {
    use ldh_ir::lir::{FontArt, FontArtGlyph};
    let glyph = |key: &str, width: u8| FontArtGlyph {
        key: key.to_owned(),
        width,
        rows: [0xFF; 8],
    };
    let source = game("await say \"HI\"");
    let parses = vec![ldh_syntax::check("vs-wide.ldh", &source)];
    let checked = ldh_check::check(&parses);
    let lowered = |h: u8| {
        let art = FontArt {
            name: "talk".to_owned(),
            glyphs: vec![glyph("H", h), glyph("I", 3)],
        };
        ldh_lower::lower_with_fonts(&checked, &[], &[], &[], &[art])
    };
    assert!(lowered(8).is_ok());
    match lowered(9) {
        Err(LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("wider than 8 px"), "{what}");
        }
        other => panic!("not refused: {other:?}"),
    }
}
