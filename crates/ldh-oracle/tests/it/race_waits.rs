//! Stops inside races and `par` in tasks (0f04e071), some through procs
//! placed in their caller (ae7cd7aa), and waits in pool walks. Each asserts
//! build-and-agree, or a refusal by name.

use crate::rv114_probes::{agrees_or_is_refused, ticks};

const LOWER: &str = "the backend does not lower";

/// `kill e` naming the caller itself, through a placed proc, in a race
/// branch: the trail stops, the race's `finally` runs, and a loser's
/// suspension holds until phase 5 (rv174 F1's class).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_kill_self_by_reference_in_a_race() {
    agrees_or_is_refused(
        "racew-zap-race",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
var fin: u8 = 0
var after: u8 = 0
var v: u8 = 0
proc zap(e: K) -> u8 {
  kill e
  return 1
}
actor K 8x8 {
  yield
  race {
    suspend A {
      wait 50
    }
  } with {
    wait 3
    v = zap(self)
    after = 1
    wait 9
  } finally {
    fin += 1
  }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(10),
        LOWER,
    );
}

/// The same `kill self` written in the branch itself (no proc).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_kill_self_by_reference_in_a_race_no_proc() {
    agrees_or_is_refused(
        "racew-killref-race",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
var fin: u8 = 0
var after: u8 = 0
actor K 8x8 {
  yield
  race {
    suspend A {
      wait 50
    }
  } with {
    wait 3
    kill self
    after = 1
    wait 9
  } finally {
    fin += 1
  }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(10),
        LOWER,
    );
}

/// An own `kill` in one branch of a `par` in a task while the other
/// branch holds a suspension: it ends in phase 5.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_own_kill_in_a_task_par_with_a_suspension() {
    agrees_or_is_refused(
        "racew-task-par-kill",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
var fin: u8 = 0
task t(k: u8) {
  par {
    suspend A {
      wait 50
    }
  } with {
    wait k
    kill
  } finally {
    fin += k
  }
}
actor K 8x8 {
  yield
  await t(3)
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(10),
        LOWER,
    );
}

/// A `return` out of a task's race while a loser holds a suspension: the
/// suspension ends at the return (an exit the trail goes on from).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_return_from_a_task_race_ends_a_suspension_at_once() {
    agrees_or_is_refused(
        "racew-task-race-return",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
var fin: u8 = 0
var bk: u8 = 0
task t(k: u8) {
  race {
    suspend A {
      wait 50
    }
  } with {
    wait k
    return
  } finally {
    fin += k
  }
  fin = 99
}
actor K 8x8 {
  yield
  await t(3)
  bk = now
  loop { yield }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(10),
        LOWER,
    );
}

/// A `goto` in a task's race, the task awaited inside an actor's race,
/// while a loser of the outer race holds a suspension.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_goto_in_a_task_race_inside_a_race() {
    agrees_or_is_refused(
        "racew-task-race-goto",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
var fin: u8 = 0
task t(k: u8) {
  race {
    wait 40
  } with {
    wait k
    goto U
  } finally {
    fin += k
  }
}
actor K 8x8 {
  yield
  race {
    await t(3)
  } with {
    suspend A {
      wait 50
    }
  }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
scene U {
  every frame { now += 1 }
  loop { yield }
}
start S
"#,
        &ticks(12),
        LOWER,
    );
}

/// A walk whose body awaits a task that waits.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_walk_body_awaits_a_waiting_task() {
    agrees_or_is_refused(
        "racew-walk-await",
        r#"game T { target: dmg, edition: 1 }
var order: u16 = 0
var t: u8 = 0
task pause(n: u8) {
  wait n
}
actor K 8x8 {
  id: u8 = 0
}
pool ks: K[4]
scene S {
  every frame { t += 1 }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  spawn K(id: 3) in ks
  loop {
    for k in ks {
      order = order *% 5 +% k.id as u16
      await pause(2)
    }
    spawn K(id: 4) in ks
    yield
  }
}
start S
"#,
        &ticks(30),
        LOWER,
    );
}

/// A walk whose body waits while members kill themselves at staggered
/// ticks, some in the very tick the walk would visit them.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_walk_waits_while_members_die_on_their_visit_tick() {
    agrees_or_is_refused(
        "racew-walk-die",
        r#"game T { target: dmg, edition: 1 }
var order: u16 = 0
var t: u8 = 0
actor K 8x8 {
  id: u8 = 0
  wait id
  kill
}
pool ks: K[6]
actor W 8x8 {
  loop {
    for k in ks {
      order = order *% 7 +% k.id as u16
      yield
    }
    order += 1
    yield
  }
}
scene S {
  every frame { t += 1 }
  spawn K(id: 9) in ks
  spawn K(id: 2) in ks
  spawn K(id: 3) in ks
  spawn K(id: 4) in ks
  spawn K(id: 12) in ks
  spawn W
  spawn K(id: 5) in ks
  loop { yield }
}
start S
"#,
        &ticks(30),
        LOWER,
    );
}

/// The same, the walk in the scene's own script, waiting on some members
/// only and `continue` on the rest.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_scene_walk_waits_while_members_die() {
    agrees_or_is_refused(
        "racew-scene-walk-die",
        r#"game T { target: dmg, edition: 1 }
var order: u16 = 0
var t: u8 = 0
actor K 8x8 {
  id: u8 = 0
  wait id
  kill
}
pool ks: K[6]
scene S {
  every frame { t += 1 }
  spawn K(id: 9) in ks
  spawn K(id: 2) in ks
  spawn K(id: 3) in ks
  spawn K(id: 4) in ks
  spawn K(id: 12) in ks
  loop {
    for k in ks {
      order = order *% 7 +% k.id as u16
      if k.id > 3 {
        yield
      } else {
        continue
      }
      order += 2
    }
    order += 1
    yield
  }
}
start S
"#,
        &ticks(30),
        LOWER,
    );
}

/// `every N` whose body waits exactly N, N - 1 and N + 1 ticks, and an
/// `every 1` whose body yields.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_body_wait_boundaries() {
    agrees_or_is_refused(
        "racew-every-bounds",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var d: u8 = 0
var t: u8 = 0
scene S {
  every frame { t += 1 }
  every 3 {
    a += 1
    wait 3
    a += 10
  }
  every 3 {
    b += 1
    wait 2
    b += 10
  }
  every 3 {
    c += 1
    wait 4
    c += 10
  }
  every 1 {
    d += 1
    yield
    d += 10
  }
  loop { yield }
}
start S
"#,
        &ticks(20),
        LOWER,
    );
}

/// `every N` whose body waits, in an actor frozen by another's `suspend`
/// for a while (mid-body and idle).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_body_waits_across_a_freeze() {
    agrees_or_is_refused(
        "racew-every-freeze",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var t: u8 = 0
actor E 8x8 {
  every 4 {
    a += 1
    wait 2
    a += 10
  }
}
actor F 8x8 {
  wait 5
  suspend E {
    wait 3
  }
  wait 4
  suspend E {
    wait 6
  }
}
scene S {
  every frame { t += 1 }
  spawn E
  spawn F
  loop { yield }
}
start S
"#,
        &ticks(30),
        LOWER,
    );
}

/// `every N` whose body awaits a task, and one whose body walks a pool
/// with a wait.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_body_awaits_and_walks() {
    agrees_or_is_refused(
        "racew-every-await-walk",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var b: u16 = 0
var t: u8 = 0
task pause(n: u8) {
  wait n
  a += n
}
actor K 8x8 {
  id: u8 = 0
}
pool ks: K[3]
scene S {
  every frame { t += 1 }
  every 5 {
    await pause(3)
    a += 10
  }
  every 4 {
    for k in ks {
      b = b *% 3 +% k.id as u16
      yield
    }
  }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  loop { yield }
}
start S
"#,
        &ticks(30),
        LOWER,
    );
}

/// `kill self` through a placed proc in a race's first branch, while the
/// later branch would run in the same turn: the trail stops at the kill,
/// so the later branch does not run that tick, and the `finally` reads
/// its count.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_kill_self_by_reference_in_a_first_branch() {
    agrees_or_is_refused(
        "racew-zap-first",
        r#"game T { target: dmg, edition: 1 }
var b: u8 = 0
var fin: u8 = 0
var after: u8 = 0
var v: u8 = 0
var g: u8 = 0
proc zap(e: K) -> u8 {
  kill e
  return 1
}
actor K 8x8 {
  yield
  race {
    wait 3
    v = zap(self)
    after = 1
  } with {
    loop {
      b += 1
      yield
    }
  } finally {
    fin = g + b
  }
  g = 9
}
actor L 8x8 {
  loop {
    g += 1
    yield
  }
}
scene S {
  spawn K
  spawn L
  loop { yield }
}
start S
"#,
        &ticks(10),
        LOWER,
    );
}

/// The same `kill self` written in the branch (no proc): the `finally`
/// runs at the statement, before L's turn, in the interpreter.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_kill_self_by_reference_in_a_first_branch_no_proc() {
    agrees_or_is_refused(
        "racew-killref-first",
        r#"game T { target: dmg, edition: 1 }
var b: u8 = 0
var fin: u8 = 0
var after: u8 = 0
var g: u8 = 0
actor K 8x8 {
  yield
  race {
    wait 3
    kill self
    after = 1
  } with {
    loop {
      b += 1
      yield
    }
  } finally {
    fin = g + b
  }
  g = 9
}
actor L 8x8 {
  loop {
    g += 1
    yield
  }
}
scene S {
  spawn K
  spawn L
  loop { yield }
}
start S
"#,
        &ticks(10),
        LOWER,
    );
}

/// Control: an own `kill` in the same place runs the `finally` at the
/// statement on both.
#[test]
fn own_kill_in_a_first_branch_control() {
    agrees_or_is_refused(
        "racew-ownkill-first",
        r#"game T { target: dmg, edition: 1 }
var b: u8 = 0
var fin: u8 = 0
var after: u8 = 0
var g: u8 = 0
actor K 8x8 {
  yield
  race {
    wait 3
    kill
    after = 1
  } with {
    loop {
      b += 1
      yield
    }
  } finally {
    fin = g + b
  }
  g = 9
}
actor L 8x8 {
  loop {
    g += 1
    yield
  }
}
scene S {
  spawn K
  spawn L
  loop { yield }
}
start S
"#,
        &ticks(10),
        LOWER,
    );
}
