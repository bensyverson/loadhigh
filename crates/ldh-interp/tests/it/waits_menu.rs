//! `await menu` and `await dialog` (04 §9; 05 ▸ Menus, Text and font),
//! read by `ldh test` blocks as waits.rs reads `say`: questions 497 (the
//! menu's layout and keys) and 498 (the dialog's pages and choice).

use crate::waits::passes;

// ---- menu --------------------------------------------------------------

const MENU: &str = "\
var picked: u8 = 99
var backed: bool = false
scene M {
  messages rows 4 at row 14
  let c = await menu [\"FIGHT\", \"ITEM\", \"RUN\"]
  match c {
    .Pick(i) => { picked = i }
    .Back => { backed = true }
  }
  wait 100
}
start M
";

/// Without `at`, a menu sits at the box's first row, column 1, one item a
/// row, ▶ before the chosen one (question 497); Down moves the cursor and
/// A picks.
#[test]
fn a_menu_moves_its_cursor_and_picks_on_a() {
    passes(&format!(
        "{MENU}
test T \"pick\" in M {{
  tick 1
  expect shown(\"▶FIGHT\")
  expect shown(\" ITEM\")
  press down
  expect shown(\"▶ITEM\")
  expect shown(\" FIGHT\")
  expect picked == 99
  press a
  expect picked == 1
  expect !backed
}}
"
    ));
}

#[test]
fn b_backs_out_of_a_menu() {
    passes(&format!(
        "{MENU}
test T \"back\" in M {{
  tick 1
  press b
  expect backed
  expect picked == 99
}}
"
    ));
}

/// The menu's own tick's press is not seen (rulings ▸ Nineteenth round 4).
#[test]
fn a_menu_does_not_see_its_own_ticks_press() {
    passes(&format!(
        "{MENU}
test T \"edge\" in M {{
  press a
  expect picked == 99
  tick 1
  press a
  expect picked == 0
}}
"
    ));
}

#[test]
fn up_at_the_top_stays_without_wrap_and_wraps_with_it() {
    passes(
        "\
var plain: u8 = 99
var wrapped: u8 = 99
scene M {
  messages rows 4 at row 14
  let c = await menu [\"A\", \"B\", \"C\"]
  if let .Pick(i) = c { plain = i }
  let d = await menu [\"A\", \"B\", \"C\"] wrap
  if let .Pick(i) = d { wrapped = i }
  wait 100
}
start M
test T \"wrap\" in M {
  tick 1
  press up
  press a
  expect plain == 0
  press up
  press a
  expect wrapped == 2
}
",
    );
}

/// The cursor skips a disabled index, and `start` places it.
#[test]
fn the_cursor_skips_disabled_items_and_starts_where_told() {
    passes(
        "\
var first: u8 = 99
var second: u8 = 99
scene M {
  messages rows 4 at row 14
  let c = await menu [\"A\", \"B\", \"C\"] disabled [1]
  if let .Pick(i) = c { first = i }
  let d = await menu [\"A\", \"B\", \"C\"] start 2
  if let .Pick(i) = d { second = i }
  wait 100
}
start M
test T \"skip\" in M {
  tick 1
  press down
  press a
  expect first == 2
  tick 1
  press a
  expect second == 2
}
",
    );
}

/// `axis horizontal`: the items on one row, Right and Left move.
#[test]
fn a_horizontal_menu_moves_on_right_and_left() {
    passes(
        "\
var picked: u8 = 99
scene M {
  let c = await menu [\"YES\", \"NO\"] at (2, 5) axis horizontal
  if c is .Back { picked = 50 }
  if let .Pick(i) = c { picked = i }
  wait 100
}
start M
test T \"axis\" in M {
  tick 1
  expect shown(\"▶YES  NO\")
  press down
  press right
  expect shown(\" YES ▶NO\")
  press a
  expect picked == 1
}
",
    );
}

// ---- dialog ------------------------------------------------------------

/// `dialog … choice […]`: the text typed as `say` types it, then the
/// options on the box's last row as a horizontal menu, with no ▼
/// (question 498).
#[test]
fn a_dialog_types_its_text_then_offers_its_choice() {
    passes(
        "\
var picked: u8 = 99
scene D {
  messages rows 4 at row 14
  let c = await dialog \"Want my key?\" choice [\"YES\", \"NO\"]
  match c {
    .Pick(i) => { picked = i }
    .Back => { picked = 50 }
  }
  wait 100
}
start D
test T \"dialog\" in D {
  tick 1
  expect shown(\"W\")
  press a
  expect shown(\"Want my key?\")
  expect shown(\"▶YES  NO\")
  expect !shown(\"▼\")
  press right
  press a
  expect picked == 1
}
",
    );
}

/// With no choice it has no result (the checker's D-NO-RESULT) and runs as
/// `say` does (question 498).
#[test]
fn a_dialog_with_no_choice_waits_for_a_as_say_does() {
    passes(
        "\
var picked: u8 = 99
scene D {
  messages rows 4 at row 14
  await dialog \"OK\"
  picked = 0
  wait 100
}
start D
test T \"plain\" in D {
  tick 3
  expect shown(\"OK\")
  expect shown(\"▼\")
  press a
  expect picked == 0
}
",
    );
}
