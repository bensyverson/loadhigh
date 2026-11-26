//! Leaf 8jXhZR: a script's locals live across a wait (06 ▸ Trails;
//! patterns.md Errata 157): a local some wait separates from a later use
//! of it is kept where its owner keeps state across waits, a hidden field
//! of the owner's slot (each slot of a pool its own) or of its scene's
//! record; `if let` in a script; a wait inside a range `for`'s body, its
//! binder and computed end held the same way; and calls passing a record
//! and a vector through a callee's frame. Built through gbcli and
//! compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// Locals read and written after waits: a scene's scalar and record
/// locals, a `var` stepped across two waits, and a pooled actor's locals,
/// each slot's its own.
const ACROSS: &str = r#"game Across { target: dmg, edition: 1 }
record Pair { a: u8 = 1, b: i16 = -3 }
var t: u8 = 0
var out: u16 = 0
var sum: i16 = 0
var k1: u8 = 0
var k2: u8 = 0
actor K 8x8 {
  id: u8 = 0
  loop {
    let k = id * 3 + t
    var w: u8 = k
    wait 2
    w += 1
    yield
    if id == 1 { k1 = k + w } else { k2 = k + w }
  }
}
pool ks: K[2]
scene S {
  every frame { t += 1 }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  loop {
    let n = t * 2
    let p = Pair(a: t, b: -7)
    var c: u16 = 5
    wait 3
    c += n as u16
    yield
    out = c + p.a as u16
    sum = p.b + n as i16
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_locals_live_across_waits_agree_with_the_interpreter() {
    must_agree("frames-across", ACROSS, &ticks(24));
}

/// `if let` of an optional reference in a scene's script and in an
/// actor's, the binder (a temporary, or kept across a wait inside the
/// `if`'s body) stored into a `var`, and an `else` taken while the pool
/// is empty. Reading a field through the binder in a script is still
/// refused ("a field of another actor": open question 808).
const IF_LET: &str = r#"game IfLetScript { target: dmg, edition: 1 }
var hits: u8 = 0
var none_seen: u8 = 0
var last: u8 = 0
var seen: Foe? = none
var t: u8 = 0
actor Foe 8x8 {
  hp: u8 = 4
  loop { hp += 1; yield }
}
pool foes: Foe[1]
fn first_foe() -> Foe? {
  for f in foes { return f }
  return none
}
actor Seeker 8x8 {
  loop {
    if let f = first_foe() {
      hits += 1
      yield
      seen = f
    } else {
      none_seen += 1
    }
    yield
  }
}
scene S {
  every frame { t += 1 }
  spawn Seeker()
  wait 3
  spawn Foe() in foes
  loop {
    if let f = first_foe() {
      seen = f
      wait 2
      seen = f
      last += 1
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_if_let_in_scripts_agrees_with_the_interpreter() {
    must_agree("frames-if-let", IF_LET, &ticks(24));
}

/// A range `for` whose body waits, in a scene's script and an actor's,
/// to a computed end: the binder and the end live across the wait.
const RANGE_WAIT: &str = r#"game RangeWait { target: dmg, edition: 1 }
var t: u8 = 0
var seen: u16 = 0
var steps: u8 = 0
var last: u8 = 0
actor K 8x8 {
  loop {
    let top = t % 4 + 1
    for i in 0..top {
      yield
      steps += i
    }
    yield
  }
}
scene S {
  every frame { t += 1 }
  spawn K()
  loop {
    let n = t % 5
    for i in 1..=n {
      wait 2
      seen += i as u16
      last = i
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wait_inside_a_range_for_in_a_script_agrees_with_the_interpreter() {
    must_agree("frames-range-wait", RANGE_WAIT, &ticks(40));
}

/// A range `for` whose body waits in a task, to a computed end.
const RANGE_TASK: &str = r#"game RangeTaskEnd { target: dmg, edition: 1 }
var t: u8 = 0
var seen: u16 = 0
task walk(n: u8) {
  for i in 0..n {
    yield
    seen += i as u16
  }
}
scene S {
  every frame { t += 1 }
  loop {
    await walk(t % 4 + 1)
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wait_inside_a_range_for_to_a_computed_end_in_a_task_agrees() {
    must_agree("frames-range-task", RANGE_TASK, &ticks(40));
}

/// Calls passing a record and a vector by value, and a record by `&`:
/// the callee reads them through its frame.
const COMPOSITE_ARGS: &str = r#"game CompositeArgs { target: dmg, edition: 1 }
record Box { w: u8 = 2, h: u8 = 3, d: i8 = -1 }
var t: u8 = 0
var area: u16 = 0
var dx: px = 0
var grown: u8 = 0
fn area_of(b: Box) -> u16 { return b.w as u16 * b.h as u16 }
fn across(v: v2) -> px { return v.x - v.y }
proc grow(inout b: Box, by: u8) { b.w += by }
scene S {
  keep: Box = Box()
  loop {
    let b = Box(w: t % 7, h: 4, d: 1)
    area = area_of(b)
    dx = across((t as px, 3))
    grow(&keep, 1)
    grown = keep.w
    t += 1
    yield
  }
}
start S
"#;

#[test]
fn calls_passing_a_record_and_a_vector_agree_with_the_interpreter() {
    must_agree("frames-composite-args", COMPOSITE_ARGS, &ticks(12));
}

/// A menu's `.Pick(i)` binder, an `if let` binder and a `guard let` binder
/// each read after a wait (paint DX: this checked and ran on the
/// interpreter, then `ldh build` refused it): kept in the scene's record
/// across the wait, as a `let`'s local is.
const BINDERS: &str = r#"game Binders { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let m = await menu ["ONE", "TWO", "THREE"] at (4, 14)
    match m {
      .Pick(i) => {
        wait 4
        a = a *% 4 +% i
      }
      .Back => { a +%= 100 }
    }
    let n = await menu ["ONE", "TWO", "THREE"] at (4, 14)
    if let .Pick(j) = n {
      yield
      b = b *% 4 +% j
    }
    let o = await menu ["ONE", "TWO", "THREE"] at (4, 14)
    guard let .Pick(k) = o else {
      c +%= 100
      continue
    }
    wait 2
    c = c *% 4 +% k
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: a binder across a wait, three forms, one full-path build"]
fn prerelease_pattern_binders_live_across_waits_agree_with_the_interpreter() {
    let keys: Vec<(u32, &[&str])> = vec![
        (8, &["down"]),
        (16, &["a"]),
        (40, &["a"]),
        (56, &["down"]),
        (64, &["a"]),
        (88, &["b"]),
        (104, &["a"]),
    ];
    must_agree(
        "frames-binders",
        BINDERS,
        &crate::text_waits::input(140, &keys),
    );
}
