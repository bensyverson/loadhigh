//! Leaf 0w3hq4 (3): a menu whose `start` is known only at the `await`
//! (04 §9; ldh-interp menu.rs ▸ menu_run). The step lays a menu out at
//! compile time, its first cursor drawn in its first writes
//! (text_menus.rs), so each item the start can name is a site of its own,
//! laid out with the cursor there, and the code picks one by the start's
//! value at the `await`, as a menu's texts picked by an index are
//! (picked_waits.rs); a start past the items, which the interpreter moves
//! on from item 0, takes item 0's site. With texts picked by the language
//! too, each pair of values is a site. Names carry the `ms-` prefix:
//! must_agree's work folder is shared by name.

use crate::rv114_probes::must_agree;
use crate::text_waits::{box_series, input};

const GAP: u32 = 8;

/// The menu starts where the last pick was, and a back moves the start on
/// by one, past the items once (where it starts on item 0); the disabled
/// item appears here only as a cursor-move skip, the schedule's starts
/// never naming it, and a start that does (which agrees on both) is
/// review rv222's `rv222-dis-start`.
const STARTS: &str = r#"game MsStarts { target: dmg, edition: 1 }
var pos: u8 = 2
var picked: u16 = 0
var rounds: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let c = await menu ["ONE", "TWO", "THREE", "FOUR"] start pos disabled [1] wrap
    match c {
      .Pick(i) => {
        picked = picked *% 5 +% i as u16
        pos = i
      }
      .Back => { pos += 1 }
    }
    rounds += 1
  }
}
start S
"#;

const KEYS: [&[&str]; 10] = [
    &["a"],
    &["b"],
    &["b"],
    &["a"],
    &["down"],
    &["a"],
    &["b"],
    &["b"],
    &["up"],
    &["a"],
];

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_menu_starting_at_a_run_time_value_agrees() {
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(KEYS).collect();
    must_agree("ms-starts", STARTS, &input(12 * GAP, &keys));
    let at: Vec<u32> = (1..=10).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("ms-starts-cells", STARTS, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

/// A menu whose items the language picks and whose start a computed
/// value gives: a site per pair, the start from an expression.
const PICKED: &str = r#"game MsPicked { target: dmg, edition: 1 }
let GO = ["GO", "IKU"]
let STAY = ["STAY", "IRU"]
let OTHER = ["NIHONGO", "ENGLISH"]
var lang: u8 = 0
var last: u8 = 0
var picked: u16 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let c = await menu [GO[lang], STAY[lang], OTHER[lang]] start (last + 1) % 3
    match c {
      .Pick(2) => {
        lang = 1 - lang
        last = 2
      }
      .Pick(i) => {
        picked = picked *% 3 +% i as u16
        last = i
      }
      .Back => {}
    }
  }
}
start S
"#;

#[test]
fn a_menu_picked_by_the_language_with_a_run_time_start_agrees() {
    let keys: Vec<(u32, &[&str])> = (1..).map(|k| k * GAP).zip(KEYS).collect();
    must_agree("ms-picked", PICKED, &input(12 * GAP, &keys));
    let at: Vec<u32> = (1..=10).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("ms-picked-cells", PICKED, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
