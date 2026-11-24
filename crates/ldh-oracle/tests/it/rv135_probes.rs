//! Review rv135's probes of the backend fixes 6015404f, 6b057906,
//! 310a34e8 and 0352478d (ends.rs, reach.rs, signed division, a task's
//! copied arguments, a pool with no slot group): small programs built
//! through gbcli and compared with the interpreter tick by tick. A red
//! probe is a finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

// A script's own local live across a wait is refused ("a local live
// across a wait (frames are not built)"), so no script frame can hold a
// stale reference today.

/// A `for` over a pool that only scene A spawns into, run in scene B,
/// whose own actors may sit on A's bytes (memory.rs places a group only
/// against the scenes that hold it). The interpreter's `shots` is empty
/// in B (every actor ends with A); the ROM's walk read B's bytes until
/// leaf DAUc4P, which refuses a walk from code (`census`, a routine) that
/// runs both in a scene holding the pool and in one not (Errata 65).
const FOR_IN_OTHER_SCENE: &str = r#"game ForOther { target: dmg, edition: 1 }
var n: u8 = 0
var tot: u8 = 0
actor Shot 8x8 {
  life: u8 = 7
}
actor Spark 8x8 {
  life: u8 = 9
}
pool shots: Shot[2]
pool sparks: Spark[2]
proc census() {
  for s in shots {
    n += 1
    tot += s.life
  }
}
scene A {
  spawn Shot() in shots
  spawn Shot() in shots
  every frame { census() }
  wait 2
  goto B
}
scene B {
  spawn Spark() in sparks
  spawn Spark() in sparks
  every frame { census() }
  loop { yield }
}
start A
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv135_a_for_over_a_pool_another_scene_holds_agrees_or_is_refused() {
    agrees_or_is_refused(
        "rv135-for-other",
        FOR_IN_OTHER_SCENE,
        &ticks(8),
        "a walk over a group some of the code's scenes hold and others do not",
    );
}

/// `any` over the same pool, from scene B's own code (protocols.rs):
/// since leaf DAUc4P it walks nothing there, as the interpreter does.
const ANY_IN_OTHER_SCENE: &str = r#"game AnyOther { target: dmg, edition: 1 }
var seen: bool = false
var k: u8 = 0
actor Shot 8x8 {
  life: u8 = 7
}
actor Spark 8x8 {
  life: u8 = 9
}
pool shots: Shot[2]
pool sparks: Spark[2]
scene A {
  spawn Shot() in shots
  wait 2
  goto B
}
scene B {
  spawn Spark() in sparks
  spawn Spark() in sparks
  every frame {
    seen = any(shots, it.life > 0)
    if seen { k += 1 }
  }
  loop { yield }
}
start A
"#;

#[test]
fn rv135_any_over_a_pool_another_scene_holds_agrees_or_is_refused() {
    agrees_or_is_refused(
        "rv135-any-other",
        ANY_IN_OTHER_SCENE,
        &ticks(8),
        "a walk over a group some of the code's scenes hold and others do not",
    );
}

/// Signed `/` and `%` past rv131's cases: a computed divisor (a
/// temporary), a constant dividend over a negative `var`, an `i8` widened
/// into an `i16` quotient, and a quotient compared at once.
const SIGNED_MORE: &str = r#"game SignedMore { target: dmg, edition: 1 }
var s: i8 = -100
var d: i8 = -3
var w: i16 = -3000
var q1: i8 = 0
var r1: i8 = 0
var q2: i8 = 0
var r2: i8 = 0
var q3: i16 = 0
var r3: i16 = 0
var neg: u8 = 0
scene S {
  every frame {
    q1 = s / (d - 1)
    r1 = s % (d - 1)
    q2 = 100 / d
    r2 = -100 % d
    q3 = w / (d as i16)
    r3 = (s as i16) % 7
    if s / d < 0 { neg += 1 }
    s += 23
    w += 777
    d += 1
    if d == 0 { d = 1 }
    if d == 1 { d = 2 }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv135 (0.1 to 0.5 s each)"]
fn prerelease_rv135_more_signed_division_agrees() {
    must_agree("rv135-signed-more", SIGNED_MORE, &ticks(8));
}

/// Signed division of a pooled actor's fields (operands through `DE`).
const SIGNED_IN_POOL: &str = r#"game SignedPool { target: dmg, edition: 1 }
var tot: i16 = 0
actor M 8x8 {
  a: i8 = -77
  b: i16 = -1234
  every frame {
    tot += (a / 5) as i16 + b % 100
    a +%= 19
    b +%= 211
  }
}
pool ms: M[2]
scene S {
  spawn M() in ms
  spawn M(a: 50, b: 999) in ms
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv135 (0.1 to 0.5 s each)"]
fn prerelease_rv135_signed_division_in_a_pooled_kind_agrees() {
    must_agree("rv135-signed-pool", SIGNED_IN_POOL, &ticks(8));
}

/// A task's copied record holding a nested record and a vector, between
/// two scalar parameters, with a local the task writes across its wait:
/// every slot of the frame must stay apart.
const TASK_NESTED_COPY: &str = r#"game TaskNest { target: dmg, edition: 1 }
record In { a: u8, v: v2 }
record Out { i: In, b: u16 }
var cur: Out = Out(i: In(a: 1, v: (2, 3)), b: 300)
var o1: u8 = 0
var ox: px = 0
var ob: u16 = 0
var om: u8 = 0
var ot: u8 = 0
task show(k: u8, p: Out, m: u8) {
  var t: u8 = 9
  wait 2
  t += p.i.a
  o1 = p.i.a + k
  ox = p.i.v.x + p.i.v.y
  ob = p.b
  om = m
  ot = t
}
scene S {
  every frame {
    cur.i.a += 1
    cur.i.v.x += 1
    cur.b += 1
  }
  await show(4, cur, 5)
  await show(7, Out(i: In(a: 20, v: (1, 1)), b: 9), 6)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv135 (0.1 to 0.5 s each)"]
fn prerelease_rv135_a_tasks_nested_record_copy_agrees() {
    must_agree("rv135-task-nest", TASK_NESTED_COPY, &ticks(10));
}

/// Two tasks awaited in a row, the second given the first's record
/// parameter through a nested `await` inside the first.
const TASK_PASSES_ON: &str = r#"game TaskPass { target: dmg, edition: 1 }
record P { a: u8, b: u8 }
var cur: P = P(a: 1, b: 2)
var out: u8 = 0
var outb: u8 = 0
task inner(q: P) {
  wait 1
  out = q.a
  outb = q.b
}
task outer(p: P) {
  wait 1
  await inner(p)
}
scene S {
  every frame { cur.a += 1 }
  await outer(cur)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv135 (0.1 to 0.5 s each)"]
fn prerelease_rv135_a_task_passing_its_record_on_agrees() {
    must_agree("rv135-task-pass", TASK_PASSES_ON, &ticks(8));
}

/// A kind spawned only by a task awaited at a race branch's head
/// (reach.rs through `Race` and `Await`).
const RACE_TASK_SPAWN: &str = r#"game RaceSpawn { target: dmg, edition: 1 }
var n: u8 = 0
actor C 8x8 {
  loop {
    n += 1
    yield
  }
}
task make() {
  wait 1
  spawn C()
  wait 3
}
scene S {
  race {
    await make()
  } with {
    wait 10
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv135 (0.1 to 0.5 s each)"]
fn prerelease_rv135_a_kind_spawned_by_a_task_in_a_race_branch_agrees() {
    must_agree("rv135-race-task-spawn", RACE_TASK_SPAWN, &ticks(8));
}

/// Mixed widths with no written conversion: an `i16` over an `i8`, a
/// `u16` times a `u8`, and a `u32` array read and written at a computed
/// index (0352478d).
const MIXED: &str = r#"game Mixed { target: dmg, edition: 1 }
var w: i16 = -3001
var b: i8 = -7
var u: u16 = 1000
var c: u8 = 3
var q: i16 = 0
var r: i16 = 0
var p: u16 = 0
var big: u32[4] = [1, 70000, 3, 4000000000]
var i: u8 = 0
var got: u32 = 0
scene S {
  every frame {
    q = w / (b as i16)
    r = w % (b as i16)
    p = u * (c as u16)
    got = big[i]
    big[i] = got + 65537
    i = (i + 1) % 4
    w += 1234
    b += 2
    if b == 0 { b = 1 }
    u += 999
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv135 (0.1 to 0.5 s each)"]
fn prerelease_rv135_mixed_widths_and_a_u32_array_agree() {
    must_agree("rv135-mixed", MIXED, &ticks(9));
}
