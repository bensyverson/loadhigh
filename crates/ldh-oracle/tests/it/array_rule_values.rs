//! Array rules as values and a spawn's arguments after computed defaults
//! (ldh-lower array_rules.rs, spawn_args.rs), each program compared with
//! the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// An assignment of a fill to a top-level array whose element calls a
/// `fn` that reads that array. The interpreter evaluates the whole rule,
/// then assigns (every element 2); a store-per-element loop would read
/// its own earlier stores (2, 3, 4, 5).
const ALIAS_FN: &str = r#"game RvAlias { target: dmg, edition: 1 }
var arr: u8[4] = [for i in 0..4: 1]
var a0: u8 = 0
var a1: u8 = 0
var a3: u8 = 0
fn first() -> u8 {
  return arr[0] + 1
}
scene S {
  arr = [for i in 0..4: first()]
  a0 = arr[0]
  a1 = arr[1]
  a3 = arr[3]
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_assigned_fill_reading_its_own_array() {
    must_agree("rule-values-alias-fn", ALIAS_FN, &ticks(3));
}

/// The same at power-on: a `var`'s fill whose `fn` reads another `var`
/// filled earlier, and its own.
const POWER_ON_FN: &str = r#"game RvPowerOn { target: dmg, edition: 1 }
var src: u8[3] = [for i in 0..3: 4]
fn peek() -> u8 {
  return src[0] + 1
}
var dst: u8[3] = [for i in 0..3: peek()]
var d0: u8 = 0
var d2: u8 = 0
scene S {
  d0 = dst[0]
  d2 = dst[2]
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_power_on_fill_reads_an_earlier_var() {
    must_agree("rule-values-power-fn", POWER_ON_FN, &ticks(2));
}

/// 256- and 300-element rules: `0..256` types as a `u8` range whose end
/// does not fit a `u8`; `0..300` a `u16`. Fills that do not fold, at
/// power-on and assigned.
const LONG: &str = r#"game RvLong { target: dmg, edition: 1 }
fn three() -> u8 {
  return 3
}
var b: u8[256] = [for i in 0..256: three()]
var z: u8[256] = [for i in 0..256: 0]
var b0: u8 = 0
var b255: u8 = 0
var z255: u8 = 0
var k: u8 = 0
scene S {
  b0 = b[0]
  b255 = b[255]
  z255 = z[255]
  loop {
    k += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rules_of_256_and_300_elements() {
    must_agree("rule-values-long", LONG, &ticks(4));
}

/// Nested rules in a `let` over both binders, folded; signed bounds; a
/// rule at a nonzero start that wraps in `u8` arithmetic of a fill.
const NESTED: &str = r#"game RvNested { target: dmg, edition: 1 }
let G: u8[2][3] = [for i in 0..2: [for j in 0..3: i * 3 + j]]
let S8: i8[4] = [for i in -2..2: i * 3]
var g12: u8 = 0
var g02: u8 = 0
var s0: i8 = 0
var s3: i8 = 0
var k: u8 = 0
scene S {
  loop {
    k += 1
    g12 = G[1][2]
    g02 = G[0][2]
    s0 = S8[0]
    s3 = S8[3]
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_nested_and_signed_rules() {
    must_agree("rule-values-nested", NESTED, &ticks(3));
}

/// Nested rules in a `let` whose inner element calls a `fn` of both
/// binders, so nothing folds.
const NESTED_FN: &str = r#"game RvNestedFn { target: dmg, edition: 1 }
fn at(i: u8, j: u8) -> u8 {
  return i * 3 + j
}
let G: u8[2][3] = [for i in 0..2: [for j in 0..3: at(i, j)]]
var g12: u8 = 0
var k: u8 = 0
scene S {
  loop {
    k += 1
    g12 = G[1][k % 3]
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_nested_rules_over_a_fn() {
    crate::rv114_probes::agrees_or_is_refused(
        "rule-values-nested-fn",
        NESTED_FN,
        &ticks(3),
        "array rule",
    );
}

/// A local fill of records from a `fn`, then one element's field
/// mutated: the other elements must not alias it.
const RECORDS: &str = r#"game RvRecords { target: dmg, edition: 1 }
record P { x: u8, y: u8 }
fn mk() -> P {
  return P(x: 2, y: 3)
}
var r0: u8 = 0
var r1: u8 = 0
var r2: u8 = 0
var y2: u8 = 0
scene S {
  var ps: P[3] = [for i in 0..3: mk()]
  ps[1].x = 9
  ps[2].y = 7
  r0 = ps[0].x
  r1 = ps[1].x
  r2 = ps[2].x
  y2 = ps[0].y
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_local_fill_of_records_is_distinct() {
    must_agree("rule-values-records", RECORDS, &ticks(2));
}

/// A field default's fill computed at the spawn, then mutated per actor;
/// a fill as a spawn argument on the late path (a computed default).
const FIELD_FILL: &str = r#"game RvFieldFill { target: dmg, edition: 1 }
var n: u8 = 0
var h0: u8 = 0
var h1: u8 = 0
var x0: u8 = 0
var x2: u8 = 0
fn three() -> u8 {
  return 3
}
proc bump() -> u8 {
  n += 1
  return n
}
actor K 8x8 {
  hist: u8[3] = [for i in 0..3: three() + 1]
  xs: u8[3] = [for i in 0..3: 1]
  c: u8 = bump()
  hist[1] = c
  h0 = hist[0]
  h1 = hist[1]
  x0 = xs[0]
  x2 = xs[2]
  loop { yield }
}
pool ks: K[2]
scene S {
  spawn K(xs: [for i in 0..3: three() + 1]) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_field_default_fill_and_fill_argument_on_the_late_path() {
    must_agree("rule-values-field-fill", FIELD_FILL, &ticks(3));
}

/// The late path inside a `for` over a pool and with a held reference:
/// after the spawn, the loop's member and the held reference must still
/// be the ones they were (wRefAt was overwritten by the stores).
const HELD: &str = r#"game RvHeld { target: dmg, edition: 1 }
var n: u8 = 0
var via: u8 = 0
var tot: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
fn twice(v: u8) -> u8 {
  return v * 2 + 1
}
actor J 8x8 {
  a: u8 = 0
  loop { yield }
}
actor K 8x8 {
  a: u8 = 0
  c: u8 = bump()
  loop { yield }
}
pool js: J[3]
pool ks: K[4]
scene S {
  spawn J(a: 10) in js
  spawn J(a: 20) in js
  for j in js {
    spawn K(a: twice(n)) in ks
    j.a += 1
    tot += j.a
  }
  let r = spawn J(a: 30) in js
  loop {
    if let q = r {
      spawn K(a: twice(n) + q.a) in ks
      q.a += 1
      via = q.a
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_late_spawn_keeps_a_held_reference_and_a_loop_member() {
    must_agree("rule-values-held", HELD, &ticks(4));
}

/// The late path for a spawn as a value whose argument reads a reference's
/// field, and a record argument.
const VALUE: &str = r#"game RvValue { target: dmg, edition: 1 }
record P { x: u8, y: u8 }
var n: u8 = 0
var got: u8 = 0
var gy: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
fn mk(v: u8) -> P {
  return P(x: v, y: v + 1)
}
actor K 8x8 {
  a: u8 = 0
  p: P = P(x: 0, y: 0)
  c: u8 = bump()
  loop { yield }
}
pool ks: K[3]
scene S {
  let r = spawn K(a: n + 1, p: mk(n)) in ks
  let s = spawn K(a: n + 1, p: mk(n + 4)) in ks
  if let q = r {
    if let t = s {
      got = q.a * 10 + t.a
      gy = t.p.y
    }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_late_spawn_as_a_value_with_a_record_argument() {
    must_agree("rule-values-value", VALUE, &ticks(3));
}

/// The late path when the spawner is the member its recycling spawn
/// replaces: the interpreter evaluates the argument with the spawner's
/// own old fields swapped back in (ldh-interp lifecycle.rs ▸ spawn_in,
/// replaced.rs), so `a: a + 1` reads the old `a` (5); evaluated after
/// Spawn_G wrote the new member's image into the same slot, it would read
/// the new member's `a` (0).
const SELF_REPLACED: &str = r#"game RvSelfRep { target: dmg, edition: 1 }
var n: u8 = 0
var got: u8 = 0
var seen: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
actor K 8x8 {
  a: u8 = 0
  c: u8 = bump()
  seen = a
  if a == 5 {
    spawn K(a: a + 1) in ks
  }
  loop { yield }
}
pool ks: K[1] recycle
scene S {
  spawn K(a: 5) in ks
  loop {
    for k in ks {
      got = k.a
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_late_spawn_by_the_member_it_replaces() {
    crate::rv114_probes::agrees_or_is_refused(
        "rule-values-self-rep",
        SELF_REPLACED,
        &ticks(4),
        "recycle",
    );
}

/// A local fill too long for one temporary per element, and a scene
/// field's default filled from a `fn`.
const WIDE_LOCAL: &str = r#"game RvWide { target: dmg, edition: 1 }
fn three() -> u8 {
  return 3
}
var l0: u8 = 0
var l39: u8 = 0
var l5: u8 = 0
scene S {
  var t: u8[40] = [for i in 0..40: three()]
  t[5] = 9
  l0 = t[0]
  l39 = t[39]
  l5 = t[5]
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_long_local_fill() {
    crate::rv114_probes::agrees_or_is_refused(
        "rule-values-wide",
        WIDE_LOCAL,
        &ticks(2),
        "temporar",
    );
}

/// A scene field's default filled from a `fn` (computed at the scene's
/// start), then mutated, and the scene started again.
const SCENE_FIELD: &str = r#"game RvSceneField { target: dmg, edition: 1 }
fn three() -> u8 {
  return 3
}
var h0: u8 = 0
var h1: u8 = 0
var h2: u8 = 0
var runs: u8 = 0
scene S {
  hist: u8[3] = [for i in 0..3: three()]
  runs += 1
  h0 = hist[0]
  h1 = hist[1]
  hist[2] = hist[2] + runs
  h2 = hist[2]
  yield
  if runs < 3 {
    goto S
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_field_fill() {
    must_agree("rule-values-scene-field", SCENE_FIELD, &ticks(6));
}

/// A `var`'s start reading a `let` rule kept in a cell, the `let` declared
/// after the `var`: the interpreter computes every `let` first.
const LET_AFTER: &str = r#"game RvLetAfter { target: dmg, edition: 1 }
fn sq(n: u16) -> u16 {
  return n * n
}
var v: u16 = SQ[3]
var w: u16[2] = [for i in 0..2: SQ[4]]
var w1: u16 = 0
let SQ: u16[6] = [for i in 0..6: sq(i) + 1]
scene S {
  w1 = w[1]
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_var_start_reads_a_later_let_rule() {
    must_agree("rule-values-let-after", LET_AFTER, &ticks(2));
}

/// A late argument that walks the pool being spawned into: the
/// interpreter's reserved slot is not yet live (lifecycle.rs ▸ spawn_in),
/// so the walk must not count the new member.
const POOL_WALK: &str = r#"game RvPoolWalk { target: dmg, edition: 1 }
var n: u8 = 0
var got: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
actor K 8x8 {
  a: u8 = 0
  c: u8 = bump()
  loop { yield }
}
pool ks: K[3]
fn members() -> u8 {
  var c: u8 = 0
  for k in ks {
    c += 1
  }
  return c
}
scene S {
  spawn K(a: 1) in ks
  yield
  let r = spawn K(a: members() * 10 + n) in ks
  if let q = r {
    got = q.a
  }
  loop { yield }
}
start S
"#;

#[test]
fn a_late_argument_walks_its_own_pool() {
    must_agree("rule-values-pool-walk", POOL_WALK, &ticks(3));
}

/// A late spawn as a value assigned to a field reached through a held
/// reference (its place may be addressed through wRefAt, which the late
/// stores overwrite).
const INTO_HELD_FIELD: &str = r#"game RvIntoHeld { target: dmg, edition: 1 }
var n: u8 = 0
var got: u8 = 0
var kid: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
actor K 8x8 {
  a: u8 = 0
  c: u8 = bump()
  loop { yield }
}
actor J 8x8 {
  b: u8 = 0
  child: K?
  loop { yield }
}
pool ks: K[3]
pool js: J[2]
scene S {
  let r = spawn J(b: 7) in js
  if let q = r {
    q.child = spawn K(a: n + 40) in ks
    got = q.b
    if let c = q.child {
      kid = c.a
    }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_late_spawn_stored_through_a_held_reference() {
    must_agree("rule-values-into-held", INTO_HELD_FIELD, &ticks(3));
}

/// The same with the spawner's own field as the place.
const INTO_OWN_FIELD: &str = r#"game RvIntoOwn { target: dmg, edition: 1 }
var n: u8 = 0
var got: u8 = 0
var kid: u8 = 0
proc bump() -> u8 {
  n += 1
  return n
}
actor K 8x8 {
  a: u8 = 0
  c: u8 = bump()
  loop { yield }
}
actor J 8x8 {
  b: u8 = 7
  child: K?
  child = spawn K(a: n + 40) in ks
  got = b
  if let c = child {
    kid = c.a
  }
  loop { yield }
}
pool ks: K[3]
pool js: J[2]
scene S {
  spawn J() in js
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_late_spawn_stored_in_the_spawners_field() {
    must_agree("rule-values-into-own", INTO_OWN_FIELD, &ticks(3));
}

/// Fills assigned in a script: 256 elements (the byte counter wraps), and
/// `u16` elements from a `fn` that reads the array being assigned.
const ASSIGNED_WIDE: &str = r#"game RvAssignedWide { target: dmg, edition: 1 }
var b: u8[256] = [for i in 0..256: 0]
var w: u16[3] = [for i in 0..3: 300]
var k: u8 = 0
var b0: u8 = 0
var b255: u8 = 0
var w2: u16 = 0
fn next() -> u8 {
  return b[255] + 1
}
fn wnext() -> u16 {
  return w[0] + 1
}
scene S {
  loop {
    k += 1
    b = [for i in 0..256: next()]
    w = [for i in 0..3: wnext()]
    b0 = b[0]
    b255 = b[255]
    w2 = w[2]
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_assigned_fills_of_256_and_of_wide_elements() {
    must_agree("rule-values-assigned-wide", ASSIGNED_WIDE, &ticks(4));
}
