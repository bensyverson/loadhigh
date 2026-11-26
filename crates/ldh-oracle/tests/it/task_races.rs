//! Leaf L8yS5B: a `race` or `par` in an awaited task on the ROM (04 ▸ 4;
//! ldh-interp task.rs and race.rs). A task's body is lowered at each call
//! site, so each site's races get branch records of their own after the
//! awaiting trail's, their bytes in that site's frame; a `return` in the
//! task leaves the races it entered, running their `finally` bodies, and
//! every other exit (a `goto`, an own `kill`, phase 5's abort at a kill
//! or a scene change, an outer race's win) runs the task's `finally`
//! bodies with the task's own locals. Built through gbcli and compared
//! with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

fn keys(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

/// A handler's `kill` aborts the actor's main script in phase 5 while it
/// waits in a task's race: the task's `finally` runs there, reading the
/// task's local; a second actor's own `kill` in a branch of its task's
/// race runs the `finally` at the statement, and phase 5 not again.
const KILL: &str = r#"game TaskKill { target: dmg, edition: 1 }
var f: u16 = 0
var t0: u8 = 0
task t(k: u8) {
  let j = k + 2
  race {
    wait 40
  } with {
    loop {
      t0 += 1
      yield
    }
  } finally {
    f = f * 3 + j as u16
  }
}
task u(k: u8) {
  let j = k * 2
  race {
    wait 50
  } with {
    wait press b
    kill
  } finally {
    f = f * 5 + j as u16
  }
}
actor A 8x8 {
  on press a { kill }
  await t(5)
  loop { yield }
}
actor B 8x8 {
  await u(3)
  loop { yield }
}
scene S {
  spawn A
  spawn B
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kill_runs_a_tasks_finally_at_the_statement_or_in_phase_5() {
    must_agree(
        "taskr-kill",
        KILL,
        &keys(12, r#"[3, ["a"]], [4, []], [6, ["b"]], [7, []]"#),
    );
}

/// A `goto` in a branch of a task's race, inside a race of the scene's
/// own, runs the task's `finally` and then the outer one's; a scene
/// change from a handler aborts the main script waiting in a task's race
/// in phase 5.
const GOTO: &str = r#"game TaskGoto { target: dmg, edition: 1 }
var f: u16 = 0
var g: u8 = 0
task t(k: u8) {
  race {
    wait press b
    goto T
  } with {
    wait 70
  } finally {
    f = f * 4 + k as u16
  }
}
task w() {
  race {
    wait 90
  } with {
    wait 95
  } finally {
    g += 1
  }
}
scene S {
  race {
    await t(2)
  } with {
    wait 80
  } finally {
    f = f * 4 + 3
  }
}
scene T {
  on press a { goto U }
  await w()
  loop { yield }
}
scene U {
  loop { yield }
}
start S
"#;

#[test]
fn a_goto_and_a_scene_change_run_a_tasks_finally() {
    must_agree(
        "taskr-goto",
        GOTO,
        &keys(14, r#"[3, ["b"]], [4, []], [8, ["a"]], [9, []]"#),
    );
}

/// `return` out of a task's race with a `finally`, from its first branch
/// and from a later one, inside a nested task that races too; the outer
/// task's `finally` runs only when its own race ends. One task awaited
/// at two sites, the scene's script and a handler, at once: each site's
/// race has its own records and byte.
const RETURNS: &str = r#"game TaskReturns { target: dmg, edition: 1 }
var f: u16 = 0
var n: u8 = 0
var after: u8 = 0
var h: u8 = 0
task inner(first: bool) {
  race {
    wait 3
    if first { return }
    n += 1
  } with {
    wait 2
    if !first { return }
    n += 10
  } finally {
    f = f * 3 + 1
  }
  n += 100
}
task outer() {
  race {
    await inner(true)
    await inner(false)
    wait 4
  } with {
    wait 30
  } finally {
    f = f * 3 + 2
  }
  after += 1
}
task count(k: u8) {
  race {
    loop {
      h += k
      yield
    }
  } with {
    wait 5
  }
}
scene S {
  on press a { await count(10) }
  await outer()
  await count(1)
  after += 10
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_returns_out_of_nested_tasks_races_and_one_task_at_two_sites() {
    must_agree(
        "taskr-returns",
        RETURNS,
        &keys(24, r#"[9, ["a"]], [10, []]"#),
    );
}

/// A `par` in a task with a `return` in one branch: the other branches'
/// records end and the `finally` runs once; a task's `par` that ends
/// with its last branch.
const PAR: &str = r#"game TaskPar { target: dmg, edition: 1 }
var p: u16 = 0
var after: u8 = 0
task v(stop: bool) {
  par {
    wait 2
    p += 1
    if stop { return }
    wait 3
  } with {
    wait 4
    p += 10
  } finally {
    p += 100
  }
  after += 1
}
scene S {
  await v(true)
  await v(false)
  after += 10
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_return_out_of_a_par_in_a_task() {
    must_agree("taskr-par", PAR, &ticks(16));
}
