//! `cut [fade N] { body }` (04 §7 ▸ `cut`, pacing and tick count; 04 ▸ 5;
//! leaf qVAamI; question 519): reached in tick T, it suspends every other
//! owner; the armed tick (T, or T + N with a fade) is flushed with the
//! display off; the body runs between that tick and the next, its writes
//! landing at once; the cutting trail resumes at T + 1 (bare) or T + 2N,
//! where the suspension lifts at the start of phase 3. A `goto` in the
//! body starts the new scene there: its first tick runs with the display
//! off, and its next N ticks are fade-in ticks with every owner
//! suspended, a fade-in no later scene start keeps.
//!
//! A test's `tick k` runs k ticks, so after `tick k` ticks 0 to k − 1
//! have run.

use ldh_interp::TestOutcome;

use crate::waits::outcomes;

fn all_pass(source: &str) {
    for (name, outcome) in outcomes(source) {
        assert_eq!(outcome, TestOutcome::Passed, "test {name}");
    }
}

#[test]
fn a_bare_cut_runs_its_body_between_ticks_and_costs_one_tick() {
    all_pass(
        "\
var n: u8 = 0
var after: u8 = 0
scene S {
  wait 1
  cut { n = 7 }
  after = 1
  wait 99
}
start S
test T \"bare\" in S {
  tick 2
  expect n == 0
  expect after == 0
  tick 1
  expect n == 7
  expect after == 1
}
",
    );
}

#[test]
fn a_faded_cut_freezes_the_others_for_2n_ticks_and_runs_its_body_after_n() {
    all_pass(
        "\
var n: u8 = 0
var c: u8 = 0
scene S {
  every frame { c += 1 }
  wait 1
  cut fade 4 { n = 7 }
  n = 9
  wait 99
}
start S
test T \"faded\" in S {
  tick 2
  expect c == 2
  tick 4
  expect n == 0
  expect c == 2
  tick 1
  expect n == 7
  tick 2
  expect n == 7
  expect c == 2
  tick 1
  expect n == 9
  expect c == 3
}
",
    );
}

#[test]
fn the_armed_ticks_writes_land_whole_before_the_body() {
    let long = "x".repeat(60);
    all_pass(&format!(
        "\
scene S {{
  wait 1
  text \"{long}\" at (0, 0) on bg
  text \"{long}\" at (0, 1) on bg
  text \"{long}\" at (0, 2) on bg
  text \"LAST\" at (0, 3) on bg
  cut {{ text \"BODY\" at (0, 5) on bg }}
  wait 99
}}
start S
test T \"armed\" in S {{
  tick 2
  expect shown(\"LAST\")
  expect !shown(\"BODY\")
  tick 1
  expect shown(\"BODY\")
}}
"
    ));
}

#[test]
fn the_bodys_writes_are_not_budgeted() {
    let long = "x".repeat(60);
    all_pass(&format!(
        "\
scene S {{
  wait 1
  cut {{
    text \"{long}\" at (0, 0) on bg
    text \"{long}\" at (0, 1) on bg
    text \"{long}\" at (0, 2) on bg
    text \"LAST\" at (0, 3) on bg
  }}
  wait 99
}}
start S
test T \"body\" in S {{
  tick 3
  expect shown(\"LAST\")
}}
"
    ));
}

#[test]
fn a_goto_in_the_body_starts_the_new_scene_and_hands_it_the_fade_in() {
    all_pass(
        "\
var b: u8 = 0
scene A {
  wait 1
  cut fade 2 { goto B }
}
scene B {
  every frame { b += 1 }
}
start A
test T \"handoff\" in A {
  tick 4
  expect b == 0
  tick 1
  expect b == 1
  tick 2
  expect b == 1
  tick 1
  expect b == 2
}
",
    );
}

#[test]
fn a_goto_in_a_bare_cuts_body_hands_no_fade_in() {
    all_pass(
        "\
var b: u8 = 0
scene A {
  wait 1
  cut { goto B }
}
scene B {
  every frame { b += 1 }
}
start A
test T \"bare handoff\" in A {
  tick 3
  expect b == 1
  tick 1
  expect b == 2
}
",
    );
}

/// Frozen by a suspension a handler issued first in walk order (handlers
/// walk before the main script), the cutting trail reaches its cut only
/// once that suspension has ended. A test's `press` is itself one tick
/// (harness.rs), so the handler issues in tick 1 and its `wait 2` ends
/// in tick 3 at its turn; the script, frozen in ticks 1 and 2 (its `wait
/// 1` shifted by the two frozen ticks), runs after it in tick 3 and
/// issues the cut there, T = 3; the body runs before tick 4 and the trail
/// resumes in tick 4, T + 1.
#[test]
fn a_cut_behind_another_trails_suspension_issues_when_it_ends() {
    all_pass(
        "\
var n: u8 = 0
scene S {
  on press a { suspend others { wait 2 } }
  wait 1
  cut { n = 7 }
  n = 9
  wait 99
}
start S
test T \"behind\" in S {
  tick 1
  press a
  expect n == 0
  tick 1
  expect n == 0
  tick 1
  expect n == 0
  tick 1
  expect n == 9
}
",
    );
}

#[test]
fn a_cut_in_a_race_branch_is_not_run_yet() {
    let got = outcomes(
        "\
var n: u8 = 0
scene S {
  race {
    wait 1
    cut { n = 7 }
  } with { wait 9 }
  wait 99
}
start S
test T \"branch\" in S {
  tick 3
}
",
    );
    let stopped = matches!(&got[0].1, TestOutcome::Stopped { error, .. }
        if format!("{error:?}").contains("a `cut` in a `race` branch"));
    assert!(stopped, "{got:?}");
}

/// A faded cut issued in the first tick of a scene a cut's `goto` faded in
/// stands still through the fade-in freeze (rulings ▸ Hundred-third round
/// 2): reached in tick 8, Play's first, it waits out ticks 9 to 13, fades
/// out in 14 and 15, runs its body before 16 and resumes in 17, where the
/// suspension lifts. The cut kept absolute ticks before, so its body ran
/// before tick 11, inside the freeze (review rv153 F2).
#[test]
fn a_cut_in_a_faded_in_scenes_first_tick_stands_still_through_the_freeze() {
    all_pass(
        "\
var b: u8 = 0
var m: u8 = 0
scene Title {
  wait 2
  cut fade 5 { goto Play }
}
scene Play {
  every frame { b += 1 }
  cut fade 2 { m = b }
  m += 10
  wait 99
}
start Title
test T \"stands still\" in Title {
  tick 16
  expect m == 0
  expect b == 1
  tick 1
  expect m == 1
  expect b == 1
  tick 1
  expect m == 11
  expect b == 2
}
",
    );
}
