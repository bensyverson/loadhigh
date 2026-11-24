//! Leaf nKrsTG: K1 and K2 (patterns.md §7), as std.platformer's kernels
//! use them: a `proc` or `fn` called through its static frame, with a
//! scalar copied in, an `inout` vector and record, a constant record and a
//! field's record by address, an actor by address, nested calls, a `fn`'s
//! scalar and record values, frame locals, and a scene field written from
//! a callee. Built through gbcli and compared with the interpreter.

use crate::rv114_probes::{must_agree, ticks};

const CALLS: &str = r"game Calls { target: dmg, edition: 1 }
record Tune { step: fx, cap: fx, n: u8 = 3 }
record St { grounded: bool = false, left: u8 = 0 }
record Hit { ground: bool = false, cell: u8 = 0 }
let TUNE = Tune(step: 0.25, cap: 1.5)
var calls: u8 = 0
var last: u8 = 0
var cells: u8 = 0
fn double(x: u8) -> u8 { return x + x }
fn cell_of(p: i16) -> i16 { return p >> 3 }
fn capped(v: fx, k: Tune) -> fx {
  if v > k.cap { return k.cap }
  return v
}
proc speed_up(inout vel: vel2, k: Tune) {
  vel.x = capped(vel.x + k.step, k)
  calls += 1
}
proc count(inout st: St, k: Tune) {
  let before = st.left
  st.left = before + k.n
  if st.left > 20 { st.left = 0; st.grounded = !st.grounded }
}
fn probe(pos: v2, n: u8) -> Hit {
  var h = Hit()
  h.cell = cell_of(pos.x as i16) as u8
  h.ground = n > 10
  return h
}
proc mark(a: A) {
  a.flip = !a.flip
  Main.flips += 1
}
actor A 8x8 {
  vel: vel2 = (0, 0)
  st: St = St()
  every frame {
    speed_up(&vel, TUNE)
    pos.x += vel.x
    count(&st, TUNE)
    last = double(st.left)
    let hit = probe(pos, st.left)
    if hit.ground { cells = hit.cell }
    if st.grounded { mark(self) }
  }
}
scene Main {
  flips: u8 = 0
  spawn A()
  loop { yield }
}
start Main
";

/// Forty ticks: `count` wraps `st.left` twice and flips `grounded`, so
/// `mark` runs on some ticks and not others, and `capped` clamps.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_calls_through_frames_agree_with_the_interpreter() {
    must_agree("calls", CALLS, &ticks(40));
}

/// std.platformer's box arithmetic in routines: `ceil` and `floor` of a
/// `px`, casts between `px`, `i16`, `u16` and `u8`, constant shifts, and a
/// `while … max` loop in a callee, each long chain fitting the eight
/// bytes of temporaries.
const BOXES: &str = r"game Boxes { target: dmg, edition: 1 }
record Body { box_x: u8 = 2, box_w: u8 = 12, box_h: u8 = 15 }
let K = Body()
var out: i16 = 0
var cnt: u8 = 0
var fl: px = 0
var sh: i16 = -100
fn box_left(pos: v2, k: Body) -> i16 { return (pos.x as i16) + (k.box_x as i16) }
fn box_right(pos: v2, k: Body) -> i16 { return (ceil(pos.x) as i16) + (k.box_x as i16) + (k.box_w as i16) - 1 }
fn cell_start(c: i16) -> i16 { return c << 3 }
fn cell_of(p: i16) -> i16 { return p >> 3 }
fn span_cells(n: u8) -> u8 { return ((((n as u16) + 7) >> 3) as u8) + 1 }
proc walk(k: Body) {
  var c: i16 = 0
  while c <= 1 max span_cells(k.box_w) {
    cnt += 1
    c += 1
  }
}
actor A 8x8 {
  every frame {
    pos.x += 0.75
    out = box_right(pos, K) - box_left(pos, K)
    fl = floor(pos.x) + ((cell_start(2) - out) as px)
    sh = cell_of(sh) - 1
    walk(K)
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_box_arithmetic_in_routines_agrees_with_the_interpreter() {
    must_agree("boxes", BOXES, &ticks(20));
}

/// A typed top-level `let` of a number read where a value is: the
/// platformer's `coins == COINS` in a proc, and in a script's compare and
/// sum.
const CONSTS: &str = "game Consts { target: dmg, edition: 1 }
let COINS: u8 = 8
let STEP: fx = 0.5
var coins: u8 = 0
var done: u8 = 0
var x: fx = 0
proc take(n: u8) {
  coins += n
  if coins == COINS { done += 1 }
}
scene Main {
  loop {
    take(1)
    x += STEP
    if coins > COINS { coins = 0 }
    yield
  }
}
start Main
";

/// std.platformer's `move_x` stores
/// `ceil(pos.x) - ((edge - cell_start(c) + 1) as px)` through an `inout`
/// place: the right side needs more of the eight temporary bytes than the
/// left, so it is computed first.
const DEEP: &str = "game Deep { target: dmg, edition: 1 }
var edge: i16 = 21
var c: i16 = 1
var y: px = 0
fn cell_start(n: i16) -> i16 { return n << 3 }
proc snap(inout pos: v2, e: i16, at: i16) {
  pos.x = ceil(pos.x) - ((e - cell_start(at) + 1) as px)
  y = floor(pos.y) + ((cell_start(at + 1) - e) as px)
}
actor A 8x8 {
  every frame {
    pos.x += 0.75
    pos.y += 0.5
    snap(&self.pos, edge, c)
    edge += 1
    if edge > 40 { edge = 21 }
  }
}
scene Main {
  spawn A()
  loop { yield }
}
start Main
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_sum_whose_right_side_is_deeper_agrees_with_the_interpreter() {
    must_agree("deep", DEEP, &ticks(30));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_top_level_lets_of_numbers_agree_with_the_interpreter() {
    must_agree("consts", CONSTS, &ticks(30));
}

/// Kinds spawned only through calls (review rv129 F1): `C` from an
/// inlined proc, `D` from an awaited task, `E` from an inlined proc that
/// kind `B`'s code calls, all in the second scene: each is held by the
/// scene whose code makes the call, and walked there.
const SPAWN_CALLS: &str = r"game SpawnCalls { target: dmg, edition: 1 }
var c: u8 = 0
var d: u8 = 0
var e: u8 = 0
actor C 8x8 {
  loop {
    c += 1
    yield
  }
}
actor D 8x8 {
  every frame { d += 1 }
}
actor E 8x8 {
  loop {
    e += 2
    yield
  }
}
proc make_c() {
  spawn C()
}
proc make_e() {
  spawn E()
}
task make_d() {
  wait 2
  spawn D()
}
actor B 8x8 {
  wait 1
  make_e()
  loop { yield }
}
scene Level {
  wait 3
  goto Away
}
scene Away {
  make_c()
  spawn B()
  await make_d()
  loop { yield }
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_kinds_spawned_through_calls_agree_with_the_interpreter() {
    must_agree("spawn-calls", SPAWN_CALLS, &ticks(16));
}

/// A `guard let` spawn in a K1 routine (a proc with a parameter), which
/// the routine's refusal of a spawn statement does not cover: the kind is
/// held by the caller's scene, and the routine writes through the
/// reference.
const ROUTINE_GUARD: &str = r"game RoutineGuard { target: dmg, edition: 1 }
var c: u8 = 0
actor C 8x8 {
  k: u8 = 0
  loop {
    c += k
    yield
  }
}
proc make(by: u8) {
  guard let r = spawn C() else { return }
  r.k = by
}
scene Level {
  wait 3
  goto Away
}
scene Away {
  make(3)
  loop { yield }
}
start Level
";

#[test]
fn a_guard_let_spawn_in_a_routine_agrees_with_the_interpreter() {
    must_agree("routine-guard", ROUTINE_GUARD, &ticks(12));
}
