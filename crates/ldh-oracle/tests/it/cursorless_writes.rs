//! Issue eyaL6T: a computed write into an array a script or a call holds,
//! in a program that declares no array of records, no array inside a record
//! and no table, so nothing in its declarations says it needs the cursors
//! (indexed.rs). Each program here declares none, and the checker accepts
//! each; the ROM must build it and agree with the interpreter.

use std::collections::BTreeMap;

use ldh_gb::{BankPlan, Place, Unit};

use crate::banks_rom::{agrees, lowered};
use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// The issue's repro (review rvopt): a proc's local, written from a
/// top-level `let` at a computed index, stopped the lowering with "a table
/// with no cursors". Each pass keeps a constant element written before the
/// computed ones, which a forwarding pass must not read past them.
#[test]
fn a_procs_local_array_takes_computed_writes_from_a_constant() {
    must_agree(
        "cursorless-proc",
        r"game CursorlessProc { target: dmg, edition: 1 }
let B: u8[8] = [for i in 0..8: i + 10]
var blank: u8[8]
var out: u8[8]
var seen: u16 = 0
var n: u8 = 0
proc put(k: u8) {
  var buf: u8[8] = blank
  buf[0] = 5
  for i in 0..4 { buf[i + k % 4] = B[i * 2] }
  seen +%= buf[0] as u16
  buf[k % 8] +%= 3
  seen +%= buf[0] as u16 * 7
  out = buf
}
scene S {
  loop {
    put(n)
    n +%= 1
    yield
  }
}
start S
",
        &ticks(10),
    );
}

/// A `fn`'s local, and a local of two byte elements, each written at a
/// computed index with a value that is itself a computed read.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_fn_and_wide_element_locals() {
    must_agree(
        "cursorless-fn",
        r"game CursorlessFn { target: dmg, edition: 1 }
let W: u16[8] = [for i in 0..8: (i as u16) * 1000 + 7]
var blank: u16[8]
var from: u8[8] = [1, 2, 3, 4, 5, 6, 7, 8]
var seen: u16 = 0
var n: u8 = 0
fn mixed(k: u8) -> u16 {
  var buf: u16[8] = blank
  var small: u8[8] = from
  for i in 0..8 {
    buf[(i + k) % 8] = W[i]
    small[i] = from[(i + k) % 8]
    small[(i + 1) % 8] +%= small[i]
  }
  return buf[0] +% buf[7] +% small[k % 8] as u16
}
scene S {
  loop {
    seen +%= mixed(n)
    n +%= 3
    yield
  }
}
start S
",
        &ticks(10),
    );
}

/// A scene body's local, an actor body's and a task's, each kept across a
/// wait. The scene's and the actor's are read at constant indexes: a
/// computed read of one is not lowered yet, cursors or none, so neither is
/// a compound write.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_script_locals_across_waits() {
    must_agree(
        "cursorless-scripts",
        r"game CursorlessScripts { target: dmg, edition: 1 }
let B: u8[8] = [for i in 0..8: i * 3 + 1]
var blank: u8[8]
var seen: u16 = 0
var told: u16 = 0
var acted: u16 = 0
var n: u8 = 0
task fill() {
  var t: u8[8] = blank
  for i in 0..4 {
    t[i + n % 4] = B[i]
    wait 1
    told +%= t[n % 8] as u16 +% t[i] as u16
  }
}
actor A 8x8 {
  var own: u8[8] = blank
  loop {
    own[n % 8] = B[n % 7]
    own[(n + 3) % 8] = n
    acted +%= own[0] as u16 +% own[1] as u16 * 3 +% own[5] as u16 * 7
    yield
  }
}
scene S {
  spawn A()
  var kept: u8[8] = blank
  loop {
    kept[n % 8] = B[(n + 1) % 8]
    await fill()
    kept[(n + 2) % 8] = n
    seen +%= kept[0] as u16 +% kept[2] as u16 * 3 +% kept[5] as u16 * 7
    n +%= 1
    yield
  }
}
start S
",
        &ticks(24),
    );
}

/// An array field of the scene, read at constant indexes for the same
/// reason.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_scene_array_fields() {
    must_agree(
        "cursorless-fields",
        r"game CursorlessFields { target: dmg, edition: 1 }
let B: u8[8] = [for i in 0..8: i * 5 + 2]
var seen: u16 = 0
var n: u8 = 0
scene S {
  log: u8[8] = [for _ in 0..8: 0]
  loop {
    log[n % 8] = B[n % 8]
    log[(n + 5) % 8] = n
    seen +%= log[0] as u16 +% log[3] as u16 * 3 +% log[6] as u16 * 7
    n +%= 1
    yield
  }
}
start S
",
        &ticks(12),
    );
}

/// An `inout` array parameter written through its pointer, and a local's
/// element passed by `&`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_array_parameters_and_elements_by_address() {
    must_agree(
        "cursorless-params",
        r"game CursorlessParams { target: dmg, edition: 1 }
let B: u8[8] = [for i in 0..8: i * 7 + 3]
var tune: u8[8]
var blank: u8[8]
var seen: u16 = 0
var n: u8 = 0
proc stir(inout a: u8[8], k: u8) {
  a[k % 8] = B[(k + 2) % 8]
  a[(k + 1) % 8] +%= a[k % 8]
}
fn bump(inout x: u8) -> u8 {
  x +%= 1
  return x
}
proc go(k: u8) {
  var buf: u8[8] = blank
  stir(&buf, k)
  let got = bump(&buf[k % 8])
  seen +%= got as u16 +% buf[(k + 1) % 8] as u16
}
scene S {
  loop {
    stir(&tune, n)
    go(n)
    seen +%= tune[n % 8] as u16
    n +%= 1
    yield
  }
}
start S
",
        &ticks(10),
    );
}

/// Locals whose elements are arrays or records, where no declaration
/// outside the body says so.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_compound_locals() {
    must_agree(
        "cursorless-compound",
        r"game CursorlessCompound { target: dmg, edition: 1 }
record P { a: u8 = 1, b: u16 = 300 }
var seen: u16 = 0
var n: u8 = 0
proc go(k: u8) {
  var grid: u8[4][4] = [[0, 1, 2, 3], [4, 5, 6, 7], [8, 9, 10, 11], [12, 13, 14, 15]]
  var ps: P[3] = [P(), P(a: 2), P(b: 9)]
  grid[k % 4][(k + 1) % 4] = k
  grid[(k + 2) % 4][k % 4] +%= 5
  ps[k % 3].a = k
  ps[(k + 1) % 3].b +%= k as u16
  ps[(k + 2) % 3] = ps[k % 3]
  seen +%= grid[k % 4][(k + 1) % 4] as u16 +% ps[(k + 2) % 3].b +% ps[0].a as u16
}
scene S {
  loop {
    go(n)
    n +%= 1
    yield
  }
}
start S
",
        &ticks(10),
    );
}

/// A banked game with no cursors of its declarations' asking: the constant
/// read through the value cursor is kept where its reader can see it.
const BANKED: &str = r"game CursorlessBanked { target: dmg, edition: 1 }
let B: u8[64] = [for i in 0..64: (i * 3) as u8]
var some: u8[8]
var seen: u16 = 0
var k: u8 = 0
proc put(from: u8) {
  var buf: u8[8] = some
  buf[from % 8] = B[from]
  some = buf
}
scene S {
  loop {
    put(k % 48)
    seen +%= some[k % 8] as u16
    k +%= 5
    yield
  }
}
start S
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_banked_games_constant_read_through_a_late_cursor() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let p = lowered("cursorlessbanked", BANKED, true);
    let places: BTreeMap<_, _> = (0..p.scripts.len())
        .map(|s| (Unit::Script(s), Place::Bank(2)))
        .chain((0..p.routines.len()).map(|r| (Unit::Routine(r), Place::Bank(3))))
        .collect();
    let plan = BankPlan {
        scene_banks: vec![2],
        places,
        used: Vec::new(),
    };
    let asm = ldh_gb::emit_banked(&p, &plan).expect("banked assembly");
    let work = workdir("cursorless_writes", "banked");
    let Some(rom) = build(&bin, &work, "cursorlessbanked", &asm) else {
        return;
    };
    agrees(&bin, &work, "cursorlessbanked", BANKED, &p, &rom, 12);
}
