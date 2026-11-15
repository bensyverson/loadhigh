//! Review rv95's probes of the built-in waits and `shown` (392a47cd).
//! Each test asserts what the design (or the open question's reading)
//! says; a red one is a finding.

use ldh_interp::TestOutcome;

use crate::waits::outcomes;

fn report(source: &str) -> Vec<(String, TestOutcome)> {
    let got = outcomes(source);
    for (n, o) in &got {
        eprintln!("{n}: {o:?}");
    }
    got
}

fn all_pass(source: &str) {
    for (name, outcome) in report(source) {
        assert_eq!(outcome, TestOutcome::Passed, "test {name}");
    }
}

/// 04 §7 ▸ Speed: `speed max`'s share leaves room for the scene's other
/// writes W, "so it never starves the tick's other writes: a HUD never
/// lags behind a message". A HUD text each tick beside a `say … speed
/// max` must not stop the run with a tear.
#[test]
fn say_max_beside_a_hud_text_each_tick_does_not_tear() {
    all_pass(
        "\
var score: u8 = 0
scene S {
  hud top 1
  messages rows 4 at row 14
  every frame {
    score += 1
    text \"SCORE {score}\" at (0, 0)
  }
  wait 1
  await say \"AAAA BBBB CCCC DDDD EEEE FFFF GGGG HHHH IIII JJJJ KKKK LLLL\" speed max
  wait 100
}
start S
test T \"hud\" in S {
  tick 6
  expect shown(\"LLLL\")
}
",
    );
}

/// The same with the HUD written in the say's own trail before it (no
/// race between trails over who queues first).
#[test]
fn say_max_after_a_text_in_its_own_tick_does_not_tear() {
    all_pass(
        "\
scene S {
  messages rows 4 at row 14
  wait 1
  text \"HELLO WORLD HELLO\" at (0, 0) on bg
  await say \"AAAA BBBB CCCC DDDD EEEE FFFF GGGG HHHH IIII JJJJ KKKK LLLL\" speed max
  wait 100
}
start S
test T \"own\" in S {
  tick 6
  expect shown(\"LLLL\")
}
",
    );
}

/// 04 §3 ▸ Lifecycle: "The screen is not cleared" at a scene start; a
/// scene with no `map` shows whatever the last scene left. `shown` should
/// stay true for the old scene's background text.
#[test]
fn shown_after_a_cut_to_a_scene_with_no_map_keeps_the_old_background() {
    all_pass(
        "\
scene A {
  text \"KEEP\" at (2, 2) on bg
  wait 2
  goto B
}
scene B {
  wait 100
}
start A
test T \"inherit\" in A {
  tick 1
  expect shown(\"KEEP\")
  tick 6
  expect shown(\"KEEP\")
}
",
    );
}

/// `fade out N` ends when `wait N` does (question 496 (b)).
#[test]
fn fade_out_ends_in_the_tick_a_wait_of_the_same_count_does() {
    all_pass(
        "\
var t: u8 = 0
var a: u8 = 0
var b: u8 = 0
scene S {
  every frame { t += 1 }
  race {
    await fade out 5
    a = t
    wait 100
  } with {
    wait 5
    b = t
    wait 100
  }
}
start S
test T \"same tick\" in S {
  tick 9
  expect a > 0
  expect a == b
}
",
    );
}

/// A frozen fade stands still and does not catch up (05 ▸ Fades counts in
/// the trail's ticks).
#[test]
fn a_frozen_fade_does_not_catch_up() {
    all_pass(
        "\
var phase: u8 = 0
scene S {
  center(\"HELLO\", 8)
  on press start { suspend others { wait 10 } }
  await fade out 4
  phase = 1
  wait 100
}
start S
test T \"freeze\" in S {
  tick 1
  press start
  tick 10
  expect phase == 0
  expect shown(\"HELLO\")
  tick 6
  expect phase == 1
}
",
    );
}

/// A menu in a race that ends takes no later press.
#[test]
fn a_menu_dropped_by_a_race_takes_no_later_press() {
    all_pass(
        "\
var picked: u8 = 99
scene M {
  messages rows 4 at row 14
  race {
    let c = await menu [\"A\", \"B\"]
    if let .Pick(i) = c { picked = i }
  } with {
    wait 3
  }
  wait 100
}
start M
test T \"dropped\" in M {
  tick 5
  press a
  tick 1
  expect picked == 99
}
",
    );
}

/// A `Choice` written to a global, and returned from a task.
#[test]
fn a_choice_through_a_global_and_a_task() {
    all_pass(
        "\
var picked: u8 = 99
var other: u8 = 99
task choose() -> Choice {
  let c = await menu [\"A\", \"B\", \"C\"]
  return c
}
scene M {
  messages rows 4 at row 14
  let r = await choose()
  match r {
    .Pick(i) => { picked = i }
    .Back => { picked = 50 }
  }
  let d = await choose()
  if d is .Back { other = 7 }
  wait 100
}
start M
test T \"flow\" in M {
  tick 1
  press down
  tick 1
  press down
  tick 1
  tick 1
  press a
  tick 1
  expect picked == 2
  tick 1
  press b
  tick 1
  expect other == 7
}
",
    );
}

/// A one-row box with a choice: the text page, ▼, then the options alone
/// on the next page (question 498 (c)).
#[test]
fn a_one_row_dialog_offers_its_choice_on_a_page_of_its_own() {
    all_pass(
        "\
var picked: u8 = 99
scene D {
  messages rows 1 at row 17
  let c = await dialog \"KEY?\" choice [\"YES\", \"NO\"]
  if let .Pick(i) = c { picked = i }
  wait 100
}
start D
test T \"own page\" in D {
  tick 10
  expect shown(\"KEY?\")
  expect shown(\"▼\")
  press a
  expect shown(\"▶YES  NO\")
  expect !shown(\"KEY?\")
  tick 1
  press a
  expect picked == 0
}
",
    );
}

/// A say whose text has a word longer than the box's 18 glyphs
/// (L-WORD-WIDER-THAN-BOX warns, the checker accepts): it must not run
/// over ▼'s column or stop the run.
#[test]
fn a_say_with_a_word_wider_than_the_box() {
    let got = report(
        "\
scene S {
  messages rows 2 at row 14
  await say \"ABCDEFGHIJKLMNOPQRSTUVWXY\" speed max
  wait 100
}
start S
test T \"wide\" in S {
  tick 3
  expect shown(\"▼\")
}
",
    );
    assert_eq!(got[0].1, TestOutcome::Passed);
}

/// A say begun in a `seamless` scene's first tick, behind the map draw
/// that drains over several ticks (04 §7 ▸ Tile data under `seamless`):
/// the say's own writes must not tear.
#[test]
fn a_say_at_max_in_a_seamless_scenes_first_tick_does_not_tear() {
    all_pass(
        "\
scene A {
  wait 1
  goto B seamless
}
scene B {
  messages rows 4 at row 14
  await say \"AAAA BBBB CCCC DDDD EEEE FFFF GGGG HHHH IIII JJJJ KKKK LLLL\" speed max
  wait 100
}
start A
test T \"seamless\" in A {
  tick 30
  expect shown(\"LLLL\")
}
",
    );
}

/// A menu after a say, both in the box with no `at` (question 497 (a)).
/// This probe held the behavior before the ruling, the say's letters past
/// the item left beside it (`▶ALLO THERE`); rulings ▸ Eighty-seventh round
/// 3 has a menu blank each box row its items take before drawing, so the
/// say's letters on those rows are gone.
#[test]
fn a_menu_after_a_say_blanks_the_says_text_on_its_rows() {
    all_pass(
        "\
scene M {
  messages rows 4 at row 14
  await say \"HELLO THERE\" speed max
  let c = await menu [\"A\", \"B\"]
  wait 100
}
start M
test T \"overlap\" in M {
  tick 2
  press a
  tick 1
  expect shown(\"▶A\")
  expect !shown(\"ALLO\")
  expect !shown(\"THERE\")
}
",
    );
}
