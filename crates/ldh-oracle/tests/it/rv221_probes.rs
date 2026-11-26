//! Review rv221's probes of leaf jfh0SY (commit b1652b1f) on the ROM: a
//! `cut` in an awaited task in the shapes the landed cut_tasks.rs leaves
//! open, each built through gbcli and compared with the interpreter tick
//! by tick — a cut inside a block in a task (a local below it in the
//! frame), a task awaited in a `repeat` inside another task (two frame
//! levels to swap), the awaiting trail's own local and the task's result
//! across the cut, and a cut in a task an `every frame` handler awaits,
//! with an `every 3` timer frozen by it (the lift's compensation,
//! patterns.md Errata 83). Review rv221's findings F1 and F2 — a cut body
//! that waits, and a cut nested in one, which the two executors ran to
//! different results — are refused by ldh check since (D-CUT-BODY-WAITS,
//! 08 Revision 1363), so their shapes live in the checker's tests
//! (crates/ldh-check/tests/it/cut_waits.rs) and behind forced verdicts
//! (crates/ldh-interp/tests/it/cut_body_stop.rs); the ROM keeps Errata
//! 84's reading as defense in depth, and no oracle probe can run them.

use crate::rv114_probes::{must_agree, ticks};

/// The cut's body reads the `if` branch's local `z` and the task's
/// parameter; the statement after the resume reads `z` again. Reached in
/// tick 0, the scene's first; armed 2; body before 3; resumes 4.
const BLOCK: &str = r#"game Rv221BlockCut { target: dmg, edition: 1 }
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
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_in_a_task_inside_a_block_agrees_with_the_interpreter() {
    must_agree("rv221-blockcut", BLOCK, &ticks(8));
}

/// A task awaited in a `repeat` inside another task: the cut waits two
/// task frames down, and issues once per iteration, each issuance
/// swapping both segments in and back.
const NESTED: &str = r#"game Rv221NestedRepeat { target: dmg, edition: 1 }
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
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_cut_in_a_task_awaited_in_a_repeat_inside_a_task_agrees() {
    must_agree("rv221-nested-repeat", NESTED, &ticks(8));
}

/// The awaiting trail's own local and the task's result across a cut in
/// the middle of the task: neither the local below the task's prefix nor
/// the `return` after the resume is eaten by the cut.
const LOCALS: &str = r#"game Rv221Locals { target: dmg, edition: 1 }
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
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_trails_local_and_the_tasks_result_survive_the_cut_on_the_rom() {
    must_agree("rv221-locals", LOCALS, &ticks(8));
}

/// A cut in a task an `every frame` handler awaits: the cutting trail is
/// the handler's, and the scene's own `every 3` timer, frozen by the cut,
/// gets the lift's extra tick on the ROM as the interpreter counts it
/// (patterns.md Errata 83).
const EVERY: &str = r#"game Rv221EveryTaskCut { target: dmg, edition: 1 }
var n: u8 = 0
var c: u8 = 0
var e: u8 = 0
task step(k: u8) {
  wait 1
  cut fade 2 { n = k }
}
scene S {
  every frame {
    if c == 3 { await step(9) }
  }
  every frame { c += 1 }
  every 3 { e += 1 }
  loop { yield }
}
start S
"#;

#[test]
fn a_cut_in_a_task_an_every_frame_handler_awaits_agrees() {
    must_agree("rv221-every-handler", EVERY, &ticks(14));
}
