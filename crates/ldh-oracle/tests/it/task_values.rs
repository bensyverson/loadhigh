//! Leaf 0w3hq4 (1): a task with a value on the ROM (04 ▸ 4; ldh-interp
//! task.rs ▸ TaskEnd). `let x = await t()` binds the task's result when
//! its body returns, `place = await t()` writes the place then, and a
//! bare `await t()` drops it. The task's `return v` stores `v` in its call
//! site's frame (tasks.rs), and the statement copies it out after the
//! body, so a site entered again in a loop, a site awaited from inside a
//! task, a result live across a later wait and a result of several leaves
//! (a vector, a `Choice`) each agree. Built through gbcli and compared
//! with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A scene's trail: a result bound and read at once, one read after a
/// later wait (kept in the scene's record), one written to a global and
/// to an array's cell, one dropped, one from a body that returns on its
/// first segment (no wait), and a site entered again in a `repeat`.
const SCENE: &str = r#"game TaskValues { target: dmg, edition: 1 }
var first: u8 = 0
var later: u8 = 0
var g: u8 = 0
var xs: u8[3]
var total: u16 = 0
var ran: u8 = 0
var quick: u8 = 0
task pick(n: u8) -> u8 {
  ran += 1
  if n == 0 {
    return 9
  }
  wait n
  if n > 2 {
    return n * 10
  }
  return n + 100
}
scene S {
  let a = await pick(1)
  first = a
  let b = await pick(3)
  wait 2
  later = b + a
  g = await pick(2)
  xs[1] = await pick(4)
  await pick(1)
  quick = await pick(0)
  repeat 3 {
    let d = await pick(2)
    total += d as u16
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_task_value_in_a_scene_agrees_with_the_interpreter() {
    must_agree("taskval-scene", SCENE, &ticks(40));
}

/// A task awaiting a task with a value (the inner site's frame below the
/// outer's), a `return` with a value from inside a `race` branch in the
/// task, and a vector result, in an actor's handler and its main script.
const NESTED: &str = r#"game TaskNested { target: dmg, edition: 1 }
var got: u8 = 0
var won: u8 = 0
var sx: px = 0
var sy: px = 0
var fin: u8 = 0
task inner(a: u8) -> u8 {
  wait 1
  return a * 2
}
task outer(k: u8) -> u8 {
  let v = await inner(k)
  race {
    wait 6
  } with {
    wait 2
    return v + 1
  } finally {
    fin += 1
  }
  return 0
}
task spot(k: px) -> v2 {
  wait 1
  return (k, k + 4)
}
actor A 8x8 {
  on press a {
    let r = await outer(3)
    got = r
    won = await outer(20)
  }
  let p = await spot(5)
  sx = p.x
  sy = p.y
  loop { yield }
}
scene S {
  spawn A
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_task_value_awaited_from_a_task_and_from_a_race_agrees_with_the_interpreter() {
    let input = r#"{"ticks": 30, "keys": [[2, ["a"]], [3, []]], "pokes": []}"#;
    must_agree("taskval-nested", NESTED, input);
}

/// A task returning a menu's `Choice`, matched by its caller: the union's
/// two leaves copied out of the frame (rv95_probes.rs's program, on the
/// ROM).
const CHOICE: &str = r#"game TaskChoice { target: dmg, edition: 1 }
var picked: u8 = 0
var other: u8 = 0
task choose() -> Choice {
  let c = await menu ["A", "B", "C"]
  return c
}
scene M {
  messages rows 4 at row 14
  let r = await choose()
  match r {
    .Pick(i) => { picked = i + 1 }
    .Back => { picked = 50 }
  }
  let d = await choose()
  if d is .Back { other = 7 }
  loop { yield }
}
start M
"#;

#[test]
fn a_task_returning_a_choice_agrees_with_the_interpreter() {
    let input = r#"{"ticks": 30, "keys": [[3, ["down"]], [4, []], [6, ["a"]], [7, []], [12, ["b"]], [13, []]], "pokes": []}"#;
    must_agree("taskval-choice", CHOICE, input);
}
