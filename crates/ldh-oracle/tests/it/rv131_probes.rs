//! Review rv131's probes of commit d5963bf0 (Sokoban's forms: rings,
//! tasks, references, protocol walks, record equality, `u16` holes,
//! division, cell-16 maps): small programs built through gbcli and
//! compared with the interpreter tick by tick. A red probe is a finding.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// A record passed by value to a task arrives by its place's address
/// (calls.rs ▸ store_args, `one_place`), so a change to that place
/// during the task's wait shows through the parameter; the interpreter
/// copied the value at the `await`.
const TASK_RECORD_ALIAS: &str = r#"game TaskAlias { target: dmg, edition: 1 }
record P { a: u8, b: u8 }
var cur: P = P(a: 1, b: 2)
var out: u8 = 0
var outb: u8 = 0
task show(p: P) {
  wait 2
  out = p.a
  outb = p.b
}
scene S {
  every frame { cur.a += 1 }
  await show(cur)
  loop { yield }
}
start S
"#;

#[test]
fn rv131_a_record_passed_to_a_task_is_its_value_at_the_await() {
    must_agree("rv131-task-alias", TASK_RECORD_ALIAS, &ticks(8));
}

/// A scene field holding an optional reference, read by `if let` after
/// the actor was killed: the interpreter finds it dead (none). The ROM's
/// reference was the slot's address alone; since question 710 (a) it keeps
/// the slot's generation too, and must agree (patterns.md Errata 61).
const FIELD_REF_KILLED: &str = r#"game FieldRef { target: dmg, edition: 1 }
var hits: u8 = 0
var lifes: u8 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
proc look() {
  if let s = S.last {
    hits += 1
    lifes = s.life
  }
}
scene S {
  last: Shot?
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 { last = first_shot() }
    look()
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv131_a_scene_field_reference_to_a_killed_actor_agrees() {
    must_agree("rv131-field-ref", FIELD_REF_KILLED, &ticks(10));
}

/// A task holding a reference across its wait in a program with no
/// `kill`: a `recycle` pool's spawn replaces the referenced actor, which
/// the interpreter sees as dead and the ROM as the new one.
const TASK_REF_RECYCLED: &str = r#"game TaskRecycle { target: dmg, edition: 1 }
var seen: u8 = 0
var got: u8 = 0
var k: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[1] recycle
fn first_spark() -> Spark? {
  for s in sparks { return s }
  return none
}
task watch(s: Spark?) {
  wait 3
  if let x = s {
    seen += 1
    got = x.v
  }
}
scene S {
  spawn Spark(v: 5) in sparks
  every frame {
    k += 1
    if k == 2 { spawn Spark(v: 9) in sparks }
  }
  await watch(first_spark())
  loop { yield }
}
start S
"#;

/// Refused or agreeing until leaf aDB6to built the replacement; it must
/// agree now.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv131_a_task_reference_replaced_by_a_recycle_spawn_agrees() {
    must_agree("rv131-task-recycle", TASK_REF_RECYCLED, &ticks(8));
}

/// One handler's `await` site entered again while the first is still in
/// its wait.
const SAME_SITE_TWICE: &str = r#"game SameSite { target: dmg, edition: 1 }
var a: u8 = 0
var ends: u8 = 0
task glide(by: u8) {
  var i: u8 = 0
  while i < 5 max 1 {
    i += 1
    a += by
    wait 1
  }
  ends += 1
}
actor M 8x8 {
  c: u8 = 0
  on press a {
    c += 1
    await glide(c)
  }
}
scene S {
  spawn M()
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_one_await_site_entered_twice_agrees() {
    let input = r#"{"ticks": 20, "keys": [[2, ["a"]], [3, []], [5, ["a"]], [6, []]], "pokes": []}"#;
    must_agree("rv131-same-site", SAME_SITE_TWICE, input);
}

/// A ring of two in a scene with a second ring; pushes past full, pops
/// past empty, in a `fn`-less proc, at the wrap point.
const TWO_RINGS: &str = r#"game TwoRings { target: dmg, edition: 1 }
record V { x: u8, y: u16 }
var got: u16 = 0
var gx: u8 = 0
var e1: u8 = 0
var e2: u8 = 0
var g2: u8 = 0
proc take1() {
  let m = S.h.pop() else {
    e1 += 1
    return
  }
  got = m.y
  gx = m.x
}
proc take2() {
  let m = S.g.pop() else {
    e2 += 1
    return
  }
  g2 = m
}
scene S {
  h: ring<V, 2>
  g: ring<u8, 3>
  n: u8 = 0
  loop {
    n += 1
    if n % 3 != 0 { h.push(V(x: n, y: (n as u16) + 300)) } else { take1() }
    if n % 4 == 0 { take2() } else { g.push(n + 100) }
    if n % 5 == 0 { take1() }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_two_rings_in_one_scene_agree() {
    must_agree("rv131-two-rings", TWO_RINGS, &ticks(30));
}

/// Division and remainder by 0, 1 and of the maximum.
const DIVS: &str = r#"game Divs { target: dmg, edition: 1 }
var a: u16 = 65535
var b: u8 = 255
var d: u8 = 1
var q: u16 = 0
var r: u16 = 0
var q8: u8 = 0
var r8: u8 = 0
scene S {
  every frame {
    q = a / (d as u16)
    r = a % (d as u16)
    q8 = b / d
    r8 = b % d
    if d == 1 { d = 2 } else { if d == 2 { d = 255 } else { d = 1 } }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_division_by_one_and_of_the_max_agrees() {
    must_agree("rv131-divs", DIVS, &ticks(6));
}

/// `u16` holes at 0 and 65535, and a width narrower than the number.
const HOLES: &str = r#"game Holes { target: dmg, edition: 1 }
var z: u16 = 0
var m: u16 = 65535
var s: u8 = 7
scene S {
  text "{z}|{m}|{z:3}|{m:2}|{s:1}|{s:3}" at (0, 0)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_u16_holes_at_their_edges_agree() {
    must_agree("rv131-holes", HOLES, &ticks(4));
}

/// Record equality over nested records and an optional reference leaf.
const EQ: &str = r#"game Eq { target: dmg, edition: 1 }
record In { a: u8, w: u16 }
record Out { i: In, v: v2, b: bool }
var x: Out = Out(i: In(a: 1, w: 300), v: (1, 2), b: true)
var y: Out = Out(i: In(a: 1, w: 300), v: (1, 2), b: true)
var same: u8 = 0
var diff: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    n += 1
    if n == 2 { y.i.w = 556 }
    if n == 3 { y.i.w = 300 }
    if n == 4 { y.v = (1, 3) }
    if n == 5 { y.v = (1, 2) }
    if x == y { same += 1 }
    if x != y { diff += 1 }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_nested_record_equality_agrees() {
    must_agree("rv131-eq", EQ, &ticks(8));
}

/// A `Dir` times an `i8` scalar that is negative, and at -128.
const DIRMUL: &str = r#"game DirMul { target: dmg, edition: 1 }
var v: v2 = (0, 0)
var s: px = -128
var n: u8 = 0
scene S {
  every frame {
    n += 1
    if n == 1 { v = Dir.up * s }
    if n == 2 { v = Dir.left * s }
    if n == 3 { v = Dir.down * (s + 1) }
    if n == 4 { v = Dir.right * (0 - s - 1) }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_a_dir_times_a_negative_scalar_agrees() {
    must_agree("rv131-dirmul", DIRMUL, &ticks(6));
}

/// A `recycle` pool's spawn when full, with no task or reference.
const RECYCLE: &str = r#"game Recycle { target: dmg, edition: 1 }
var k: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[1] recycle
scene S {
  spawn Spark(v: 5) in sparks
  every frame {
    k += 1
    if k == 2 { spawn Spark(v: 9) in sparks }
  }
  loop { yield }
}
start S
"#;

/// Refused or agreeing until leaf aDB6to built the replacement; it must
/// agree now.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv131_a_recycle_spawn_when_full_agrees() {
    must_agree("rv131-recycle", RECYCLE, &ticks(6));
}

/// A walk over a protocol with three groups (a pool, a single kind,
/// another pool), and `any`
/// and `all` over an empty pool and a protocol whose groups are empty.
const WALKS: &str = r#"game Walks { target: dmg, edition: 1 }
protocol Tag { t: u8 }
var visits: u8 = 0
var last: u8 = 0
var any_e: bool = true
var all_e: bool = false
var any_p: bool = true
var all_p: bool = false
var n: u8 = 0
actor A: Tag 8x8 { t: u8 = 1 }
actor B: Tag 8x8 { t: u8 = 2 }
actor C: Tag 8x8 { t: u8 = 3 }
actor D: Tag 8x8 { t: u8 = 4 }
pool aps: A[2]
pool cs: C[2]
pool ds: D[2]
scene S {
  every frame {
    n += 1
    if n == 2 {
      spawn A(t: 10) in aps
      spawn A(t: 11) in aps
      spawn B(t: 20)
      spawn C(t: 30) in cs
    }
    if n == 200 { spawn D() in ds }
    visits = 0
    for x in Tag {
      visits += 1
      last = x.t
    }
    any_e = any(ds, it.t > 0)
    all_e = all(ds, it.t > 100)
    any_p = any(Tag, it.t > 25)
    all_p = all(Tag, it.t < 25)
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_protocol_walks_and_empty_sets_agree() {
    must_agree("rv131-walks", WALKS, &ticks(10));
}

/// A scene ended (by `goto` from a handler) while its script awaits a
/// task, then started again: the task's frame starts afresh.
const SCENE_ENDS_MID_AWAIT: &str = r#"game EndsMid { target: dmg, edition: 1 }
var a: u8 = 0
var ends: u8 = 0
var starts: u8 = 0
task glide(by: u8) {
  var i: u8 = 0
  while i < 6 max 1 {
    i += 1
    a += by
    wait 1
  }
  ends += 1
}
scene S {
  starts += 1
  on press a { goto S }
  await glide(starts)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_a_scene_ended_mid_await_agrees() {
    let input = r#"{"ticks": 24, "keys": [[3, ["a"]], [4, []]], "pokes": []}"#;
    must_agree("rv131-ends-mid", SCENE_ENDS_MID_AWAIT, input);
}

/// A single actor killed mid-await (by another's press) and spawned
/// again, awaiting again.
const KILLED_MID_AWAIT: &str = r#"game KilledMid { target: dmg, edition: 1 }
var a: u8 = 0
var ends: u8 = 0
var k: u8 = 0
task glide(by: u8) {
  var i: u8 = 0
  while i < 6 max 1 {
    i += 1
    a += by
    wait 1
  }
  ends += 1
}
actor M 8x8 {
  c: u8 = 0
  every frame {
    c += 1
    if c == 3 { kill }
  }
  await glide(c + 1)
  loop { yield }
}
scene S {
  spawn M()
  every frame {
    k += 1
    if k == 5 { spawn M(c: 4) }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_an_actor_killed_mid_await_agrees() {
    must_agree("rv131-killed-mid", KILLED_MID_AWAIT, &ticks(16));
}

/// A task awaiting a task that awaits a third, from two owners at once.
const NESTED: &str = r#"game Nested { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
task inner(by: u8) {
  var j: u8 = by
  wait 1
  a += j
  wait 1
  b += j
}
task mid(by: u8) {
  var k: u8 = by
  await inner(k)
  await inner(k + 1)
  a += k
}
task outer(by: u8) {
  await mid(by)
  await mid(by + 10)
}
actor M 8x8 {
  await outer(1)
  loop { yield }
}
scene S {
  spawn M()
  wait 2
  await outer(20)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_nested_tasks_from_two_owners_agree() {
    must_agree("rv131-nested", NESTED, &ticks(20));
}

/// `props_at` around and off the edges of a chosen `cell 16` map, read
/// through `map` and through a named map, each tick a column further.
const EDGES16: &str = r#"game Edges16 { target: dmg, edition: 1 }
tiles cells (wall, floor, target)
tileprops cells { solid: [wall], goal: [target] }
map m1 cell 16 legend { '#': wall, '.': target, ' ': floor } """
#. #
 # .
"""
map m2 cell 16 legend { '#': wall, '.': target, ' ': floor } """
.#
#.
.#
"""
let LEVELS: map[2] = [m1, m2]
var lv: u8 = 1
var s0: bool = false
var s1: bool = false
var s2: bool = false
var g0: bool = false
var g1: bool = false
var t1: bool = false
var x: i8 = -2
scene Level {
  map LEVELS[lv]
  every frame {
    s0 = props_at(map, x, -1).solid
    s1 = props_at(map, x, 0).solid
    s2 = props_at(map, x, 2).solid
    g0 = props_at(map, x, 1).goal
    g1 = props_at(m1, x, 1).goal
    if x >= 0 && x < 2 { t1 = tile_at(map, x, 1) == cells.target }
    x += 1
    if x > 5 {
      x = -2
      lv = 1 - lv
      goto Level
    }
  }
  loop { yield }
}
start Level
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_props_at_a_chosen_cell16_maps_edges_agrees() {
    must_agree("rv131-edges16", EDGES16, &ticks(30));
}

/// A ring of one item, and of 128 one-byte items, pushed past full and
/// popped past empty.
const RING_EDGES: &str = r#"game RingEdges { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var ea: u8 = 0
var eb: u8 = 0
proc take() {
  let x = S.one.pop() else {
    ea += 1
    return
  }
  a = x
}
proc take_big() {
  let y = S.big.pop() else {
    eb += 1
    return
  }
  b = y
}
scene S {
  one: ring<u8, 1>
  big: ring<u8, 128>
  n: u8 = 0
  loop {
    n += 1
    one.push(n)
    if n % 2 == 0 { one.push(n - 1) }
    if n % 3 == 0 {
      take()
      take()
    }
    if n < 132 { big.push(n) }
    if n >= 132 {
      take_big()
      take_big()
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_rings_of_one_and_of_128_agree() {
    must_agree("rv131-ring-edges", RING_EDGES, &ticks(150));
}

/// Wide formats and a `u8` hole with a width.
const WIDE: &str = r#"game Wide { target: dmg, edition: 1 }
var s: u8 = 7
var w: u16 = 1234
scene S {
  every frame {
    text "{s:12}|" at (0, 0)
    text "{w:9}|{w:4}|{w:3}" at (0, 1)
    s += 31
    w += 9999
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_wide_hole_formats_agree() {
    must_agree("rv131-wide", WIDE, &ticks(6));
}

/// Signed `/` and `%`, by a power of two and by a `var`.
const SIGNED_DIV: &str = r#"game SignedDiv { target: dmg, edition: 1 }
var s: i8 = -7
var d: i8 = 3
var q: i8 = 0
var r: i8 = 0
var q2: i8 = 0
var r2: i8 = 0
scene S {
  every frame {
    q = s / 2
    r = s % 2
    q2 = s / d
    r2 = s % d
    s += 3
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv131_signed_division_agrees_or_is_refused() {
    must_agree("rv131-signed-div", SIGNED_DIV, &ticks(5));
}

/// A signed remainder by a power of two alone (B7's `x % 2^k` row).
const SIGNED_REM: &str = r#"game SignedRem { target: dmg, edition: 1 }
var s: i8 = -7
var r: i8 = 0
var w: i16 = -9
var r16: i16 = 0
scene S {
  every frame {
    r = s % 4
    r16 = w % 8
    s += 3
    w += 5
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv131_a_signed_remainder_by_a_power_of_two_agrees() {
    must_agree("rv131-signed-rem", SIGNED_REM, &ticks(6));
}

/// `u16 / u16` with a divisor past 32767.
const BIG_DIV: &str = r#"game BigDiv { target: dmg, edition: 1 }
var a: u16 = 65535
var d: u16 = 32769
var q: u16 = 0
var r: u16 = 0
scene S {
  every frame {
    q = a / d
    r = a % d
    a -= 4097
    d += 3001
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_u16_division_by_a_large_divisor_agrees() {
    must_agree("rv131-big-div", BIG_DIV, &ticks(8));
}

/// Division, remainder, record equality and a vector sum in a pooled
/// kind's code (fields through `DE`) and through a protocol parameter.
const IN_KINDS: &str = r#"game InKinds { target: dmg, edition: 1 }
protocol Hot { v: u16 }
record Pr { a: u8, b: u8 }
var tot: u16 = 0
var eqs: u8 = 0
proc cool(h: Hot, by: u16) {
  h.v = h.v / by + h.v % 7
  h.pos += Dir.down * (1 as px)
}
actor M: Hot 8x8 {
  v: u16 = 60000
  w: u8 = 200
  p: Pr = Pr(a: 1, b: 2)
  every frame {
    w = w / 3 + w % 4
    cool(self, 3)
    tot += v / 1000
    if p == Pr(a: 1, b: w % 3) { eqs += 1 }
    p.b += 1
  }
}
pool ms: M[2]
scene S {
  spawn M() in ms
  spawn M(v: 40000, w: 99) in ms
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: a built-ROM probe, review rv131 (0.1 to 0.5 s each)"]
fn prerelease_rv131_division_and_equality_in_pooled_kind_code_agree() {
    must_agree("rv131-in-kinds", IN_KINDS, &ticks(8));
}

/// A task holding a reference inside a record parameter, in a program
/// that kills: tasks.rs's `holds_ref` reads only the parameters' and
/// locals' own types, so a record with a reference leaf passes it.
const TASK_RECORD_REF: &str = r#"game TaskRecRef { target: dmg, edition: 1 }
record Hold { who: Shot?, n: u8 }
var seen: u8 = 0
var life_seen: u8 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 2 { kill }
  }
}
pool shots: Shot[1]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
proc peek(h: Hold) {
  if let x = h.who { life_seen = x.life + 10 }
}
task watch(h: Hold) {
  wait 4
  if h.who != none { seen += 1 }
  peek(h)
}
scene S {
  spawn Shot() in shots
  yield
  await watch(Hold(who: first_shot(), n: 1))
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv131_a_task_holding_a_reference_in_a_record_agrees_or_is_refused() {
    agrees_or_is_refused(
        "rv131-task-rec-ref",
        TASK_RECORD_REF,
        &ticks(10),
        "a task holding a reference to an actor",
    );
}

/// Leaf Xzv78R: a `v2` passed by value to a task is its value at the
/// `await` too (F1's vector case).
const TASK_VECTOR_ALIAS: &str = r#"game TaskVec { target: dmg, edition: 1 }
var cur: v2 = (1, 2)
var out: px = 0
task show(p: v2) {
  wait 2
  out = p.x + p.y
}
scene S {
  every frame { cur.x += 1 }
  await show(cur)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv131_a_vector_passed_to_a_task_is_its_value_at_the_await() {
    must_agree("rv131-task-vec", TASK_VECTOR_ALIAS, &ticks(6));
}

/// Leaf Xzv78R: signed `i16` `/` and `%` with negative divisors, and
/// `-128 / 1`.
const SIGNED_DIV16: &str = r#"game SignedDiv16 { target: dmg, edition: 1 }
var s: i16 = -1000
var d: i16 = -7
var q: i16 = 0
var r: i16 = 0
var m: i8 = -128
var q8: i8 = 0
var r8: i8 = 0
scene S {
  every frame {
    q = s / d
    r = s % d
    q8 = m / 1
    r8 = m % -3
    s += 377
    d += 3
    if d == 0 { d = 1 }
    m +%= 41
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv131_signed_i16_division_agrees() {
    must_agree("rv131-signed-div16", SIGNED_DIV16, &ticks(8));
}
