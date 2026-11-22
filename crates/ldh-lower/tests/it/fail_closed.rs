//! Leaf wSNmon refused a `saved` var by name, since a `saved` var lowered
//! as an ordinary one would start fresh on the ROM where the
//! interpreter's `restore` brings it back. Leaf YIZDr7 builds the save
//! record (05 ▸ Save/SRAM, Revision 690; ldh-lower saves.rs): a `saved`
//! var stays in WRAM and the record lists its tag, address and bytes.
//! A `saved` text is built too (question 996 (a)): a text's place holds
//! its glyphs whole (a descriptor, a count and 128 glyph numbers) and its
//! record is their codes (ldh-ir sav.rs ▸ `glyph_code`). A `saved` var
//! whose type the record still cannot hold — a union whose variant holds
//! text, an array of text — is refused by name at its line, never saved
//! as something else.

use ldh_ir::lir;
use ldh_ir::sav;
use ldh_lower::LowerError;

use crate::support::lower_text;

const SAVED: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var hi: u8 = 0
var best: u8 = 0 saved
record R { a: u8 = 1, b: i16 = 2 }
var r: R = R() saved
scene S {
  every frame { hi +%= 1 }
  loop { yield }
}
start S
";

#[test]
fn saved_vars_make_the_save_record_in_declaration_order() {
    let p = lower_text("saved", SAVED).expect("lowers");
    let s = p.saves.expect("a save record");
    let at = |name: &str| p.vars.iter().find(|f| f.name == name).unwrap().offset;
    assert_eq!(s.vars.len(), 2);
    assert_eq!(s.vars[0].tag, sav::tag("best", "u8"));
    assert_eq!(s.vars[0].address, at("best"));
    assert_eq!(s.vars[0].bytes, 1);
    assert_eq!(s.vars[1].tag, sav::tag("r", "R{a:u8,b:i16}"));
    assert_eq!(s.vars[1].address, at("r.a"));
    assert_eq!(s.vars[1].bytes, 3);
    assert_eq!(s.layout(), sav::Layout::new(8192, &[1, 3]).unwrap());
}

/// A program with no save RAM has no save record.
#[test]
fn no_save_ram_no_save_record() {
    let text = "game P { target: dmg, edition: 1 }\nvar hi: u8 = 0\nscene S {\n  loop { yield }\n}\nstart S\n";
    assert_eq!(lower_text("plain", text).expect("lowers").saves, None);
}

fn refused_at(name: &str, text: &str, why: &str, line: &str) {
    match lower_text(name, text) {
        Err(LowerError::Unsupported { what, at }) => {
            assert!(what.contains(why), "{what}");
            assert_eq!(at, format!("{name}.ldh:{line}"));
        }
        other => panic!("not refused: {other:?}"),
    }
}

/// Question 996 (a): a `saved` text lowers. Its record value is 257
/// bytes (a count and up to 128 two-byte scalars), its tag's type form
/// spelling the capacity, and its WRAM place holds its glyphs whole: a
/// descriptor (U16), a count (U8) and 128 glyph numbers (U8), 131 bytes.
#[test]
fn a_saved_text_lowers_with_its_257_byte_record() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
var best: u8 = 0 saved
var name: text = \"AB\" saved
scene S {
  loop { yield }
}
start S
";
    let p = lower_text("text", text).expect("lowers");
    let s = p.saves.expect("a save record");
    let at = |name: &str| p.vars.iter().find(|f| f.name == name).unwrap().offset;
    assert_eq!(s.vars.len(), 2);
    assert_eq!(s.vars[1].tag, sav::tag("name", "text128"));
    assert_eq!(s.vars[1].address, at("name"));
    assert_eq!(s.vars[1].bytes, sav::TEXT_RECORD);
    // Its WRAM place: the descriptor, the count and the glyph run, and
    // the record's segments name the text leaf alone.
    let wram = p.vars.iter().filter(|f| f.name.starts_with("name")).count();
    assert_eq!(wram, 1 + 1 + 128, "the descriptor, count and 128 glyphs");
    assert_eq!(
        s.vars[1].segs,
        vec![lir::VarSeg::Text { off: 0 }],
        "the text leaf at the place's start"
    );
}

/// The refusal reaches a text inside a record and an array: the RPG's
/// `var party: Member[2] saved`, each member's name a text leaf.
#[test]
fn a_saved_record_holding_text_lowers_with_a_text_segment_each() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
record M { name: text, hp: u8 = 1 }
var party: M[2] saved
scene S {
  loop { yield }
}
start S
";
    let p = lower_text("party", text).expect("lowers");
    let s = p.saves.expect("a save record");
    assert_eq!(s.vars.len(), 1);
    assert_eq!(s.vars[0].tag, sav::tag("party", "M{name:text128,hp:u8}[2]"));
    // Two members: each a 131-byte text leaf then its one-byte hp.
    assert_eq!(
        s.vars[0].bytes,
        2 * (usize::from(sav::TEXT_RECORD) + 1) as u16
    );
    assert_eq!(
        s.vars[0].segs,
        vec![
            lir::VarSeg::Text { off: 0 },
            lir::VarSeg::Raw { off: 131, len: 1 },
            lir::VarSeg::Text { off: 132 },
            lir::VarSeg::Raw { off: 263, len: 1 },
        ]
    );
}

/// A saved union lowers as its layout's bytes (leaf deEv0H, Revision 751),
/// but a union whose variant holds text does not: its payload area is
/// shared by every variant, so the record's byte transform would read
/// another variant's field as a glyph count (question 996's applied
/// call).
#[test]
fn a_saved_union_holding_text_is_refused_by_name() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
union U { A, B(name: text) }
var u: U = U.A saved
scene S {
  loop { yield }
}
start S
";
    refused_at(
        "union",
        text,
        "a `saved` var holding a union whose variant holds text",
        "3",
    );
}

/// An array of text is refused (question 996's applied call): each
/// element's place would hold a run, and a store of a whole array of
/// texts has no conversion for that yet — a record's text field is the
/// shape programs use, and `Member[2]` above lowers.
#[test]
fn a_saved_array_of_text_is_refused_by_name() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
var names: text[2] saved
scene S {
  loop { yield }
}
start S
";
    refused_at("array", text, "a `saved` var holding an array of text", "2");
}

/// Two glyphs whose save codes collide — two scalars past the BMP 6400
/// apart by [`sav::glyph_code`]'s formula — are refused, so no build
/// writes one code for two glyphs and restores the wrong one. A
/// program-level refusal: no one literal is at fault. The table is the
/// save code's, so the program must save (review rv230 F2: one that never
/// saves builds no table and lowers).
#[test]
fn glyphs_whose_save_codes_collide_are_refused() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
var best: u8 = 0 saved
var a: text = \"\\u{10000}\" saved
var b: text = \"\\u{11900}\" saved
scene S {
  save(0)
  loop { yield }
}
start S
";
    match lower_text("collide", text) {
        Err(LowerError::Unsupported { what, at }) => {
            assert!(
                what.contains("two glyphs the save record spells alike"),
                "{what}"
            );
            // The collision belongs to the saved set that reads the table:
            // the first `saved` var holding text names the place (review
            // rv226 F4: it used to print no file:line).
            assert_eq!(at, "collide.ldh:3", "`var a`'s line");
        }
        other => panic!("not refused: {other:?}"),
    }
}

/// A glyph whose code is the blank's own is refused in a build that saves
/// text (review rv226 F7): the table's entry 0 is the blank, so a font
/// numbering a scalar with the blank's code would restore it as a blank.
/// The blank's code is not 0 (an old record's 0 still reads as absent), so
/// the glyph is U+FFFF, whose code is the blank's sentinel [`sav::BLANK_CODE`].
#[test]
fn a_glyph_with_the_blanks_code_is_refused_where_text_is_saved() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
var name: text = \"A\\u{FFFF}\" saved
scene S {
  save(0)
  loop { yield }
}
start S
";
    match lower_text("blankcode", text) {
        Err(LowerError::Unsupported { what, at }) => {
            assert!(
                what.contains("two glyphs the save record spells alike"),
                "{what}"
            );
            assert_eq!(at, "blankcode.ldh:2");
        }
        other => panic!("not refused: {other:?}"),
    }
}

/// Two `saved` vars whose tags collide (`vgc` and `vji` as `u8`s) cannot
/// both be found in a slot: refused by the checker at the second
/// (D-SAVED-TAG-CLASH, review rv165 F3), so the lowering never builds it;
/// saves.rs's own refusal stays as a guard behind it.
#[test]
fn saved_vars_whose_tags_collide_are_refused() {
    assert_eq!(sav::tag("vgc", "u8"), sav::tag("vji", "u8"));
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
var vgc: u8 = 0 saved
var vji: u8 = 0 saved
scene S {
  loop { yield }
}
start S
";
    let parses = vec![ldh_syntax::check("tags.ldh", text)];
    let checked = ldh_check::check(&parses);
    let codes: Vec<(&str, u32)> = (checked.diagnostics.iter())
        .map(|d| (d.code.name(), d.primary.line))
        .collect();
    assert_eq!(codes, [("D-SAVED-TAG-CLASH", 3)]);
    assert!(
        ldh_lower::lower(&checked).is_err(),
        "the lowering builds it"
    );
}

/// `game { save_slots: N }` (rulings ▸ Hundred-ninth round 1): the save
/// record lays N slots, each the first bank past the header divided by N,
/// whatever the saved set.
#[test]
fn save_slots_fixes_the_slot_count_and_stride() {
    let text = SAVED.replace("sram: 8192 }", "sram: 8192, save_slots: 4 }");
    let p = lower_text("slots", &text).expect("lowers");
    let s = p.saves.expect("a save record");
    assert_eq!(s.layout(), sav::Layout::of(8192, Some(4), &[1, 3]).unwrap());
    assert_eq!(s.slots, 4);
    assert_eq!(u32::from(s.stride), (8192 - 8 - 8) / 4);
}

/// A saved map handle's record is its map's place among the maps (the
/// ROM's handle byte; review rv165 F2), and its type form names the maps.
#[test]
fn a_saved_map_handle_is_one_byte_tagged_with_the_maps() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
tiles tt (empty, wall)
map m cell 8 legend { '.': empty, '#': wall } \"\"\"
#.
\"\"\"
var cur: map = m saved
scene S {
  loop { yield }
}
start S
";
    let p = lower_text("maps", text).expect("lowers");
    let s = p.saves.expect("a save record");
    assert_eq!(s.vars[0].bytes, 1);
    assert_eq!(s.vars[0].tag, sav::tag("cur", "tt.Map(m)"));
}
