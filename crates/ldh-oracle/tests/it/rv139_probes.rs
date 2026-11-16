//! Review rv139's built-ROM probes of ldh-opt's second round (leaf
//! FBSMPU, commit 92008e7f), built with every pass through gbcli and
//! compared with the interpreter. Each asserts agreement, so a red probe
//! is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// F1: `mark` is past the inliner's sixteen ops, so it stays a call; its
/// `inout` pointer always points at `probe`'s local `hit`, so
/// specialization renames `hit.exit = true` and `hit.n = b` as stores to
/// `probe`'s frame, forwarding drops the `Addr` nothing reads any more,
/// and the next cleaning of `mark` finds both stores dead at its
/// `return`. The ROM leaves `out_exit` false and `out_n` 0; the
/// interpreter true and `b`.
const F1: &str = r"game RvF1 { target: dmg, edition: 1 }
record Hit { exit: bool = false, n: u8 = 0 }
var a: u8 = 1
var b: u8 = 2
var out_exit: bool = false
var out_n: u8 = 0
proc mark(inout hit: Hit, k: u8) {
  a +%= k
  b +%= a
  a +%= b
  b +%= a
  a +%= b
  b +%= a
  a +%= b
  b +%= a
  a +%= b
  b +%= a
  a +%= b
  b +%= a
  a +%= b
  b +%= a
  a +%= b
  b +%= a
  a +%= b
  b +%= a
  hit.exit = true
  hit.n = b
}
proc probe() -> Hit {
  var hit = Hit()
  mark(&hit, 1)
  return hit
}
scene S {
  every frame {
    let h = probe()
    out_exit = h.exit
    out_n = h.n
  }
}
start S
";

#[test]
#[ignore = "red probe: rv139 F1"]
fn rv139_a_callees_stores_through_inout_to_its_callers_local_agree() {
    must_agree("rv139f1", F1, &ticks(10));
}
