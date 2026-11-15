//! `await menu` and `await dialog` (04 §9; 05 ▸ Menus, Text and font),
//! read by `ldh test` blocks as waits.rs reads `say`: questions 497 (the
//! menu's layout and keys) and 498 (the dialog's pages and choice).

use ldh_interp::TestOutcome;

use crate::waits::{outcomes, passes};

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

// ---- a menu after a say (rulings ▸ Eighty-seventh round 3) --------------

/// A say of three lines, then a menu: the program, its `menu` call given.
fn after_say(menu: &str) -> String {
    format!(
        "\
scene M {{
  messages rows 4 at row 14
  await say \"AAAA BBBB CCCC DDDD EEEE FFFF GGGG HHHH IIII\" speed max
  let c = {menu}
  wait 100
}}
start M
"
    )
}

/// Before drawing, a menu blanks each box row its items take, so the
/// say's letters there are gone; a box row it does not take keeps them.
#[test]
fn a_menu_blanks_each_box_row_its_items_take() {
    passes(&format!(
        "{}test T \"rows\" in M {{
  tick 2
  press a
  tick 1
  expect shown(\"▶X\")
  expect shown(\" Y\")
  expect !shown(\"AAAA\")
  expect !shown(\"CCCC\")
  expect !shown(\"DDDD\")
  expect shown(\"GGGG HHHH IIII\")
}}
",
        after_say("await menu [\"X\", \"Y\"]")
    ));
}

/// Across, the one box row it takes is blanked whole.
#[test]
fn a_horizontal_menu_blanks_its_box_row() {
    passes(&format!(
        "{}test T \"across\" in M {{
  tick 2
  press a
  tick 1
  expect shown(\"▶X  Y\")
  expect !shown(\"CCCC\")
  expect shown(\"DDDD EEEE FFFF\")
}}
",
        after_say("await menu [\"X\", \"Y\"] axis horizontal")
    ));
}

/// A menu `at` the box's lower rows blanks those, not the rows above.
#[test]
fn a_menu_at_lower_box_rows_blanks_only_those() {
    passes(&format!(
        "{}test T \"lower\" in M {{
  tick 2
  press a
  tick 1
  expect shown(\"▶X\")
  expect shown(\"AAAA BBBB CCCC\")
  expect shown(\"DDDD EEEE FFFF\")
  expect !shown(\"HHHH\")
}}
",
        after_say("await menu [\"X\", \"Y\"] at (3, 16)")
    ));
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

// ---- a dialog's choice as the checker types it (rulings ▸ Eighty-seventh
// round 3) ------------------------------------------------------------------

/// A named list of texts checks (it is a list of texts), and the
/// interpreter, whose dialog reads a list literal's items only, stops at
/// it as not yet built.
#[test]
fn a_named_list_of_texts_as_a_choice_stops_the_run_as_not_yet_built() {
    let got = outcomes(
        "\
let opts = [\"YES\", \"NO\"]
scene D {
  messages rows 4 at row 14
  let c = await dialog \"Key?\" choice opts
  wait 100
}
start D
test T \"named\" in D {
  tick 2
}
",
    );
    match &got[0].1 {
        TestOutcome::Stopped { error, .. } => {
            assert!(format!("{error:?}").contains("list literal"), "{error:?}");
        }
        other => panic!("{other:?}"),
    }
}

/// `choice []` is refused, as `menu []` is (rulings ▸ Eighty-eighth round
/// 12, question 531), so the interpreter never runs it: say.rs's dialog of
/// no option, which only B answered and this test ran, is unreachable.
#[test]
fn an_empty_choice_is_not_run() {
    let files = crate::support::parse_clean(
        "t.ldh",
        "\
var picked: u8 = 99
scene D {
  messages rows 4 at row 14
  let c = await dialog \"Key?\" choice []
  match c {
    .Pick(i) => { picked = i }
    .Back => { picked = 50 }
  }
  wait 100
}
start D
test T \"empty\" in D {
  tick 12
  press a
  expect picked == 99
  tick 1
  press b
  expect picked == 50
}
",
    );
    crate::support::not_run(&files, "D-TYPE-MISMATCH");
}

/// A menu filling a seven-row box draws over two ticks (question 546
/// (a)): six whole rows of 25 fit the tick's share of B − H = 162, the
/// seventh lands in the next tick, and its keys wait until then, so an A
/// held in the tick the last row is queued picks nothing.
#[test]
fn a_menu_whose_rows_overrun_the_share_waits_for_its_last_row() {
    passes(
        "\
var picked: u8 = 99
scene M {
  messages rows 7 at row 11
  wait 1
  let c = await menu [\"A\", \"B\", \"C\", \"D\", \"E\", \"F\", \"G\"]
  match c {
    .Pick(i) => { picked = i }
    .Back => { picked = 50 }
  }
  wait 100
}
start M
test T \"rows\" in M {
  tick 2
  expect shown(\"▶A\")
  expect shown(\" F\")
  expect !shown(\" G\")
  press a
  expect shown(\" G\")
  expect picked == 99
  tick 1
  press a
  expect picked == 0
}
",
    );
}
