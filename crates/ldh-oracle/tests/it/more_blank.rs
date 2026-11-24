//! The A that answers a say's last page blanks its ▼ (04 §7, Revision
//! 1250), on the ROM as in the interpreter (ldh-interp say_more_blank.rs):
//! the trace's backlog and tears, and the box's cells, agree tick by tick,
//! for a `say`, a choiceless `dialog`, and a say before a menu that takes
//! fewer rows than the box has; and where the tick's share has no room for
//! the blank, which then waits.

use crate::rv114_probes::must_agree;
use crate::text_waits::{box_series, input};

/// A say, a choiceless dialog, and a say before a two-item menu, in a box
/// of four rows (the menu takes the first two, so the last page's ▼, on
/// the fourth, would stand under it).
const ENDS: &str = r#"game TwEnds { target: dmg, edition: 1 }
var step: u8 = 0
var k: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  await say "HI THERE" speed max
  step = 1
  await dialog "OK"
  step = 2
  await say "AAAA BBBB CCCC DDDD EEEE FFFF GGGG HHHH IIII" speed max
  let c = await menu ["YES", "NO"]
  step = 3
  loop {
    k += 1
    yield
  }
}
start S
"#;

const PRESSES: [(u32, &[&str]); 8] = [
    (6, &["a"]),
    (10, &["a"]),
    (14, &["a"]),
    (18, &["a"]),
    (22, &["a"]),
    (26, &["a"]),
    (30, &["a"]),
    (34, &["a"]),
];

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_says_blank_agrees_with_the_interpreters() {
    must_agree("mb-ends", ENDS, &input(44, &PRESSES));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_boxs_cells_agree_around_each_last_a() {
    let Some(d) = box_series(
        "mb-endscells",
        ENDS,
        &PRESSES,
        &[
            7, 8, 11, 12, 15, 16, 19, 20, 23, 24, 27, 28, 31, 32, 35, 36, 40,
        ],
        14,
    ) else {
        return;
    };
    assert!(d.is_empty(), "{}", d.join("\n"));
}

/// A talker whose A comes while the scene's texts hold the tick's group at
/// 157 of the share's 157 (a 128-glyph text and one of 19, each + 5): the
/// blank (1 + 5) waits, answered, for the tick the texts stop.
const STARVED: &str = r#"game TwStarved { target: dmg, edition: 1 }
var done: u8 = 0
var t: u8 = 0
actor Talker 8x8 {
  await say "HI" speed max
  done = 1
  loop { yield }
}
scene S {
  messages rows 4 at row 14
  spawn Talker(pos: (0, 0))
  loop {
    t += 1
    if t > 4 && t < 12 {
      text "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" at (0, 0) on bg
      text "BBBBBBBBBBBBBBBBBBB" at (0, 6) on bg
    }
    yield
  }
}
start S
"#;

#[test]
fn a_blank_that_waits_for_room_agrees() {
    must_agree("mb-starved", STARVED, &input(30, &[(6, &["a"])]));
}
