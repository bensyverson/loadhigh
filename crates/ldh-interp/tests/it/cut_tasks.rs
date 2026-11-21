//! A `cut` inside an awaited task (leaf jfh0SY; question 519 (d), "built
//! when a game needs it"). A task's body runs in the awaiting trail (04 ▸
//! 4), so its cut is that trail's: it issues, waits and resumes as one
//! written in the trail, and its body runs between ticks with the task's
//! own parameters and locals in scope, which the interpreter keeps in the
//! task's frame and swaps in for the body. A cut in a `race` branch, in
//! the task or around its `await`, still stops the run as Unsupported.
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

fn stops_in_a_branch(source: &str) {
    let got = outcomes(source);
    let stopped = matches!(&got[0].1, TestOutcome::Stopped { error, .. }
        if format!("{error:?}").contains("a `cut` in a `race` branch"));
    assert!(stopped, "{got:?}");
}

/// Reached in tick 1, `cut fade 2` fades out in 2 and 3, runs its body
/// before 4 with the task's parameter and local, and resumes in 5; the
/// scene's `every frame` stands still from tick 1's phase 3 to tick 5's.
#[test]
fn a_cut_in_a_task_runs_its_body_with_the_tasks_locals() {
    all_pass(
        "\
var n: u8 = 0
var c: u8 = 0
var after: u8 = 0
task wipe(k: u8) {
  let m = k + 1
  wait 1
  cut fade 2 { n = m + k }
  after = n + 1
}
scene S {
  every frame { c += 1 }
  await wipe(3)
  loop { yield }
}
start S
test T \"in a task\" in S {
  tick 4
  expect n == 0
  tick 1
  expect n == 7
  expect after == 0
  tick 1
  expect after == 8
}
",
    );
}

/// The body sees the innermost task's frame, a local the body declares
/// included, and a task's value set from it reaches the awaiting trail.
#[test]
fn a_cut_in_a_task_awaited_from_a_task_sees_the_inner_frame() {
    all_pass(
        "\
var n: u8 = 0
var got: u8 = 0
task inner(a: u8) -> u8 {
  var s: u8 = a
  cut {
    let d = a * 2
    s = d + 1
    n = s
  }
  return s
}
task outer(k: u8) -> u8 {
  wait 1
  let v = await inner(k + 1)
  return v + k
}
scene S {
  got = await outer(4)
  loop { yield }
}
start S
test T \"nested\" in S {
  tick 2
  expect n == 0
  expect got == 0
  tick 1
  expect n == 11
  expect got == 15
}
",
    );
}

/// A `return` in a task's cut body leaves only the body (04 §7 ▸ `cut`:
/// the body is a proc body), not the task.
#[test]
fn a_return_in_a_tasks_cut_body_leaves_only_the_body() {
    all_pass(
        "\
var n: u8 = 0
var after: u8 = 0
task t(k: u8) {
  cut {
    n = 1
    if k > 0 {
      return
    }
    n = 2
  }
  after = n + 10
}
scene S {
  await t(1)
  loop { yield }
}
start S
test T \"return\" in S {
  tick 2
  expect n == 1
  expect after == 11
}
",
    );
}

/// A `goto` in a task's cut body starts the new scene between ticks and
/// hands it the fade-in, as one in the trail's own cut does.
#[test]
fn a_goto_in_a_tasks_cut_body_starts_the_new_scene() {
    all_pass(
        "\
var b: u8 = 0
var seen: u8 = 0
task leave(k: u8) {
  cut fade 2 {
    seen = k
    goto Play
  }
}
scene Title {
  wait 1
  await leave(5)
}
scene Play {
  every frame { b += 1 }
  loop { yield }
}
start Title
test T \"goto\" in Title {
  tick 4
  expect seen == 0
  tick 1
  expect seen == 5
  expect b == 1
  tick 2
  expect b == 1
  tick 1
  expect b == 2
}
",
    );
}

/// An actor's task: its trail is the actor's script, and the scene's
/// `every frame` stands still from the cut, reached in tick 3, to its
/// resume, as for the same cut written in the actor's script.
#[test]
fn a_cut_in_an_actors_task_freezes_the_scene() {
    all_pass(
        "\
var n: u8 = 0
var c: u8 = 0
task wipe(k: u8) {
  cut fade 2 { n = k }
}
actor A 8x8 {
  wait 2
  await wipe(9)
  loop { yield }
}
scene S {
  spawn A
  every frame { c += 1 }
  loop { yield }
}
start S
test T \"actor\" in S {
  tick 4
  expect n == 0
  expect c == 4
  tick 2
  expect c == 4
  tick 1
  expect n == 9
  expect c == 4
  tick 1
  expect c == 5
}
",
    );
}

#[test]
fn a_cut_in_a_race_branch_inside_a_task_still_stops() {
    stops_in_a_branch(
        "\
var n: u8 = 0
task t() {
  race {
    wait 1
    cut { n = 7 }
  } with { wait 9 }
}
scene S {
  await t()
  wait 99
}
start S
test T \"branch in task\" in S {
  tick 3
}
",
    );
}

#[test]
fn a_cut_in_a_task_awaited_in_a_race_branch_still_stops() {
    stops_in_a_branch(
        "\
var n: u8 = 0
task t() {
  wait 1
  cut { n = 7 }
}
scene S {
  race {
    await t()
  } with { wait 9 }
  wait 99
}
start S
test T \"task in branch\" in S {
  tick 3
}
",
    );
}
