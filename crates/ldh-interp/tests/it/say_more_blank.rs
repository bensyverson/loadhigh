//! The A that answers a say's last page blanks its ▼ (04 §7 ▸ Fonts in
//! text, Revision 1250; question 987 (b)): one cell written blank in the
//! fixed font, ▼'s tile cleared in a variable one, queued in the tick of
//! the A (or the first after it with room in the tick's share), so no
//! marker asking for a press stands once the say has ended. The page's
//! letters stay.

use ldh_ir::Button;

use crate::variable_fonts::{ROW0, box_say, frames, ink};
use crate::waits::passes;

#[test]
fn the_a_that_ends_a_say_blanks_its_more_and_leaves_the_letters() {
    passes(
        "\
var done: u8 = 0
scene S {
  messages rows 4 at row 14
  await say \"HI\"
  done = 1
  wait 100
}
start S
test T \"blank\" in S {
  tick 3
  expect shown(\"HI\")
  expect shown(\"▼\")
  press a
  expect done == 1
  expect shown(\"HI\")
  expect !shown(\"▼\")
}
",
    );
}

/// A page before the last keeps ▼ until the next page's clearing, as it
/// did; only the last page's A blanks it.
#[test]
fn an_earlier_pages_more_stands_until_the_page_turns() {
    passes(
        "\
var done: u8 = 0
scene S {
  messages rows 1 at row 14
  await say \"AAAAAAAAAAAAAAAAAA BBB\" speed max
  done = 1
  wait 100
}
start S
test T \"pages\" in S {
  tick 2
  expect shown(\"AAAAAAAAAAAAAAAAAA\")
  expect shown(\"▼\")
  press a
  expect shown(\"BBB\")
  expect !shown(\"AAAAAAAAAAAAAAAAAA\")
  expect shown(\"▼\")
  tick 1
  press a
  expect done == 1
  expect shown(\"BBB\")
  expect !shown(\"▼\")
}
",
    );
}

/// A dialog with no choice draws ▼ as a say does, and blanks it so.
#[test]
fn a_dialog_with_no_choice_blanks_its_more_too() {
    passes(
        "\
var done: u8 = 0
scene S {
  messages rows 4 at row 14
  await dialog \"OK\"
  done = 1
  wait 100
}
start S
test T \"plain\" in S {
  tick 3
  expect shown(\"▼\")
  press a
  expect done == 1
  expect shown(\"OK\")
  expect !shown(\"▼\")
}
",
    );
}

/// The menu's own rule is as it was: it blanks only the rows its items
/// take, and what stood under them, ▼, is already gone.
#[test]
fn a_menu_shorter_than_the_box_shows_no_stale_more() {
    passes(
        "\
var picked: u8 = 99
scene S {
  messages rows 4 at row 14
  await say \"AAAA BBBB CCCC DDDD EEEE FFFF GGGG HHHH IIII\" speed max
  let c = await menu [\"YES\", \"NO\"]
  match c {
    .Pick(i) => { picked = i }
    .Back => { picked = 50 }
  }
  wait 100
}
start S
test T \"menu\" in S {
  tick 2
  press a
  tick 3
  expect shown(\"▶YES\")
  expect shown(\"GGGG HHHH IIII\")
  expect !shown(\"▼\")
}
",
    );
}

/// The blank is a write in the say's share: in a tick whose group has no
/// room for it (a 128-glyph text and one of 19 queue 133 + 24 = 157 of the
/// 157 the share starts from, leaving 5 where the blank is charged 1 + 5)
/// the say waits, answered, and ends in the first tick with room.
#[test]
fn the_blank_waits_for_room_in_the_tick() {
    let long = "A".repeat(128);
    let src = format!(
        "\
var done: u8 = 0
var t: u8 = 0
actor Talker 8x8 {{
  await say \"HI\" speed max
  done = 1
  loop {{ yield }}
}}
scene S {{
  messages rows 4 at row 14
  spawn Talker(pos: (0, 0))
  loop {{
    t += 1
    if t > 4 && t < 12 {{
      text \"{long}\" at (0, 0) on bg
      text \"BBBBBBBBBBBBBBBBBBB\" at (0, 6) on bg
    }}
    yield
  }}
}}
start S
test T \"room\" in S {{
  tick 4
  expect shown(\"▼\")
  press a
  tick 1
  expect done == 0
  tick 3
  expect done == 0
  expect shown(\"▼\")
  tick 8
  expect done == 1
  expect !shown(\"▼\")
}}
"
    );
    passes(&src);
}

/// In a variable font ▼'s pixels are cleared (its tile queued as zeros,
/// 16 + E of the share), the page's letters staying.
#[test]
fn a_variable_fonts_more_is_cleared_by_the_last_a() {
    let f = frames(
        &box_say("HI", " speed max"),
        &[&[] as &[Button], &[], &[Button::A], &[]],
    );
    assert_eq!(ink(&f[1], 152, ROW0 + 8, 8), ".######.");
    assert_eq!(ink(&f[2], 8, ROW0, 8), "#####.#.");
    assert_eq!(ink(&f[2], 152, ROW0 + 8, 8), "........");
    assert_eq!(ink(&f[3], 8, ROW0, 8), "#####.#.");
    assert_eq!(ink(&f[3], 152, ROW0 + 8, 8), "........");
}
