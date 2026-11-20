//! Leaf wSNmon refused a `saved` var by name, since a `saved` var lowered
//! as an ordinary one would start fresh on the ROM where the
//! interpreter's `restore` brings it back. Leaf YIZDr7 builds the save
//! record (05 ▸ Save/SRAM, Revision 690; ldh-lower saves.rs): a `saved`
//! var stays in WRAM and the record lists its tag, address and bytes. A
//! `saved` var whose type the record cannot hold yet (a text, a union) is
//! refused by name at its line, never saved as something else.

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

#[test]
fn a_saved_text_is_refused_by_name_at_its_line() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
var best: u8 = 0 saved
var name: text = \"AB\" saved
scene S {
  loop { yield }
}
start S
";
    refused_at("text", text, "a `saved` var holding text", "3");
}

/// The refusal reaches a text inside a record and an array.
#[test]
fn a_saved_record_holding_text_is_refused() {
    let text = "game P { target: dmg, edition: 1, sram: 8192 }
record M { name: text, hp: u8 = 1 }
var party: M[2] saved
scene S {
  loop { yield }
}
start S
";
    refused_at("party", text, "a `saved` var holding text", "3");
}

/// A saved union lowers as its layout's bytes (leaf deEv0H, Revision 751;
/// crates/ldh-oracle/tests/it/saves.rs; this refused every saved union
/// before), so the refusal now reaches only a text in a payload.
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
    refused_at("union", text, "a `saved` var holding text", "3");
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
