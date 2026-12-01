//! A pooled kind whose record is past 128 bytes lies a page apart from its
//! neighbors (patterns.md §9: the stride is the next power of two), and
//! every walk of the pool steps by it.

use crate::rv114_probes::{must_agree, ticks};

/// `first`, `count`, `any`, `all` and a `for` with its index, over slots a
/// page apart, with fields at the record's far end.
#[test]
fn walks_over_slots_a_page_apart() {
    must_agree(
        "br-walks",
        r"game BigWalk { target: dmg, edition: 1 }
var n: u16 = 0
var m: u16 = 0
var k: u8 = 0
var i: u8 = 0
actor T 8x8 {
  cells: u8[200]
  v: u8 = 3
  loop {
    cells[199] += 1
    yield
  }
}
pool ts: T[3]
scene S {
  spawn T(pos: (0, 0), v: 3) in ts
  spawn T(pos: (8, 0), v: 4) in ts
  spawn T(pos: (16, 0), v: 5) in ts
  loop {
    if let t = ts.first { n += t.v as u16 + t.cells[199] as u16 }
    k = ts.count
    if any(ts, it.v == 5) { m += 1 }
    if all(ts, it.v > 3) { m += 100 }
    for (at, t) in ts { n += t.v as u16 * (at as u16 + 1) + t.cells[199] as u16 }
    i += 1
    if i == 3 { if let t = ts.first { kill t } }
    if i == 6 { spawn T(pos: (0, 8), v: 9) in ts }
    yield
  }
}
start S
",
        &ticks(10),
    );
}

/// A walk whose body waits keeps each member's generation across the wait,
/// and a member killed or spawned meanwhile is skipped, slots a page apart.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_waiting_walk_over_slots_a_page_apart() {
    must_agree(
        "br-wait",
        r"game BigWait { target: dmg, edition: 1 }
var n: u16 = 0
var i: u8 = 0
actor T 8x8 {
  cells: u8[130]
  v: u8 = 1
  loop { yield }
}
pool ts: T[4]
scene S {
  spawn T(pos: (0, 0), v: 1) in ts
  spawn T(pos: (8, 0), v: 2) in ts
  spawn T(pos: (16, 0), v: 3) in ts
  loop {
    for t in ts {
      n = n *% 7 +% t.v as u16
      yield
    }
    i += 1
    if i == 1 { spawn T(pos: (24, 0), v: 4) in ts }
    if i == 2 { if let t = ts[1] { kill t } }
    yield
  }
}
start S
",
        &ticks(24),
    );
}

/// A subscript, a pool parameter and a stored reference reach a slot past
/// the first, and a field at the end of its record.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_subscripts_parameters_and_references_to_big_slots() {
    must_agree(
        "br-refs",
        r"game BigRefs { target: dmg, edition: 1 }
var n: u16 = 0
var i: u8 = 0
var kept: T? = none
actor T 8x8 {
  cells: u8[236]
  v: u8 = 1
  loop {
    v += 1
    yield
  }
}
pool ts: T[2]
proc sum(of: pool T) {
  for t in of { n += t.v as u16 }
  if let t = of.first { n += t.cells[235] as u16 }
}
scene S {
  spawn T(pos: (0, 0), v: 10) in ts
  spawn T(pos: (8, 0), v: 20) in ts
  loop {
    if let t = ts[1] {
      t.cells[235] += 3
      n += t.cells[235] as u16 + t.v as u16
      kept = t
    }
    sum(ts)
    if let h = kept { n += h.v as u16 }
    i += 1
    if i == 4 { if let h = kept { kill h } }
    yield
  }
}
start S
",
        &ticks(8),
    );
}

/// A record of exactly a page, the widest the backend takes (ldh-lower
/// memory.rs), walked.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_record_of_exactly_a_page() {
    must_agree(
        "br-page",
        r"game BigPage { target: dmg, edition: 1 }
var n: u16 = 0
actor T 8x8 {
  cells: u8[239]
  v: u8 = 3
  loop {
    cells[238] += 1
    yield
  }
}
pool ts: T[2]
scene S {
  spawn T(pos: (0, 0), v: 3) in ts
  spawn T(pos: (8, 0), v: 4) in ts
  loop {
    if let t = ts.first { n += t.v as u16 + t.cells[238] as u16 }
    for t in ts { n += t.cells[238] as u16 }
    if let t = ts[1] { n += t.v as u16 }
    yield
  }
}
start S
",
        &ticks(6),
    );
}
