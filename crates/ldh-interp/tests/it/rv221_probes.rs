//! Review rv221's probes of leaf jfh0SY (commit b1652b1f): a `cut` in an
//! awaited task, in the shapes the landed cut_tasks.rs tests leave open —
//! frames between the task's frame and the cut (a block's locals), a task
//! awaited in a loop inside another task (a second frame level to swap),
//! and the awaiting trail's own local and the task's result across the
//! cut, which the cut must not eat (a middle task's `return` runs after
//! the resume).

use ldh_interp::TestOutcome;

use crate::waits::outcomes;

fn all_pass(source: &str) {
    for (name, outcome) in outcomes(source) {
        assert_eq!(outcome, TestOutcome::Passed, "test {name}");
    }
}

/// A cut inside an `if` branch in a task: the branch's local `z` sits in
/// the task frame's swapped segment, below the cut's body but above the
/// task's prefix, and must reach both the body (it reads it) and the code
/// after the resume (it reads it again). Reached in tick 0, the scene's
/// first; armed 2; body before 3; resumes 4.
#[test]
fn a_cut_in_a_task_inside_a_block_sees_the_blocks_local() {
    all_pass(
        "\
var n: u8 = 0
var after: u8 = 0
task t(k: u8) {
  if k > 0 {
    let z = k * 3
    cut fade 2 { n = z + k }
    after = z
  }
}
scene S {
  await t(4)
  loop { yield }
}
start S
test T \"block\" in S {
  tick 3
  expect n == 0
  tick 1
  expect n == 16
  expect after == 0
  tick 1
  expect after == 12
}
",
    );
}

/// A task awaited in a `repeat` inside another task: the cut waits two
/// task frames down, with the loop's frame between them, and each of the
/// two issuances (one per iteration) swaps both segments in and back.
#[test]
fn a_cut_in_a_task_awaited_in_a_repeat_inside_a_task() {
    all_pass(
        "\
var n: u8 = 0
var done: u8 = 0
task inner(a: u8) {
  wait 1
  cut { n = n + a }
}
task outer() {
  repeat 2 {
    await inner(3)
  }
  done = 1
}
scene S {
  await outer()
  loop { yield }
}
start S
test T \"nested repeat\" in S {
  tick 4
  expect n == 3
  expect done == 0
  tick 2
  expect n == 6
  expect done == 1
}
",
    );
}

/// The awaiting trail's own local and the task's result across a cut in
/// the middle of the task: the body runs with the trail's env swapped
/// out, and neither the local below the task's prefix nor the `return`
/// after the resume is eaten by the cut.
#[test]
fn the_trails_local_and_the_tasks_result_survive_a_cut_in_the_task() {
    all_pass(
        "\
var n: u8 = 0
var got: u8 = 0
var base: u8 = 0
task mid(k: u8) -> u8 {
  wait 1
  cut fade 2 { n = k * 2 }
  return k + 1
}
scene S {
  let b = 7
  got = await mid(5)
  base = b
  loop { yield }
}
start S
test T \"locals\" in S {
  tick 4
  expect n == 0
  tick 1
  expect n == 10
  expect got == 0
  tick 1
  expect got == 6
  expect base == 7
}
",
    );
}
