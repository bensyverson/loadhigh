//! ldh-gb's register-content tracking between pattern rows (track.rs;
//! patterns.md Errata 71, leaf 6VaFD7): an A1 prologue whose `HL` already
//! points into the record is stepped or dropped, and a byte a register
//! already holds is not loaded or stored again. The probes are programs
//! whose results depend on what the tracker must forget: a field read
//! after a call that writes it, after a loop's back edge, after a store
//! through a reference to the same record, after a store to another slot,
//! and a temporary across a call; each is built and run against the
//! interpreter.

use crate::built_roms::lowered;
use crate::rv114_probes::{must_agree, ticks};

/// The code of the script whose section is named for `owner`, up to the
/// next section.
fn section(asm: &str, owner: &str) -> String {
    let at = asm
        .find(&format!(":{owner}\", ROMX"))
        .unwrap_or_else(|| panic!("no section for {owner}"));
    let rest = &asm[at..];
    let end = rest[1..].find("\nSECTION").map_or(rest.len(), |e| e + 1);
    rest[..end].to_owned()
}

/// Three fields of one record read in a row, then a sum (whose `add`
/// overwrites the flags A1's `add` sets): the second and third reach
/// their bytes from the first's `HL` by `inc l`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_consecutive_fields_share_one_prologue() {
    let asm = lowered(
        "gbtrack-shape",
        r"game GbTrackShape { target: dmg, edition: 1 }
var w1: u8 = 0
var w2: u8 = 0
var w3: u8 = 0
var w4: u8 = 0
actor Box 8x8 {
  p: u8 = 1
  q: u8 = 2
  r: u8 = 3
  every frame {
    w1 = p
    w2 = q
    w3 = r
    w4 = w4 +% 3
  }
}
pool boxes: Box[2]
scene S {
  spawn Box() in boxes
  loop { yield }
}
start S
",
    )
    .expect("emits")
    .1;
    let code = section(&asm, "Box.every frame");
    assert_eq!(code.matches("\tld h, d\n").count(), 1, "{code}");
    assert_eq!(code.matches("\tinc l\n").count(), 2, "{code}");
}

/// What the tracker must forget, each a field or variable read again
/// after something changed it: a call that writes the field, a loop's
/// back edge, a store through a reference to the same record, a store to
/// another slot of the pool, and a temporary held across a call.
#[test]
fn what_the_tracker_forgets_agrees_with_the_interpreter() {
    must_agree(
        "gbtrack-forget",
        r"game GbTrackForget { target: dmg, edition: 1 }
var w1: u8 = 0
var w2: u8 = 0
var w3: u8 = 0
var w4: u8 = 0
var w5: u8 = 0
var w6: u8 = 0
var w7: i16 = 0
var k: u8 = 0
proc bump(b: Box) {
  b.n = b.n +% 7
  // A walk over a pool keeps a routine from being inlined.
  for o in boxes { k = k +% 1 }
}
proc poke(b: Box, v: u8) {
  b.m = v
}
fn tri(x: u8) -> i16 {
  var s: i16 = 0
  var j: u8 = 0
  while j < x max 8 {
    s = s +% (j as i16)
    j += 1
  }
  for o in boxes { s = s +% 1 }
  return s
}
actor Box 8x8 {
  n: u8 = 1
  m: u8 = 2
  t: i16 = 300
  every frame {
    w1 = n
    bump(self)
    w2 = n
    var i: u8 = 0
    while i < 3 max 3 {
      n = n +% 1
      w3 = n
      i += 1
    }
    m = 9
    let v = n
    poke(self, v)
    w4 = m
    w5 = m
    for o in boxes {
      o.m = o.m +% 1
    }
    w6 = m
    w7 = (t +% 1) +% tri(n & 7)
    t = t +% 11
  }
}
pool boxes: Box[2]
scene S {
  spawn Box(n: 3) in boxes
  spawn Box(n: 200, m: 7) in boxes
  loop { yield }
}
start S
",
        &ticks(30),
    );
}
