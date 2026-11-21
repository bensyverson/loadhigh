//! Review rv226's probes of leaf RRtGwB (commit 72654186): the glyph-code
//! refusal `saves::check_codes` reaches programs that never save.

use crate::support::lower_text;

const ONE: &str = "game P { target: dmg, edition: 1 }
var a: text = \"\\u{10000}\"
scene S {
  text a at (0, 0)
  wait 1
  loop { yield }
}
start S
";

const TWO: &str = "game P { target: dmg, edition: 1 }
var a: text = \"\\u{10000}\"
var b: text = \"\\u{11900}\"
scene S {
  text a at (0, 0)
  text b at (0, 1)
  wait 1
  loop { yield }
}
start S
";

/// F4: `check_codes` refuses two glyphs whose *save* codes collide, in any
/// program whose game font numbers both — whether or not it saves a text.
///
/// `program.rs` runs `crate::saves::check_codes(&font[..game_len])?` for
/// every program. Two scalars 6400 apart (`sav::glyph_code`'s Private Use
/// fold) collide in a *saved text's* record, but a program that only
/// draws them writes no record, and before this leaf it lowered. The
/// check belongs where a text is saved (or beside it), not to every font.
#[test]
#[ignore = "red probe: rv226 F4 a program that only draws two colliding glyphs is refused"]
fn drawing_two_colliding_glyphs_still_lowers() {
    // The control: one of the pair lowers.
    assert!(lower_text("one", ONE).is_ok(), "one glyph lowers");
    match lower_text("two", TWO) {
        Ok(_) => {}
        Err(e) => panic!("a program that saves nothing is refused: {e}"),
    }
}

/// F1 at the lowering: the glyphs descriptor (`CopyGlyphs`) is number 1
/// only when `composite::any_wide()` holds, and a `saved` var of text
/// alone never marks a record or union, so its text leaf is wide
/// (`leaves_saved`) while descriptor 1 stays the program's first static
/// text. `saves.rs` writes `SAV_TEXT_DESC EQU 1` regardless
/// (crates/ldh-gb/src/saves.rs), so the save code reads that other
/// descriptor's place as a restored run.
#[test]
#[ignore = "red probe: rv226 F1 a saved text alone leaves descriptor 1 to a static text"]
fn a_saved_text_alone_registers_the_glyphs_descriptor() {
    use ldh_ir::lir::DescPiece;

    const ALONE: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var name: text = \"HERO\" saved
scene S {
  save(0)
  loop { yield }
}
start S
";
    // The control: a `saved` record holding text marks its record, so the
    // descriptor is registered.
    const RECORD: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record M { name: text }
var party: M[2] saved
scene S {
  save(0)
  loop { yield }
}
start S
";
    let glyphs = vec![DescPiece::CopyGlyphs { offset: 0 }];
    let record = lower_text("record", RECORD).expect("lowers");
    assert_eq!(record.text_descs[0], glyphs, "a record's text");
    let alone = lower_text("alone", ALONE).expect("lowers");
    assert_eq!(
        alone.text_descs[0], glyphs,
        "a saved text alone's glyphs descriptor is number 1, which the save code writes"
    );
}

/// F6 (low): a `saved` record whose text field has a default is refused.
///
/// A record's start image comes from `composite::start_leaves`, whose
/// field closure folds a field's default with `fold_leaves_in` — the
/// *narrow* text value (2 + the program's copies) — even under a record
/// `is_wide` marks, so the wide slot's start image is short and
/// `statics.rs ▸ starts` refuses it ("a default it cannot fold to a
/// number"). A text field default is an ordinary shape, and the refusal
/// names the fold, not the text.
#[test]
#[ignore = "red probe: rv226 F6 a saved record's text field default is refused"]
fn a_saved_records_text_default_lowers() {
    const DEFAULTED: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record M { name: text = \"NONE\", hp: u8 = 1 }
var party: M[2] saved
scene S {
  loop { yield }
}
start S
";
    match lower_text("defaulted", DEFAULTED) {
        Ok(_) => {}
        Err(e) => panic!("a saved record's text default is refused: {e}"),
    }
}

/// F7 (low): code 0 is both the blank and a real glyph.
///
/// `sav::glyph_code(Char('\0'))` is 0, and `saves.rs ▸ data` writes the
/// blank as entry 0's `dw $0000`; a font that numbers NUL writes its code
/// 0 too, and `SavTextOut`'s reverse search matches entry 0 first, so the
/// glyph restores as the blank in the same build. A `\u{0}` escape is a
/// legal glyph (`lexer.rs`, one to six hex digits).
#[test]
#[ignore = "red probe: rv226 F7 a saved NUL glyph's code 0 restores as the blank"]
fn a_saved_nul_glyph_has_a_code_of_its_own() {
    const NUL: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var n: text = \"\\u{0}A\" saved
scene S {
  save(0)
  loop { yield }
}
start S
";
    let p = lower_text("nul", NUL).expect("lowers");
    assert!(
        !p.font.contains(&'\u{0}'),
        "the build numbers NUL, whose save code 0 is the blank's"
    );
}
