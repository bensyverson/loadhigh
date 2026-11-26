//! Leaf pxkDP6: `for i in a..b` and `a..=b` on the ROM (04 ▸ 3; ldh-interp
//! exec.rs ▸ range_step): both bounds read once, at entry, in the bounds'
//! one type, which is the binder's; the body runs while the next value is
//! below the end (at or below the last, for `..=`), so a range whose start
//! is at or past its end runs no time; `break` and `continue`. Built
//! through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// Ranges in a scene's handler: computed bounds, empty on some ticks; an
/// inclusive range ending at the type's maximum; a signed range across 0;
/// a bound the body writes, read once; `break` and `continue`; nested
/// ranges, the inner one's bounds from the outer binder; and a `u16`
/// range.
const SCRIPT: &str = r#"game Ranges { target: dmg, edition: 1 }
var t: u8 = 0
var n: u8 = 0
var sum: u16 = 0
var top: u16 = 0
var neg: i16 = 0
var once: u8 = 0
var brk: u8 = 0
var odd: u8 = 0
var tri: u16 = 0
var wide: u16 = 0
var lo: i8 = 0
scene S {
  every frame {
    n = t % 5
    sum = 0
    for i in 0..n { sum += i as u16 }
    top = 0
    for i in 250..=255 { top += i as u16 }
    for i in (255 - n)..=255 { top += 1 }
    lo = (n as i8) - 3
    neg = 0
    for i in lo..2 { neg += i as i16 }
    for i in 3..lo { neg += 100 }
    once = n
    for i in 0..once { once += 1 }
    brk = 0
    for i in 0..10 {
      if i == n + 2 { break }
      brk += 1
    }
    odd = 0
    for i in 1..=n {
      if i % 2 == 0 { continue }
      odd += i
    }
    tri = 0
    for i in 0..=n {
      for j in i..n { tri += 1 }
    }
    wide = 0
    for i in (300 as u16)..(300 + (n as u16) * 2) { wide += 1 }
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
fn ranges_in_a_script_agree_with_the_interpreter() {
    must_agree("range-script", SCRIPT, &ticks(16));
}

/// Ranges in a `fn` and a `proc`, the binder a frame local: a `return`
/// from inside the loop, a sum, and a range in a proc another proc calls
/// from inside its own range.
const ROUTINES: &str = r#"game RangeCalls { target: dmg, edition: 1 }
var t: u8 = 0
var a: u8 = 0
var b: u16 = 0
var c: u8 = 0
fn first_over(lim: u8, n: u8) -> u8 {
  for i in 0..n {
    if i * 3 > lim { return i }
  }
  return 255
}
fn sum_to(n: u8) -> u16 {
  var s: u16 = 0
  for i in 0..=n { s += i as u16 }
  return s
}
proc inner(k: u8) {
  for j in 0..k { c += 1 }
}
proc outer(n: u8) {
  for i in 0..n { inner(i) }
}
scene S {
  every frame {
    a = first_over(t, 6)
    b = sum_to(t % 9)
    c = 0
    outer(t % 5)
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_ranges_in_routines_agree_with_the_interpreter() {
    must_agree("range-calls", ROUTINES, &ticks(16));
}

/// A range whose body waits, in a task: the binder is the task frame's
/// local and the end a constant, so both hold across the wait; `break`
/// and `continue` in it.
const TASK: &str = r#"game RangeTask { target: dmg, edition: 1 }
var step: u8 = 0
var seen: u16 = 0
var t: u8 = 0
task walk(from: u8) {
  for i in from..9 {
    if i == 3 { continue }
    wait 2
    step = i
    seen += i as u16
    if i == 7 { break }
  }
}
scene S {
  every frame { t += 1 }
  loop {
    await walk(t % 3)
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_range_that_waits_in_a_task_agrees_with_the_interpreter() {
    must_agree("range-task", TASK, &ticks(40));
}
