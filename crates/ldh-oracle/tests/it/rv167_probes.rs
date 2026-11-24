//! Review rv167: the backend's breadth work of 2026-11-19 (df74fd88,
//! 05cf559f, bc669cd4, 411b6944, f0e0805f) probed past its own tests:
//! pooled owners with locals in several trails, arrays of records in
//! actor fields and passed `&` twice, and fixed-point arithmetic beside
//! a constant. Each built through gbcli and compared with the
//! interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// Two `&` arguments, each an element of an array of records at a
/// computed index: each must point at its own element (patterns.md
/// Errata 221).
const TWO_INOUT: &str = r#"game TwoInout { target: dmg, edition: 1 }
record P { v: u8 = 0, w: u8 = 0 }
var xs: P[4]
var ys: P[4]
var t: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var d: u8 = 0
proc mix(inout l: P, inout r: P) {
  l.v += 1
  r.w += 2
}
scene S {
  every frame {
    mix(&xs[t % 4], &ys[(t + 1) % 4])
    a = xs[t % 4].v
    b = ys[(t + 1) % 4].w
    c = xs[(t + 1) % 4].v
    d = ys[t % 4].w
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_two_inout_elements_at_computed_indexes() {
    must_agree("rv167-two-inout", TWO_INOUT, &ticks(10));
}

/// An array of records as a pooled kind's field, at a computed index,
/// from each member's own script (from a scene `for` over the pool it is
/// refused by name: "a whole record or vector here").
const POOLED_ARRAY_FIELD: &str = r#"game PooledArrays { target: dmg, edition: 1 }
record C { hp: u8 = 5, mp: u8 = 1 }
var t: u8 = 0
var s1: u8 = 0
var s2: u8 = 0
var s3: u8 = 0
actor K 8x8 {
  id: u8 = 0
  cells: C[3]
  loop {
    cells[(t + id) % 3].hp += id
    cells[(t + 2) % 3].mp +%= cells[t % 3].hp
    if id == 1 { s1 = cells[t % 3].hp } else { s2 = cells[(t + 1) % 3].mp }
    s3 = cells[0].mp +% cells[2].hp
    yield
  }
}
pool ks: K[2]
scene S {
  every frame {
    t += 1
  }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_pooled_array_of_records_field() {
    must_agree("rv167-pooled-arrays", POOLED_ARRAY_FIELD, &ticks(12));
}

/// A pooled kind whose main script, `every frame` handler and `on`
/// handler (entered by the scene's `emit`, so another owner's code sets
/// the slot base) each keep their own locals across waits, and a `race`
/// whose two branches each keep one: no two share a byte, and each
/// member keeps its own.
const POOLED_TRAILS: &str = r#"game PooledTrails { target: dmg, edition: 1 }
var t: u8 = 0
var m1: u16 = 0
var m2: u16 = 0
var h1: u16 = 0
var h2: u16 = 0
var r1: u16 = 0
var r2: u16 = 0
actor K 8x8 {
  id: u8 = 0
  on ping {
    let q = id * 10 + t
    wait 2
    if id == 1 { h1 += q as u16 } else { h2 += q as u16 }
  }
  loop {
    let a = id + t
    race {
      let x = a * 2
      wait 3
      if id == 1 { r1 += x as u16 } else { r2 += x as u16 }
    } with {
      let y = a + 100
      wait 4
      if id == 1 { r1 += y as u16 } else { r2 += y as u16 }
    }
    yield
    if id == 1 { m1 += a as u16 } else { m2 += a as u16 }
  }
}
pool ks: K[2]
scene S {
  every frame {
    t += 1
    if t % 5 == 0 { emit ping }
  }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_pooled_locals_in_several_trails() {
    must_agree("rv167-pooled-trails", POOLED_TRAILS, &ticks(40));
}

/// A range `for` whose body waits, to a computed end, in each member of
/// a pool, the ends differing: each member keeps its own end and binder.
const POOLED_RANGES: &str = r#"game PooledRanges { target: dmg, edition: 1 }
var t: u8 = 0
var s1: u16 = 0
var s2: u16 = 0
actor K 8x8 {
  id: u8 = 0
  loop {
    let top = id * 2 + t % 3
    for i in 0..top {
      yield
      if id == 1 { s1 += i as u16 + 1 } else { s2 += i as u16 + 1 }
    }
    yield
  }
}
pool ks: K[2]
scene S {
  every frame { t += 1 }
  spawn K(id: 1) in ks
  spawn K(id: 3) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_pooled_ranges_with_their_own_ends() {
    must_agree("rv167-pooled-ranges", POOLED_RANGES, &ticks(40));
}

/// A local kept across a wait inside a `for` over a pool (the walk's
/// item holds the base), read in an `any` predicate after the wait.
const LOCAL_IN_WALKS: &str = r#"game LocalInWalks { target: dmg, edition: 1 }
var t: u8 = 0
var hits: u8 = 0
var big: u8 = 0
actor F 8x8 {
  hp: u8 = 0
  every frame { hp += 1 }
}
pool fs: F[3]
actor W 8x8 {
  lim: u8 = 2
  loop {
    let k = t % 4 + lim
    yield
    for f in fs {
      if f.hp > k { hits += 1 }
    }
    if any(fs, it.hp == k) { big += 1 }
  }
}
scene S {
  every frame { t += 1 }
  spawn F() in fs
  spawn W()
  wait 2
  spawn F() in fs
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_stored_local_inside_walks() {
    must_agree("rv167-local-walks", LOCAL_IN_WALKS, &ticks(20));
}

/// An array of records as a scene's field and as a single kind's field,
/// at computed indexes (a `Base` root: the scene's record, and a slot
/// ldh-opt's absolute addressing may fix), copied whole between them.
const OWNED_ARRAYS: &str = r#"game OwnedArrays { target: dmg, edition: 1 }
record C { hp: u8 = 5, mp: i16 = -2 }
var t: u8 = 0
var a: u8 = 0
var b: i16 = 0
var c: u8 = 0
actor Boss 8x8 {
  parts: C[3]
  loop {
    parts[t % 3].hp +%= t
    parts[(t + 1) % 3].mp -= 3
    c = parts[(t + 2) % 3].hp
    yield
  }
}
scene S {
  cells: C[4]
  every frame {
    cells[t % 4].hp += 1
    cells[(t + 3) % 4].mp += t as i16
    a = cells[(t + 1) % 4].hp
    b = cells[t % 4].mp
    cells[(t + 2) % 4] = cells[t % 4]
    t += 1
  }
  spawn Boss()
  loop { yield }
}
start S
"#;

#[test]
fn rv167_arrays_of_records_in_a_scene_and_a_single_kind() {
    must_agree("rv167-owned-arrays", OWNED_ARRAYS, &ticks(14));
}

/// A pooled kind's locals read by a `wait until` (its pure block, at
/// each tick) and in `par` branches (a `match` arm's binder read after
/// a wait is refused by name, trail_frames.rs).
const POOLED_UNTIL: &str = r#"game PooledUntil { target: dmg, edition: 1 }
union Shot { Miss, Hit(d: u8) }
var t: u8 = 0
var u1: u16 = 0
var u2: u16 = 0
var p1: u16 = 0
var p2: u16 = 0
actor K 8x8 {
  id: u8 = 0
  loop {
    let lim = t + id * 2 + 1
    wait until t >= lim
    if id == 1 { u1 += lim as u16 } else { u2 += lim as u16 }
    var s: Shot = .Miss
    if t % 2 == 0 { s = .Hit(d: t) }
    match s {
      .Hit(d) => {
        if id == 1 { u1 += d as u16 } else { u2 += d as u16 }
        yield
      }
      .Miss => { yield }
    }
    par {
      let x = id + t
      wait 2
      if id == 1 { p1 += x as u16 } else { p2 += x as u16 }
    } with {
      let y = id * 7
      wait 3
      if id == 1 { p1 += y as u16 } else { p2 += y as u16 }
    }
  }
}
pool ks: K[2]
scene S {
  every frame { t += 1 }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_pooled_until_match_and_par_locals() {
    crate::rv114_probes::agrees_or_is_refused(
        "rv167-pooled-until",
        POOLED_UNTIL,
        &ticks(40),
        "the backend does not lower",
    );
}

/// A `for` over an array's elements whose body waits, in each member of
/// a pool and in a scene: the cursor and the item live across the wait.
const ELEMENTS_WAIT: &str = r#"game ElementsWait { target: dmg, edition: 1 }
let STEPS: u8[4] = [3, 1, 4, 1]
var t: u8 = 0
var s0: u16 = 0
var s1: u16 = 0
var s2: u16 = 0
var row: u8[3] = [7, 8, 9]
actor K 8x8 {
  id: u8 = 0
  loop {
    for x in STEPS {
      yield
      if id == 1 { s1 += x as u16 + t as u16 } else { s2 += x as u16 * 2 }
    }
    yield
  }
}
pool ks: K[2]
scene S {
  every frame { t += 1 }
  spawn K(id: 1) in ks
  wait 1
  spawn K(id: 2) in ks
  loop {
    for y in row {
      wait 2
      s0 += y as u16
      row[0] +%= 1
    }
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_a_wait_inside_an_elements_for() {
    crate::rv114_probes::agrees_or_is_refused(
        "rv167-elements-wait",
        ELEMENTS_WAIT,
        &ticks(30),
        "the backend does not lower",
    );
}

/// One task awaited by both members of a pool at once, its range `for`
/// waiting to a computed end (Errata 159's end in the task's frame) and
/// a local kept across its wait: each member's run its own.
const POOLED_TASK: &str = r#"game PooledTask { target: dmg, edition: 1 }
var t: u8 = 0
var s1: u16 = 0
var s2: u16 = 0
task walk(id: u8, n: u8) {
  let base = id * 10
  for i in 0..n {
    yield
    if id == 1 { s1 += base as u16 + i as u16 } else { s2 += base as u16 + i as u16 }
  }
}
actor K 8x8 {
  id: u8 = 0
  loop {
    await walk(id, id + t % 3)
    yield
  }
}
pool ks: K[2]
scene S {
  every frame { t += 1 }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_one_task_awaited_by_two_pool_members() {
    crate::rv114_probes::agrees_or_is_refused(
        "rv167-pooled-task",
        POOLED_TASK,
        &ticks(40),
        "the backend does not lower",
    );
}

/// An `on` handler, entered by an `emit` from the same scene's `every
/// frame` (ahead of it in the walk), awaiting a task that yields: the
/// ROM resumes the task in the emit's own tick (s2 30 at tick 7, the
/// interpreter 0), where a handler yielding itself agrees (below); fixed
/// by patterns.md Errata 220.
const HANDLER_TASK_YIELD: &str = r#"game HandlerTaskYield { target: dmg, edition: 1 }
var t: u8 = 0
var s2: u16 = 0
var h: u16 = 0
task walk(id: u8) {
  yield
  s2 += id as u16
  yield
  s2 += 1
}
scene S {
  every frame {
    t += 1
    if t % 7 == 0 { emit ping }
  }
  on ping {
    await walk(30)
    h += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_handler_awaits_a_yielding_task() {
    must_agree("rv167-handler-task-yield", HANDLER_TASK_YIELD, &ticks(24));
}

/// The same handler yielding itself, no task.
const HANDLER_YIELD: &str = r#"game HandlerYield { target: dmg, edition: 1 }
var t: u8 = 0
var s2: u16 = 0
var h: u16 = 0
scene S {
  every frame {
    t += 1
    if t % 7 == 0 { emit ping }
  }
  on ping {
    yield
    s2 += 30
    yield
    s2 += 1
    h += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_handler_yields() {
    must_agree("rv167-handler-yield", HANDLER_YIELD, &ticks(24));
}

/// One task run at once by two owners (a scene's main trail and a single
/// actor's), its locals and range end in its one static frame.
const TWO_OWNERS_TASK: &str = r#"game TwoOwnersTask { target: dmg, edition: 1 }
var t: u8 = 0
var s1: u16 = 0
var s2: u16 = 0
task walk(id: u8, n: u8) {
  let base = id * 10
  for i in 0..n {
    yield
    if id == 1 { s1 += base as u16 + i as u16 } else { s2 += base as u16 + i as u16 }
  }
}
actor A 8x8 {
  loop {
    await walk(2, 4)
    yield
  }
}
scene S {
  every frame { t += 1 }
  spawn A()
  loop {
    await walk(1, 3 + t % 3)
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_one_task_run_by_two_owners() {
    crate::rv114_probes::agrees_or_is_refused(
        "rv167-two-owners-task",
        TWO_OWNERS_TASK,
        &ticks(40),
        "the backend does not lower",
    );
}

/// A computed `wait n` (Errata 156) as the first wait of a handler an
/// `emit` enters ahead of the walk (so K8's raise adds 1 to its timer),
/// in a scene and in each member of a pool, the count a `u8` var and a
/// pooled member's field.
const RAISED_COMPUTED_WAIT: &str = r#"game RaisedWait { target: dmg, edition: 1 }
var t: u8 = 0
var k: u8 = 1
var s: u16 = 0
var p1: u16 = 0
var p2: u16 = 0
actor K 8x8 {
  id: u8 = 0
  on ping {
    wait id + k
    if id == 1 { p1 += t as u16 } else { p2 += t as u16 }
  }
}
pool ks: K[2]
scene S {
  every frame {
    t += 1
    if t % 6 == 0 {
      k = t % 4 + 1
      emit ping
    }
  }
  on ping {
    wait k
    s += t as u16
  }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv167_a_raised_handlers_computed_wait() {
    must_agree("rv167-raised-wait", RAISED_COMPUTED_WAIT, &ticks(40));
}
