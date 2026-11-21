//! Review rv221's probes of leaf jfh0SY (commit b1652b1f) on the ROM: a
//! `cut` in an awaited task in the shapes the landed cut_tasks.rs leaves
//! open, each built through gbcli and compared with the interpreter tick
//! by tick — a cut inside a block in a task (a local below it in the
//! frame), a task awaited in a `repeat` inside another task (two frame
//! levels to swap), the awaiting trail's own local and the task's result
//! across the cut, and a cut in a task an `every frame` handler awaits,
//! with an `every 3` timer frozen by it (the lift's compensation,
//! patterns.md Errata 83). The ignored red probes at the end record
//! review rv221 F1 and F2, found here: the checker accepts a cut body
//! that waits, and a cut nested in one, where the two executors disagree.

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
fn a_cut_in_a_task_inside_a_block_agrees_with_the_interpreter() {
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
fn a_cut_in_a_task_awaited_in_a_repeat_inside_a_task_agrees() {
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
fn the_trails_local_and_the_tasks_result_survive_the_cut_on_the_rom() {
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

// ---- red probes: review rv221 F1 and F2 ------------------------------

/// Review rv221 F1: the checker accepts a `cut` body that waits (04 ▸ 7
/// calls the body a proc body, which never waits; only D-VARIABLE-FONT-
/// NO-WAIT refuses a `text` there), and the two executors disagree: the
/// interpreter silently drops the body at its wait (`run_body` maps the
/// run's `Waiting` outcome to `()`), while the ROM, per Errata 84 ("the
/// body … returns at its trail's `wait`"), resumes the rest of the body
/// at the trail's next turn. First divergence: tick 5, `vars.n`
/// interpreter 1, rom 2. Pre-dates this leaf for a cut in the trail; the
/// leaf opens the task doorway. Run without --ignored to see it fail.
#[test]
#[ignore = "red probe: review rv221 F1"]
fn a_cut_body_that_waits_in_a_task_diverges() {
    must_agree(
        "rv221-bodywait-task",
        r#"game Rv221BodyWaitTask { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
task t() {
  cut fade 2 {
    n = 1
    wait 1
    n = 2
  }
}
scene S {
  every frame { m += 1 }
  await t()
  loop { yield }
}
start S
"#,
        &ticks(12),
    );
}

/// Review rv221 F1's control: the same body written in the trail itself,
/// which needed no task to reach. First divergence: tick 5, `vars.n`
/// interpreter 1, rom 2.
#[test]
#[ignore = "red probe: review rv221 F1"]
fn a_cut_body_that_waits_in_a_trail_diverges() {
    must_agree(
        "rv221-bodywait-trail",
        r#"game Rv221BodyWaitTrail { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
scene S {
  every frame { m += 1 }
  wait 1
  cut fade 2 {
    n = 1
    wait 1
    n = 2
  }
  loop { yield }
}
start S
"#,
        &ticks(12),
    );
}

/// Review rv221 F2: the checker also accepts a `cut` nested in a `cut`
/// body; the interpreter stops on it as Unsupported ("a `cut` outside a
/// trail's own statements", cut.rs ▸ try_cut), while the lowering builds
/// it and the ROM runs it — `must_agree` panics before comparing, at
/// support.rs's "the interpreter runs it". Pre-dates this leaf for a cut
/// in the trail; the leaf opens the task doorway.
#[test]
#[ignore = "red probe: review rv221 F2"]
fn a_nested_cut_in_a_task_is_built_on_the_rom_and_stops_the_interpreter() {
    must_agree(
        "rv221-nestedcut-task",
        r#"game Rv221NestedCutTask { target: dmg, edition: 1 }
var n: u8 = 0
task t() {
  cut {
    cut { n = 2 }
  }
}
scene S {
  await t()
  loop { yield }
}
start S
"#,
        &ticks(8),
    );
}

/// Review rv221 F2's control: the same nested cut in the trail itself.
#[test]
#[ignore = "red probe: review rv221 F2"]
fn a_nested_cut_in_a_trail_is_built_on_the_rom_and_stops_the_interpreter() {
    must_agree(
        "rv221-nestedcut-trail",
        r#"game Rv221NestedCutTrail { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  wait 1
  cut {
    cut { n = 2 }
  }
  loop { yield }
}
start S
"#,
        &ticks(8),
    );
}
