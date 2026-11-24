//! Review rv167 F2's reach (leaf masXgF; patterns.md Errata 220): a
//! handler an `emit` enters from ahead of it in the walk is raised (K8)
//! when its first wait is one an `await` leaves, as when it is its own:
//! a task's first wait behind an `if`, a task that awaits a task, a task
//! whose first statement does not wait, and a built-in fade. Built
//! through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A task whose first wait is behind an `if`, one that awaits another
/// task first, and one that assigns before its first wait, each the
/// first wait of a handler the scene's `every frame` enters ahead of it.
const TASK_SHAPES: &str = r#"game TaskShapes { target: dmg, edition: 1 }
var t: u8 = 0
var a: u16 = 0
var b: u16 = 0
var c: u16 = 0
task gated(n: u8) {
  if n > 0 {
    yield
    a += n as u16
  }
  wait 2
  a += 1
}
task inner(n: u8) {
  yield
  b += n as u16
}
task outer(n: u8) {
  await inner(n)
  yield
  b += 100
}
task stepped(n: u8) {
  if n > 1 { c += 1 }
  yield
  c += n as u16
}
scene S {
  every frame {
    t += 1
    if t % 5 == 0 { emit ping }
    if t % 7 == 0 { emit pong }
    if t % 9 == 0 { emit pang }
  }
  on ping { await gated(t % 2) }
  on pong { await outer(3) }
  on pang { await stepped(t % 3) }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_raised_handler_whose_first_wait_is_a_tasks() {
    must_agree("raise-task-shapes", TASK_SHAPES, &ticks(40));
}

/// A single actor's handler, entered by the scene's `emit` (the scene's
/// trails walk ahead of the actor's), awaiting a task that yields first.
const ACTOR_HANDLER: &str = r#"game ActorHandler { target: dmg, edition: 1 }
var t: u8 = 0
var s: u16 = 0
task walk(id: u8) {
  yield
  s += id as u16
  yield
  s += 1
}
actor A 8x8 {
  on ping { await walk(7) }
}
scene S {
  every frame {
    t += 1
    if t % 4 == 0 { emit ping }
  }
  spawn A()
  loop { yield }
}
start S
"#;

#[test]
fn an_actors_raised_handler_awaiting_a_yielding_task() {
    must_agree("raise-actor-task", ACTOR_HANDLER, &ticks(24));
}

/// A handler whose first wait is a fade's first step.
const FADE_HANDLER: &str = r#"game FadeHandler { target: dmg, edition: 1 }
var t: u8 = 0
var h: u16 = 0
scene S {
  text "HI" at (1, 1)
  every frame {
    t += 1
    if t % 9 == 0 { emit ping }
  }
  on ping {
    await fade out 2
    h += t as u16
    await fade in 2
    h += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_raised_handler_whose_first_wait_is_a_fade() {
    must_agree("raise-fade", FADE_HANDLER, &ticks(30));
}

/// A handler whose first statement is a `race` whose branches yield
/// first: its branches are trails of their own, which no raise reaches,
/// so the lowering refuses it by name.
const RACE_HANDLER: &str = r#"game RaceHandler { target: dmg, edition: 1 }
var t: u8 = 0
var a: u16 = 0
var b: u16 = 0
scene S {
  every frame {
    t += 1
    if t % 8 == 0 { emit ping }
  }
  on ping {
    race {
      yield
      a += t as u16
      yield
    } with {
      yield
      b += t as u16
      wait 3
    }
    a += 100
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_raised_handler_whose_first_wait_is_in_a_race() {
    crate::rv114_probes::agrees_or_is_refused(
        "raise-race",
        RACE_HANDLER,
        &ticks(30),
        "a `race` an `emit` or phase 4 can reach",
    );
}
