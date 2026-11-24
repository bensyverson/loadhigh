//! Leaf waxMPr: a text value that is not a literal or a template — a
//! table row's `text` cell, read directly or through a row `let`, a
//! `var`'s, a parameter's, a call's — as a field of a record built where
//! the record is wide (a `saved` var holds one, question 996 (a)), the
//! RPG's `member_from` (rpg.ldh:142). The value is copied as any value
//! (04 ▸ A stored text): a template's place holes stay places. A trace
//! carries no text, so the box's cells and the batteries are compared
//! too. Names carry the `wr-` prefix: must_agree's work folder is shared
//! by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::rv165_probes::batteries;
use crate::text_waits::box_series;

const WIDE: &str = r#"game WrWide { target: dmg, edition: 1, sram: 8192 }
record Growth { name: text, hp: u8 }
table classes: Growth (name, hp) {
  HERO: "HERO" 30
  MAGE: "MAGE" 20
}
record Member { name: text, kind: classes.Row, hp: u8 }
var party: Member[4] saved
var who: text = ""
var r: classes.Row = classes.MAGE
var n: u8 = 1
fn member_from(k: classes.Row) -> Member {
  let c = classes[k]
  return Member(name: c.name, kind: k, hp: c.hp)
}
fn named(t: text, k: classes.Row) -> Member {
  return Member(name: t, kind: k, hp: 1)
}
fn tag() -> text {
  return "TAG"
}
scene S {
  messages rows 4 at row 14
  party[0] = member_from(classes.HERO)
  party[1] = Member(name: classes[r].name, kind: r, hp: 2)
  who = "ZED {n}"
  party[2] = named(who, r)
  party[3] = Member(name: tag(), kind: r, hp: 3)
  who = "GONE"
  save(0)
  loop {
    race { await say party[0].name } with { wait 20 }
    race { await say party[1].name } with { wait 20 }
    race { await say party[2].name } with { wait 20 }
    race { await say party[3].name } with { wait 20 }
    n += 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_texts_stored_as_values_into_a_wide_record_agree() {
    must_agree("wr-wide", WIDE, &ticks(200));
    let at: Vec<u32> = (1..=9).map(|k| k * 21).collect();
    if let Some(d) = box_series("wr-wide-cells", WIDE, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A row's text into a `var`, an array element and a record's field,
/// narrow, and into a `saved` var and a `saved` record element's field
/// (wide), at a row read when the statement runs: built before leaf
/// waxMPr through the place's own copy (parts.rs ▸ assign_parts), so this
/// guards what the leaf did not change. `tag` stores a template with a
/// hole, as the RPG does, since without one a `say` of a saved text is
/// refused (stored_says.rs ▸ the compile-time wrap meets the restore's
/// glyphs descriptor).
const PLACES: &str = r#"game WrPlaces { target: dmg, edition: 1, sram: 8192 }
record Growth { name: text, hp: u8 }
table classes: Growth (name, hp) {
  HERO: "HERO" 30
  MAGE: "MAGE" 20
}
record Pal { name: text, hp: u8 }
var who: text = ""
var names: text[2]
var m: Pal
var best: text = "" saved
record Keep { name: text, hp: u8 }
var kept: Keep[2] saved
var r: classes.Row = classes.HERO
var j: u8 = 0
var tag: text = ""
scene S {
  messages rows 4 at row 14
  loop {
    let c = classes[r]
    who = c.name
    names[j] = classes[r].name
    m = Pal(name: c.name, hp: c.hp)
    best = classes[r].name
    kept[j].name = c.name
    tag = "R{j}"
    race { await say who } with { wait 20 }
    race { await say names[j] } with { wait 20 }
    race { await say m.name } with { wait 20 }
    race { await say best } with { wait 20 }
    race { await say kept[j].name } with { wait 20 }
    race { await say tag } with { wait 20 }
    if r == classes.HERO { r = classes.MAGE } else { r = classes.HERO }
    j = 1 - j
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_row_s_text_into_narrow_and_saved_places_agrees() {
    must_agree("wr-places", PLACES, &ticks(280));
    let at: Vec<u32> = (1..=13).map(|k| k * 21).collect();
    if let Some(d) = box_series("wr-places-cells", PLACES, &[], &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

#[test]
fn texts_stored_as_values_into_a_wide_record_save_alike() {
    let Some((interp, rom)) = batteries("wr-wide-sav", WIDE, &ticks(6)) else {
        eprintln!("skipped: no gbcli or RGBDS");
        return;
    };
    assert_eq!(interp, rom);
}
