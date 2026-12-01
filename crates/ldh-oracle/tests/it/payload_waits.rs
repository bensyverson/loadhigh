//! An `on E(…)` payload binder read after a wait: the handler keeps the
//! value it was entered with, whatever later `emit`s (which a busy
//! handler ignores) write into the event's words.

use crate::rv114_probes::{must_agree, ticks};

/// A scene's handler and each slot of a pool keep their own binders, two
/// of them, one a vector, over emits made while they wait.
#[test]
fn binders_read_after_a_wait() {
    must_agree(
        "pw-scalar",
        r"game PayWait { target: dmg, edition: 1 }
event E(k: u8, at: v2)
var n: u16 = 0
var m: u16 = 0
var i: u8 = 0
actor T 8x8 {
  seen: u16 = 0
  on E(k, at) {
    wait 2 + (pos.x as u8) / 8
    seen +%= k as u16 *% 7 +% at.x as u16 +% at.y as u16
    m +%= seen
  }
  loop { yield }
}
pool ts: T[2]
scene S {
  on E(k, at) {
    n +%= k as u16
    wait 3
    n +%= k as u16 *% 100 +% at.y as u16
  }
  spawn T(pos: (0, 0)) in ts
  spawn T(pos: (8, 0)) in ts
  loop {
    i += 1
    emit E(i, (i as px, 3))
    yield
  }
}
start S
",
        &ticks(14),
    );
}

/// Records and arrays as payload, an array read at a computed index after
/// the wait, a loop whose back edge reads the binder, and a `when` guard.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_compound_binders_loops_and_guards() {
    must_agree(
        "pw-compound",
        r"game PayCompound { target: dmg, edition: 1 }
record R { a: u8, b: i16 }
event E(r: R, xs: u8[3])
event G(k: u8)
event H(xs: u8[4])
var n: i16 = 0
var m: u16 = 0
var h: u16 = 0
var i: u8 = 0
scene S {
  on E(r, xs) {
    wait 2
    n += r.b + r.a as i16
    for x in xs {
      n += x as i16
      yield
    }
  }
  on G(k) when k % 3 == 1 {
    repeat 3 {
      m +%= k as u16
      yield
    }
    m +%= k as u16 *% 10
  }
  on H(xs) {
    var j: u8 = 0
    while j < 4 max 4 {
      yield
      h +%= xs[j] as u16
      j += 1
    }
  }
  loop {
    i += 1
    emit E(R(a: i, b: i as i16 * 300), [i, i + 1, i + 2])
    emit G(i)
    emit H([i, i * 2, i * 3, i * 4])
    yield
  }
}
start S
",
        &ticks(16),
    );
}

/// A binder read only in a `race`'s later branch, in a `finally`, in a
/// `wait until`, and passed to a task that waits.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_binders_in_races_finallys_and_tasks() {
    must_agree(
        "pw-race",
        r"game PayRace { target: dmg, edition: 1 }
event E(k: u8)
event F(k: u8)
event W(k: u8)
var n: u16 = 0
var m: u16 = 0
var w: u16 = 0
var i: u8 = 0
task later(v: u8) {
  wait 2
  m +%= v as u16
}
scene S {
  on E(k) {
    yield
    race {
      wait 4
      n +%= 1
    } with {
      wait 2
      n +%= k as u16
    } finally {
      n +%= k as u16 *% 100
    }
  }
  on F(k) {
    await later(k)
    await later(k + 1)
  }
  on W(k) {
    wait until i >= k + 3
    w +%= k as u16 +% i as u16 *% 100
  }
  loop {
    i += 1
    emit E(i)
    emit F(i)
    emit W(i)
    yield
  }
}
start S
",
        &ticks(16),
    );
}

/// A reference as payload kept across the wait: an optional one to a kind
/// that is killed meanwhile, and one to a kind never killed.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_reference_binders_after_a_wait() {
    must_agree(
        "pw-ref",
        r"game PayRef { target: dmg, edition: 1 }
event E(t: T?, u: U)
var n: u16 = 0
var i: u8 = 0
actor T 8x8 {
  v: u8 = 1
  loop { yield }
}
actor U 8x8 {
  v: u8 = 5
  loop { v +%= 1; yield }
}
pool ts: T[2]
pool us: U[1]
scene S {
  on E(t, u) {
    wait 3
    if let a = t { n +%= a.v as u16 } else { n +%= 1000 }
    n +%= u.v as u16 *% 10
  }
  spawn U(pos: (0, 0)) in us
  loop {
    i += 1
    spawn T(pos: (0, 0), v: i) in ts
    if let u = us.first { emit E(ts.first, u) }
    yield
    if i % 3 == 0 { if let t = ts.first { kill t } }
    yield
  }
}
start S
",
        &ticks(20),
    );
}

/// A handler that emits its own event after its wait, overwriting the
/// payload words: each slot keeps the value it was entered with.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_handler_that_emits_its_own_event_after_waiting() {
    must_agree(
        "pw-self",
        r"game PaySelf { target: dmg, edition: 1 }
event E(k: u8)
var n: u16 = 0
var i: u8 = 0
actor T 8x8 {
  on E(k) {
    yield
    if k < 40 { emit E(k + 40) }
    n +%= k as u16
    yield
    n +%= k as u16 *% 3
  }
  loop { yield }
}
pool ts: T[2]
scene S {
  spawn T(pos: (0, 0)) in ts
  spawn T(pos: (8, 0)) in ts
  loop {
    i += 1
    if i % 4 == 1 { emit E(i) }
    yield
  }
}
start S
",
        &ticks(16),
    );
}

/// A union, an enum and text as payload, and a
/// `finally` that a kill's abort runs, each reading what the entry bound.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_other_payload_types_and_aborted_handlers() {
    must_agree(
        "pw-types",
        r#"game PayTypes { target: dmg, edition: 1 }
union Shape { Dot, Box(w: u8, h: u8) }
enum Col { red, green, blue }
event E(s: Shape, c: Col, name: text)
event K(k: u8)
var n: u16 = 0
var m: u16 = 0
var f: u16 = 0
var i: u8 = 0
actor T 8x8 {
  v: u8 = 1
  on K(k) {
    yield
    race {
      wait 40
    } with {
      wait 50
    } finally {
      f +%= k as u16 +% v as u16
    }
  }
  loop { yield }
}
pool ts: T[2]
scene S {
  on E(s, c, name) {
    wait 2
    match s {
      .Dot => { n +%= 1 }
      .Box(w, h) => {
        yield
        n +%= w as u16 *% 10 +% h as u16
      }
    }
    if c == Col.blue { n +%= 1000 }
    text "{name}" at (0, 0)
  }
  loop {
    i += 1
    spawn T(pos: (0, 0), v: i) in ts
    let c: Col = if i % 2 == 0 { Col.blue } else { Col.red }
    var s: Shape = .Box(i, i + 1)
    if i % 3 == 0 { s = .Dot }
    var name: text = "AB"
    if i % 2 == 0 { name = "CD" }
    emit E(s, c, name)
    emit K(i)
    yield
    if i % 4 == 0 { if let t = ts.first { kill t } }
    yield
  }
}
start S
"#,
        &ticks(30),
    );
}
