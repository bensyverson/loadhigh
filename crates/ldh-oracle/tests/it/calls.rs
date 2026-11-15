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
fn calls_through_frames_agree_with_the_interpreter() {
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
fn box_arithmetic_in_routines_agrees_with_the_interpreter() {
    must_agree("boxes", BOXES, &ticks(20));
}
