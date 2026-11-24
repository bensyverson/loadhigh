//! Leaf khJXue: a menu whose `disabled` items are computed when it opens
//! (04 §9; ldh-interp menu.rs ▸ menu_run reads each `disabled` expression
//! at the `await`). The step lays a menu out at compile time
//! (text_menus.rs), so each value a computed item can take is a site of
//! its own, an item's index or past the items (which disables nothing,
//! as the RPG's `disabled [if potions == 0 { 2 } else { 4 }]` relies on),
//! picked at the `await` as a run-time `start` is (menu_starts.rs). Names
//! carry the `md-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::must_agree;
use crate::text_waits::{box_series, input};

const GAP: u32 = 8;

/// The RPG's form: ITEM is disabled while there are no potions, and
/// picking ITEM uses one, FIGHT finds one; Down and Up move across the
/// disabled item, `wrap` past the ends, and B backs out.
const POTIONS: &str = r#"game MdPotions { target: dmg, edition: 1 }
var potions: u8 = 1
var picked: u16 = 0
var backs: u8 = 0
scene S {
  messages rows 4 at row 13
  wait 1
  loop {
    let c = await menu ["FIGHT", "MAGIC", "ITEM", "RUN"] at (1, 13) wrap disabled [if potions == 0 { 2 } else { 4 }]
    match c {
      .Pick(i) => {
        picked = picked *% 5 +% i as u16
        if i == 2 { potions -= 1 }
        if i == 0 { potions += 1 }
      }
      .Back => { backs += 1 }
    }
  }
}
start S
"#;

const KEYS: [&[&str]; 14] = [
    &["down"],
    &["down"],
    &["a"],
    &["down"],
    &["down"],
    &["a"],
    &["up"],
    &["up"],
    &["a"],
    &["b"],
    &["up"],
    &["a"],
    &["down"],
    &["a"],
];

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_menu_with_a_computed_disabled_item_agrees() {
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(KEYS).collect();
    must_agree("md-potions", POTIONS, &input(16 * GAP, &keys));
    let at: Vec<u32> = (1..=14).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("md-potions-cells", POTIONS, &keys, &at, 13) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// Two computed items beside a constant one (16 sites): the first cursor
/// skips each disabled item the values name, and a value past the items,
/// or the same item twice, disables nothing more.
const TWO: &str = r#"game MdTwo { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 3
var picked: u16 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let c = await menu ["ONE", "TWO", "SIX"] disabled [a, 1, b]
    match c {
      .Pick(i) => { picked = picked *% 3 +% i as u16 }
      .Back => {}
    }
    a = (a + 1) % 4
    b = (b + 2) % 4
  }
}
start S
"#;

const TWO_KEYS: [&[&str]; 10] = [
    &["a"],
    &["down"],
    &["a"],
    &["up"],
    &["a"],
    &["a"],
    &["down"],
    &["a"],
    &["b"],
    &["a"],
];

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_menu_with_two_computed_disabled_items_agrees() {
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(TWO_KEYS).collect();
    must_agree("md-two", TWO, &input(12 * GAP, &keys));
}

/// A computed item with a run-time `start`, a site per pair: a start on
/// the disabled item moves on to the next enabled one.
const STARTED: &str = r#"game MdStarted { target: dmg, edition: 1 }
var s: u8 = 0
var d: u8 = 0
var picked: u16 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let c = await menu ["ONE", "TWO", "SIX"] start s disabled [d]
    match c {
      .Pick(i) => { picked = picked *% 3 +% i as u16 }
      .Back => {}
    }
    s = (s + 1) % 3
    d = (d + 3) % 4
  }
}
start S
"#;

#[test]
fn a_menu_with_a_computed_disabled_item_and_a_start_agrees() {
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(TWO_KEYS).collect();
    must_agree("md-started", STARTED, &input(12 * GAP, &keys));
}
