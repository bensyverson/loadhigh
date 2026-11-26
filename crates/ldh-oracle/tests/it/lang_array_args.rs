//! Leaf pxkDP6: a whole array as an argument on the ROM (03 ▸ Parameters;
//! patterns.md Errata 46, K2): passed read-only, to a `fn` or `proc`
//! without copying (by its address, as a record is), and to a task as a
//! copy into its frame, so a task reading it after a wait sees the value it
//! was given while the caller changes the array. Built through gbcli and
//! compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A `fn` reading its array parameter at constant and computed indexes,
/// given a constant table, a `var` array the caller changes between calls,
/// a literal with a computed element, and its own parameter passed on from
/// a `proc`; arrays of one- and two-byte elements; and an `inout` array
/// read at a computed index and written at a constant one.
const CALLS: &str = r#"game ArrayArgs { target: dmg, edition: 1 }
let T: u8[4] = [3, 5, 7, 11]
let W: i16[3] = [-300, 2, 1000]
var v: u8[4] = [1, 2, 3, 4]
var t: u8 = 0
var a: u16 = 0
var b: u16 = 0
var c: u16 = 0
var d: u16 = 0
var e: u8 = 0
var f: i16 = 0
var g: u8 = 0
fn total(xs: u8[4]) -> u16 {
  var s: u16 = 0
  for i in 0..4 { s += xs[i] as u16 }
  return s + (xs[0] as u16) * 100
}
fn pick(xs: u8[4], i: u8) -> u8 {
  return xs[i % 4]
}
fn wsum(ws: i16[3], k: u8) -> i16 {
  return ws[k % 3] + ws[2]
}
proc bump(inout xs: u8[4], i: u8) {
  xs[3] = xs[i % 4] +% 1
}
proc pass(xs: u8[4]) {
  d = total(xs)
  g = pick(xs, t + 1)
}
scene S {
  every frame {
    a = total(T)
    v[t % 4] = t
    b = total(v)
    c = total([t, 1, 2, t +% 3])
    pass(v)
    e = pick(T, t)
    f = wsum(W, t)
    bump(&v, t +% 2)
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_whole_array_arguments_agree_with_the_interpreter() {
    must_agree("array-args", CALLS, &ticks(12));
}

/// A task takes its array argument as a copy (03 ▸ Parameters): the scene
/// changes the `var` array while the task waits, and the task's reads
/// after the wait see the value it was given; a constant table too.
const TASK: &str = r#"game ArrayTask { target: dmg, edition: 1 }
let T: u8[3] = [9, 8, 7]
var v: u8[3] = [1, 2, 3]
var got: u8 = 0
var tab: u8 = 0
var t: u8 = 0
task hold(xs: u8[3], ys: u8[3]) {
  wait 2
  got = xs[0] + xs[t % 3]
  tab = ys[t % 3]
}
scene S {
  every frame {
    t += 1
    v[0] = t
    v[1] = t +% 1
    v[2] = t +% 2
  }
  loop {
    await hold(v, T)
    yield
  }
}
start S
"#;

#[test]
fn a_task_copies_its_array_argument_as_the_interpreter_does() {
    must_agree("array-task", TASK, &ticks(14));
}
