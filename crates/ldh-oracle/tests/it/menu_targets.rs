//! Leaf FNLNGa: `await menu targets arr` (04 §9, question 596; ldh-interp
//! menu.rs ▸ targets): the items are the `name`s of `arr`'s entries whose
//! `hp` is above 0, read when the menu opens, the down ones left out, and
//! `.Pick(i)` gives the entry's index in `arr`. The names are stored texts
//! known only then, so the ROM builds the menu's descriptor in work RAM
//! at the `await` (ldh-gb targets.asm) and steps it as any menu. Names
//! carry the `mt-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::must_agree;
use crate::text_waits::{box_series, input};

const GAP: u32 = 8;

/// The RPG's foes: three entries across the box's first row, a name
/// built from a table with a hole, one down at the start and another
/// felled by a pick; Right and Left move, B backs out.
const FOES: &str = r#"game MtFoes { target: dmg, edition: 1 }
record Foe { name: text, hp: u8, atk: u8 }
var foes: Foe[3]
var picked: u16 = 0
var backs: u8 = 0
var k: u8 = 4
scene S {
  messages rows 4 at row 14
  foes[0] = Foe(name: "SLIME", hp: 3, atk: 1)
  foes[1] = Foe(name: "BAT", hp: 0, atk: 2)
  foes[2] = Foe(name: "ORC{k}", hp: 5, atk: 3)
  wait 1
  loop {
    let t = await menu targets foes axis horizontal
    match t {
      .Pick(i) => {
        picked = picked *% 5 +% i as u16
        foes[i].hp -= 1
        if foes[1].hp == 0 { foes[1].hp = 2 }
      }
      .Back => { backs += 1 }
    }
    k += 1
  }
}
start S
"#;

const FOE_KEYS: [&[&str]; 12] = [
    &["right"],
    &["a"],
    &["a"],
    &["right"],
    &["right"],
    &["a"],
    &["left"],
    &["b"],
    &["right"],
    &["a"],
    &["a"],
    &["a"],
];

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_targets_menu_across_an_array_agrees() {
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(FOE_KEYS).collect();
    must_agree("mt-foes", FOES, &input(14 * GAP, &keys));
    let at: Vec<u32> = (1..=12).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("mt-foes-cells", FOES, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// The RPG's party: down the box's rows, `wrap`, a member down and back.
const PARTY: &str = r#"game MtParty { target: dmg, edition: 1 }
record Member { name: text, hp: u8 }
var party: Member[3]
var picked: u16 = 0
scene S {
  messages rows 4 at row 14
  party[0] = Member(name: "ANNA", hp: 1)
  party[1] = Member(name: "BO", hp: 2)
  party[2] = Member(name: "CY", hp: 0)
  wait 1
  loop {
    let a = await menu targets party axis vertical wrap
    match a {
      .Pick(i) => {
        picked = picked *% 3 +% i as u16
        party[i].hp -= 1
        party[2].hp = 1 - party[2].hp
      }
      .Back => { party[0].hp = 1 }
    }
  }
}
start S
"#;

const PARTY_KEYS: [&[&str]; 10] = [
    &["down"],
    &["a"],
    &["up"],
    &["a"],
    &["down"],
    &["down"],
    &["a"],
    &["b"],
    &["up"],
    &["a"],
];

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_targets_menu_down_an_array_agrees() {
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(PARTY_KEYS).collect();
    must_agree("mt-party", PARTY, &input(12 * GAP, &keys));
    let at: Vec<u32> = (1..=10).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("mt-party-cells", PARTY, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Every entry down: nothing is drawn and only B answers, A ignored.
const NONE: &str = r#"game MtNone { target: dmg, edition: 1 }
record Member { name: text, hp: u8 }
var party: Member[2]
var backs: u8 = 0
var picks: u8 = 0
scene S {
  messages rows 4 at row 14
  party[0] = Member(name: "ANNA", hp: 0)
  party[1] = Member(name: "BO", hp: 0)
  wait 1
  loop {
    let a = await menu targets party
    match a {
      .Pick(_) => { picks += 1 }
      .Back => { backs += 1 }
    }
  }
}
start S
"#;

#[test]
fn a_targets_menu_with_no_living_entry_answers_only_b() {
    let keys: Vec<(u32, &[&str])> = (1..)
        .map(|k| k * GAP)
        .zip([&["a"][..], &["b"], &["down"], &["a"], &["b"]])
        .collect();
    must_agree("mt-none", NONE, &input(7 * GAP, &keys));
}

/// Off the box: across the background from `at`, a write an item (its
/// space after it but the last's), and down it, a write an item; the
/// cells a background read sees.
const OFF_BOX: &str = r#"game MtOff { target: dmg, edition: 1 }
record Foe { name: text, hp: u8 }
var foes: Foe[3]
var n: u8 = 7
var picked: u16 = 0
scene S {
  foes[0] = Foe(name: "AB{n}", hp: 1)
  foes[1] = Foe(name: "C", hp: 1)
  foes[2] = Foe(name: "DEF", hp: 1)
  text "ABCDEFGHIJKLMNOPQRST" at (0, 16)
  text "UVWXYZ0123456789ABCD" at (0, 17)
  wait 1
  loop {
    let t = await menu targets foes axis horizontal at (2, 3) wrap
    match t {
      .Pick(i) => {
        picked = picked *% 5 +% i as u16
        foes[i].hp = 0
        if i == 2 { foes[0].hp = 1 }
      }
      .Back => {}
    }
    let d = await menu targets foes at (4, 6)
    match d {
      .Pick(i) => { picked = picked *% 5 +% i as u16; foes[i].hp = 1 }
      .Back => {}
    }
    n += 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_targets_menus_off_the_box_agree() {
    let keys: Vec<(u32, &[&str])> = (1..)
        .map(|k| k * GAP)
        .zip([
            &["right"][..],
            &["a"],
            &["down"],
            &["a"],
            &["left"],
            &["a"],
            &["a"],
            &["right"],
            &["right"],
            &["a"],
            &["b"],
            &["a"],
        ])
        .collect();
    must_agree("mt-off", OFF_BOX, &input(14 * GAP, &keys));
    for n in [GAP + 5, 3 * GAP + 5, 6 * GAP + 5, 10 * GAP + 5] {
        if let Some(d) = crate::text_cells::cell_differences("mt-off-cells", OFF_BOX, n) {
            assert!(d.is_empty(), "after {n} ticks:\n{}", d.join("\n"));
        }
    }
}

/// The RPG's party is `saved`, so each name is a wide text place (its
/// descriptor, then 129 copy bytes, question 996 (a)), shown as any.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_targets_menu_over_a_saved_array_agrees() {
    let saved = PARTY
        .replace(
            "game MtParty { target: dmg, edition: 1 }",
            "game MtSaved { target: dmg, edition: 1, sram: 8192 }",
        )
        .replace("var party: Member[3]", "var party: Member[3] saved");
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(PARTY_KEYS).collect();
    must_agree("mt-saved", &saved, &input(12 * GAP, &keys));
    let at: Vec<u32> = (1..=10).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("mt-saved-cells", &saved, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Five entries down a four-row box, four alive at a time (04 §9: the
/// items are the living entries, a row each): a pick fells its entry and
/// raises entry 2, so the living shift between rows, and every row shows.
const BIG_PARTY: &str = r#"game MtBig { target: dmg, edition: 1 }
record Member { name: text, hp: u8 }
var party: Member[5]
var picked: u16 = 0
scene S {
  messages rows 4 at row 14
  party[0] = Member(name: "A", hp: 1)
  party[1] = Member(name: "B", hp: 1)
  party[2] = Member(name: "C", hp: 0)
  party[3] = Member(name: "D", hp: 1)
  party[4] = Member(name: "E", hp: 1)
  wait 1
  loop {
    let a = await menu targets party wrap
    match a {
      .Pick(i) => {
        picked = picked *% 7 +% i as u16
        party[i].hp = 0
        party[2].hp = 1
        if i == 2 { party[0].hp = 1 }
      }
      .Back => {}
    }
  }
}
start S
"#;

const BIG_KEYS: [&[&str]; 10] = [
    &["down"],
    &["down"],
    &["down"],
    &["a"],
    &["down"],
    &["a"],
    &["up"],
    &["a"],
    &["down"],
    &["a"],
];

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_targets_menu_over_more_entries_than_box_rows_agrees() {
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(BIG_KEYS).collect();
    must_agree("mt-big", BIG_PARTY, &input(12 * GAP, &keys));
    let at: Vec<u32> = (1..=10).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("mt-big-cells", BIG_PARTY, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
