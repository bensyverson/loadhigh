//! Leaf nKrsTG, Sokoban's tasks (patterns.md T18; ldh-interp task.rs):
//! `await t(args)` runs the task's body in the awaiting trail, its first
//! segment at once and its waits on the awaiting trail's record, its
//! parameters and locals in a frame of its own per call site (so two
//! handlers awaiting one task at once keep two), a task awaiting a task,
//! and `return` out of a task. Built through gbcli and compared with the
//! interpreter.

use crate::rv114_probes::must_agree;

const TASKS: &str = r#"game Tasks { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var ends: u8 = 0
var early: u8 = 0
task glide(steps: u8, by: u8) {
  var i: u8 = 0
  while i < steps max 1 {
    i += 1
    a += by
    wait 1
  }
}
task twice(by: u8) {
  let first = a
  await glide(3, by)
  if a == first {
    early += 1
    return
  }
  await glide(2, by + 1)
  ends += 1
}
actor Mover 8x8 {
  on press a { await twice(1) }
  on press b { await twice(10) }
  on press select { await glide(0, 5) }
  every frame { b += 1 }
}
scene S {
  spawn Mover()
  loop { yield }
}
start S
"#;

/// Presses of A and of B overlapping (two frames of `twice` at once, each
/// with its own `glide`), a press of A again after the first ends, and a
/// `glide` of no steps (its `while` never runs, then `return`'s path in
/// `twice` is not taken).
#[test]
fn tasks_awaited_by_handlers_agree_with_the_interpreter() {
    let input = r#"{"ticks": 30, "keys": [[2, ["a"]], [3, []], [4, ["b"]], [5, []], [14, ["a"]], [15, []], [20, ["select"]], [21, []]], "pokes": []}"#;
    must_agree("tasks", TASKS, input);
}
