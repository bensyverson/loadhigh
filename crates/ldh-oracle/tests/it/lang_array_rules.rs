//! Leaf IH2f7A: array rules as values (03 ▸ Arrays). A rule that folds is
//! written into the start image (a `var`'s, a field default's) or into ROM
//! (a top-level `let`); one that does not is computed by code where it
//! runs: at power-on for a `var`'s start or a `let` kept in a cell, at the
//! statement for an assignment. A trace carries scalars, so each program
//! copies the elements it checks into `u8`/`u16` vars. Each is built
//! through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// Fills that fold: a `var`'s, a field default's, a local's, an
/// assignment's (also in a loop, so its code runs again), and a `let`'s
/// rule over its name, from bounds that need not start at 0.
const FOLDED: &str = r#"game RulesFolded { target: dmg, edition: 1 }
var steps: u8[8] = [for i in 0..8: 3]
let D: u16[4] = [for i in 2..6: i * 2 + 1]
var a0: u8 = 0
var a7: u8 = 0
var d0: u16 = 0
var d3: u16 = 0
var h2: u8 = 0
var l1: u8 = 0
var t0: u8 = 0
var t2: u8 = 0
var k: u8 = 0
actor A 8x8 {
  hist: u8[3] = [for i in 0..3: 5]
  h2 = hist[2]
  loop { yield }
}
scene S {
  a0 = steps[0]
  a7 = steps[7]
  spawn A
  let loc: u8[4] = [for i in 0..4: 7]
  l1 = loc[1]
  var t: u8[3] = [for i in 0..3: 1]
  loop {
    k += 1
    d0 = D[0]
    d3 = D[k % 4]
    t[1] = k
    t2 = t[1]
    t = [for i in 0..3: 9]
    t0 = t[1]
    steps = [for i in 0..8: 2]
    a7 = steps[7]
    yield
  }
}
start S
"#;

#[test]
fn rules_that_fold_start_and_assign_their_elements() {
    must_agree("arule-folded", FOLDED, &ticks(5));
}

/// Rules that do not fold: `let`s' rules over a `fn` of their names, from
/// 0 and from 4, kept in cells computed at power-on, and read at a
/// computed index; a `var` filled from a `fn` call, computed at power-on;
/// an assignment of such a fill to a `var` in a loop, whose `fn` reads
/// that `var` (every element is computed before any is stored); a local filled
/// from a `fn` call, whose elements are three places; a kind's field
/// default filled so, computed at the spawn; and fills passed as
/// arguments.
const COMPUTED: &str = r#"game RulesComputed { target: dmg, edition: 1 }
fn sq(n: u16) -> u16 {
  return n * n
}
fn three() -> u8 {
  return 3
}
fn next() -> u8 {
  return fill[0] + 1
}
fn total(xs: u8[3]) -> u8 {
  return xs[0] + xs[1] * 2 + xs[2] * 3
}
let SQ: u16[6] = [for i in 0..6: sq(i) + 1]
let SQ4: u16[3] = [for i in 4..7: sq(i)]
var fill: u8[5] = [for i in 0..5: three() + 1]
var s0: u16 = 0
var s5: u16 = 0
var sk: u16 = 0
var f0: u8 = 0
var f4: u8 = 0
var q0: u16 = 0
var q2: u16 = 0
var l0: u8 = 0
var l1: u8 = 0
var l2: u8 = 0
var h1: u8 = 0
var t1: u8 = 0
var t2: u8 = 0
var k: u8 = 0
actor A 8x8 {
  hist: u8[3] = [for i in 0..3: three() + 2]
  h1 = hist[1]
  loop { yield }
}
scene S {
  spawn A
  t1 = total([for i in 0..3: three()])
  t2 = total([for i in 0..3: 2])
  s0 = SQ[0]
  s5 = SQ[5]
  q0 = SQ4[0]
  q2 = SQ4[2]
  f0 = fill[0]
  var lf: u8[3] = [for i in 0..3: three() * 2]
  lf[1] = 8
  l0 = lf[0]
  l1 = lf[1]
  l2 = lf[2]
  loop {
    k += 1
    sk = SQ[k % 6]
    fill[4] = k
    f4 = fill[4]
    if k > 2 {
      fill = [for i in 0..5: next()]
      f0 = fill[0]
      f4 = fill[4]
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rules_that_do_not_fold_are_computed() {
    must_agree("arule-computed", COMPUTED, &ticks(6));
}

/// The two real programs the survey met: D-ARRAY-RULE-NOT-FILL's help
/// page's fills, and the Thirty-third round fixture's `var` fill.
const REAL: &str = r#"game RulesReal { target: dmg, edition: 1 }
fn ramp(i: u16) -> u8 { return (i * 2) as u8 }
let RAMP: u8[8] = [for i in 0..8: ramp(i)]
var steps: u8[8] = [for i in 0..8: 0]
var grid: u8[144] = [for i in 0..144: 0]
var g0: u8 = 0
var g143: u8 = 0
var r7: u8 = 0
var s7: u8 = 0
scene S {
  r7 = RAMP[7]
  s7 = steps[7]
  grid[143] = 6
  g0 = grid[0]
  g143 = grid[143]
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_large_fill_starts_every_element() {
    must_agree("arule-real", REAL, &ticks(3));
}
