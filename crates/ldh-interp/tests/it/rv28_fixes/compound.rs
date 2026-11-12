//! rv28 F3: every compound operator the grammar has (`+=` `-=` `*=` `/=`
//! `%=` `&=` `|=` `^=` `<<=` `>>=` `+|=` `-|=`) on a literal-only local
//! (`var k = 1`), which the checker accepts and 04 ▸ 6 defines. The values
//! stay inside `u8`, so whether such a local wraps in its inferred type
//! (rv28 F4, leaf r1IqLV) does not bear on them.

use super::{outcome, var};

/// Each operator with a typed right operand `c` (a `u8` 3), its result
/// copied into a global.
#[test]
fn every_compound_operator_on_a_literal_only_local_runs() {
    let src = "var c: u8 = 3
var r0: u8 = 0
var r1: u8 = 0
var r2: u8 = 0
var r3: u8 = 0
var r4: u8 = 0
var r5: u8 = 0
var r6: u8 = 0
var r7: u8 = 0
var r8: u8 = 0
var r9: u8 = 0
var r10: u8 = 0
var r11: u8 = 0
scene S {
  var a = 5
  a += c
  r0 = a
  var b = 5
  b -= c
  r1 = b
  var d = 5
  d *= c
  r2 = d
  var e = 20
  e /= c
  r3 = e
  var f = 20
  f %= c
  r4 = f
  var g = 6
  g &= c
  r5 = g
  var h = 4
  h |= c
  r6 = h
  var i = 6
  i ^= c
  r7 = i
  var j = 1
  j <<= c
  r8 = j
  var k = 77
  k >>= c
  r9 = k
  var m = 250
  m +|= c
  r10 = m
  var p = 2
  p -|= c
  r11 = p
  loop { yield }
}
start S
";
    let r = outcome(src, 1, &[]).unwrap_or_else(|e| panic!("{e:?}"));
    let got: Vec<i64> = (0..12).map(|i| var(&r, &format!("r{i}"))[0]).collect();
    assert_eq!(got, [8, 2, 15, 6, 2, 2, 7, 5, 8, 9, 253, 0]);
}

/// A shift of a literal-only local by a literal count: on literals alone a
/// shift is exact (04 ▸ 6).
#[test]
fn a_compound_shift_by_a_literal_count_of_a_literal_only_local_runs() {
    let src = "var w: u8 = 0
var x: u8 = 0
scene S {
  var k = 3
  k <<= 4
  w = k
  var j = 200
  j >>= 3
  x = j
  loop { yield }
}
start S
";
    let r = outcome(src, 1, &[]).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!((var(&r, "w"), var(&r, "x")), (vec![48], vec![25]));
}
