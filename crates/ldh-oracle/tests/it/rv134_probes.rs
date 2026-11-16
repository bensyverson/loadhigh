//! Review rv134's built-ROM probes of ldh-opt (commit 34b6a2f5): small
//! programs whose calls the passes inline and whose frames they forward,
//! built with every pass through gbcli and compared with the interpreter.
//! Each asserts agreement, so a red probe is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// Nested inlining with `let`s live across the calls (`half(half(a))`,
/// `sum2` calling `half` twice), a multi-block `fn` inlined in a loop and
/// in a `wait until` test block, an `inout` record passed on through
/// a second `inout` (an `Addr` of an `Ind`), a record passed by value, and
/// an `emit` (in a `proc` the lowering runs in place; K1's callees cannot
/// `emit`) whose handler writes what the code reads next.
const INL: &str = r"game Inl { target: dmg, edition: 1 }
record Box { x: i16 = 0, y: i16 = 0, n: u8 = 0 }
var n: i16 = 3
var m: u8 = 1
var r1: i16 = 0
var r2: i16 = 0
var r3: i16 = 0
var r4: u8 = 0
var r5: u8 = 0
var r6: i16 = 0
var hits: u8 = 0
var kk: u8 = 0
var b: Box = Box()
fn half(p: i16) -> i16 { return p >> 1 }
fn clampy(p: i16) -> i16 {
  if p > 40 { return 40 }
  if p < -40 { return -40 }
  return p
}
fn sum2(a: i16, c: i16) -> i16 { return half(a) + half(c) }
fn bx(k: Box, d: i16) -> i16 { return k.x + d }
proc nudge(inout q: Box, d: i16) {
  q.x = q.x + d
  q.y = q.x - d
  q.n +%= 1
}
proc nudge2(inout q: Box, d: i16) {
  nudge(&q, d)
  nudge(&q, half(d))
}
proc ping() {
  emit pinged
}
scene S {
  every frame {
    let a = n + 1
    r1 = half(half(a)) + a
    r2 = sum2(a, n) + half(a + 7) + a
    kk = 0
    while kk < 3 max 3 {
      r3 = clampy(r3 + half(n) + (kk as i16))
      kk += 1
    }
    nudge2(&b, n)
    r6 = bx(b, half(n)) - b.y
    b.x = clampy(b.x)
    r4 = b.n
    r5 = m
    ping()
    r5 = hits +% r5
    n = clampy(n + 5)
    if n == 40 { n = -40 }
  }
  on pinged {
    hits +%= m
    m +%= 2
  }
  loop {
    wait until clampy(n) > 30
    r4 +%= 50
    yield
  }
}
start S
";

#[test]
#[ignore = "pre-release: built-ROM probe"]
fn prerelease_rv134_inlined_and_forwarded_calls_agree() {
    must_agree("rv134inl", INL, &ticks(40));
}
