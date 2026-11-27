//! ldh-gb's pointer-prologue tracking (track/ind.rs; leaf nWdjSb) against
//! the interpreter: fields read and written through a pointer parameter,
//! several in a row, where `HL` is stepped from one field to the next.

use crate::rv114_probes::{must_agree, ticks};

/// Fields through `inout` parameters on a record array past 256 bytes,
/// whose elements cross a page, and on a small one that does not; a call
/// between two reads of the same record, and a write to its first field,
/// which the stepping must not carry over.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_pointer_reads_agree_with_the_interpreter() {
    must_agree(
        "gbtrack-pointer",
        r"game GbTrackPointer { target: dmg, edition: 1 }
record Item { a: u8 = 1, b: u8 = 2, c: u8 = 3, d: u8 = 4, e: i16 = 300, tail: u8[40] }
record Small { x: u8 = 5, y: u8 = 6, z: u8 = 7 }
var items: Item[8]
var smalls: Small[3]
var t: u8 = 0
var sum: u8 = 0
var got: u8 = 0
proc nudge(inout m: Item, k: u8) {
  m.a = m.a +% k
  m.b = m.b +% m.a
  m.e = m.e +% 3
  m.tail[k & 31] = m.a
  m.c = m.tail[(k + 1) & 31] +% m.d
  m.d = m.d +% m.c
}
proc twice(inout s: Small) {
  s.x = s.x +% s.y
  s.y = s.y +% s.z
  s.z = s.z +% s.x
  s.x = s.x +% 1
}
proc peek(inout m: Item) {
  let first = m.d
  nudge(&m, 2)
  got = first +% m.d +% m.a
}
scene S {
  every frame {
    let i = t & 7
    nudge(&items[i], t)
    twice(&smalls[t % 3])
    peek(&items[(t + 3) & 7])
    sum = sum +% got +% items[i].c +% smalls[t % 3].x
    t += 1
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}

/// Step 4.4 (Switches::reoffset): fields far apart in one record, read
/// and written through a pointer in turn, across an `if`, an `else` and a
/// loop, so `HL` steps from one far field to the other by `add` (with its
/// carry where the record may cross a page) and through the joins.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_far_fields_through_a_pointer_agree_with_the_interpreter() {
    must_agree(
        "gbtrack-pointer-far",
        r"game GbTrackPointerFar { target: dmg, edition: 1 }
record Big { lead: u8 = 2, a: u8 = 1, pad: u8[30], z: u8 = 9, tail: u8[20], w: u8 = 4 }
record Mid { x: u8 = 5, gap: u8[12], y: u8 = 6 }
var bigs: Big[6]
var mids: Mid[4]
var t: u8 = 0
var sum: u8 = 0
proc far(inout b: Big, k: u8) {
  b.z = b.z +% b.a
  if (k & 1) == 0 {
    b.a = b.a +% b.w
  } else {
    b.w = b.w +% b.z
  }
  b.z = b.z +% b.a
  for i in 0..3 {
    b.a = b.a +% b.z
    b.w = b.w +% 1
  }
  b.a = b.a +% b.w
  b.a = b.w +% b.z
}
proc mid(inout m: Mid, k: u8) {
  m.y = m.y +% m.x
  if k > 2 {
    m.x = m.x +% m.y
  }
  m.y = m.y +% 1
  m.x = m.x +% m.y
}
scene S {
  every frame {
    far(&bigs[t % 6], t)
    mid(&mids[t & 3], t)
    sum = sum +% bigs[t % 6].a +% bigs[t % 6].w +% mids[t & 3].x
    t += 1
  }
  loop { yield }
}
start S
",
        &ticks(40),
    );
}
