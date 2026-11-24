//! Leaf lhXfi7: `repeat N { … }` on the ROM (04 §5: N evaluated once at
//! entry, the body run N times, none for N at most 0). A body that never
//! waits counts in a temporary; one that waits counts in a hidden field of
//! its owner's slot (each pooled slot its own), or in a task's frame.
//! Built through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// Bodies that never wait: constant counts, nested repeats, a count from
/// an expression read once at entry (the body changes what it read), a
/// signed count at or below 0, `break` and `continue`, and a repeat in a
/// `fn` and a `proc` called from one.
const PLAIN: &str = r#"game RepPlain { target: dmg, edition: 1 }
var n: u8 = 0
var m: u16 = 0
var k: u8 = 2
var s: i8 = -1
var z: i16 = 0
var b: u8 = 0
var c: u8 = 0
var f: u8 = 0
fn tri(x: u8) -> u8 {
  var t: u8 = 0
  repeat x { t += x }
  return t
}
proc bump() {
  repeat 2 { f += tri(3) }
}
scene S {
  every frame {
    repeat 3 { n += 1 }
    repeat 2 {
      repeat k { m += 1 }
    }
    repeat k + 1 { k += 1 }
    repeat s { n +%= 100 }
    repeat z { n += 100 }
    repeat 10 {
      b += 1
      if b % 4 == 0 { break }
    }
    repeat 6 {
      if c % 2 == 0 {
        c += 1
        continue
      }
      c += 3
    }
    bump()
    k -= 3
    s +%= 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_repeat_that_never_waits_agrees_with_the_interpreter() {
    must_agree("rep-plain", PLAIN, &ticks(12));
}

/// The scroller's Lift: `repeat 2 { … repeat steps { … yield } }` in a
/// pooled actor, the inner count a local computed each pass, two slots
/// spawned on different ticks so each keeps its own counters; a timed
/// wait and a `wait until` inside a repeat; and a scene's repeat that
/// waits.
const WAITING: &str = r#"game RepWait { target: dmg, edition: 1 }
var t: u8 = 0
var done: u8 = 0
var u: u8 = 0
actor Lift 8x8 {
  dx: i16 = 3
  steps_seen: u8 = 0
  loop {
    repeat 2 {
      let steps = abs(dx) * 2
      steps_seen = steps as u8
      repeat steps {
        pos.x += 1
        yield
      }
      dx = -dx
    }
    dx += 1
  }
}
pool lifts: Lift[3]
actor Timer 8x8 {
  count: u8 = 0
  repeat 3 {
    wait 4
    count += 1
  }
  repeat 2 {
    wait until t % 5 == 0
    count += 10
    yield
  }
  done = 1
}
scene S {
  spawn Lift(pos: (10, 20)) in lifts
  spawn Timer()
  yield
  yield
  spawn Lift(pos: (30, 40), dx: 2) in lifts
  repeat 4 {
    u += 1
    wait 3
  }
  loop {
    t += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_repeat_that_waits_agrees_with_the_interpreter() {
    must_agree("rep-wait", WAITING, &ticks(70));
}

/// A repeat that waits inside a task, its counter in the task's frame,
/// and the task awaited from two sequential sites; then a repeat in each
/// branch of a `race`, the second winning.
const TASK: &str = r#"game RepTask { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
task pulse(times: u8, by: u8) {
  repeat times {
    a += by
    wait 2
  }
}
scene S {
  await pulse(3, 1)
  b = 1
  await pulse(2, 10)
  b = 2
  race {
    repeat 9 {
      b += 1
      wait 2
    }
  } with {
    repeat 2 {
      a += 100
      wait 3
    }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_repeat_that_waits_in_a_task_agrees_with_the_interpreter() {
    must_agree("rep-task", TASK, &ticks(30));
}

/// An `emit`-entered handler whose first wait is a `yield` inside a
/// `repeat` (first_waits reads a repeat as a loop that may run no time),
/// entered ahead of the walk and again while it waits; it replaces
/// ldh-lower's `repeat_is_refused_by_name`, which held that the shape
/// facts never saw a `repeat` lowered.
const EMITTED: &str = r#"game RepEmit { target: dmg, edition: 1 }
var n: u8 = 0
var m: u8 = 0
scene S {
  on press a { emit go }
  on go {
    repeat 2 { yield }
    n +%= 1
  }
  loop {
    m +%= 1
    yield
  }
}
start S
"#;

#[test]
fn a_repeat_first_in_an_emitted_handler_agrees_with_the_interpreter() {
    must_agree(
        "rep-emit",
        EMITTED,
        r#"{"ticks": 20, "keys": [[3, ["a"]], [4, []], [5, ["a"]], [6, []], [12, ["a"]], [13, []]], "pokes": []}"#,
    );
}

/// Calls never wait (a `proc` that reaches a wait is D-PROC-WAITS), so a
/// loop whose body calls one counts as one that never waits (review rv148,
/// ldh-lower waits.rs): a `repeat` and a `while` around calls in a `proc`,
/// a call's value assigned and bound in one, and an `every N` whose body
/// is a call, which was refused as a body that waits.
const CALLS: &str = r#"game RepCalls { target: dmg, edition: 1 }
var n: u8 = 0
var w: u8 = 0
var e: u8 = 0
proc inc() { n +%= 1 }
fn dbl(x: u8) -> u8 { return x + x }
proc twice(k: u8) {
  var i: u8 = 0
  repeat k {
    inc()
    i = dbl(i) + 1
    let j = dbl(i)
    w +%= j
  }
  while i > 2 max 8 {
    inc()
    i = i / 2
  }
  w +%= i
}
proc tick_e() { e += 1 }
scene S {
  every frame { twice(3) }
  every 3 { tick_e() }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_loops_around_calls_never_wait() {
    must_agree("rep-calls", CALLS, &ticks(10));
}
