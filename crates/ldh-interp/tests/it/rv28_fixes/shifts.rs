//! rv28 F2 and question 367 asked what type a literal shifted by a typed
//! count takes; rulings ▸ Fifty-first round 7 answered that its type is
//! written, `(1 as u16) << c`, and never taken from its context (question
//! 367 is superseded). These are rv28's cases written to that rule: the
//! shift is done in the written type, and every operation after it is
//! ordinary typed arithmetic.

use super::{records, var};

/// Written as a `u16`, `1 << c` at `c` = 8 is 256, so the same expressions
/// that give 0 as a `u8` (rv28/shifts.rs) keep the bit.
#[test]
fn a_literal_shifted_as_a_u16_keeps_its_bit() {
    let src = "var c: u8 = 8
var y: u16 = 0
var z: u16 = 0
var s: u16 = 0
scene S {
  y = ((1 as u16) << c) >> 4
  z = ((1 as u16) << c) / 2
  s = ((1 as u16) << c) + 1000
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(
        (var(&r, "y"), var(&r, "z"), var(&r, "s")),
        (vec![16], vec![128], vec![1256])
    );
}

/// Written as a `u8`, the arithmetic after the shift is in `u8`: at `c` =
/// 8, `(((1 as u8) << c) + 4) / 2` is (0 + 4) / 2, and `… % 3` is 4 % 3.
#[test]
fn arithmetic_after_the_shift_is_in_the_written_type() {
    let src = "var c: u8 = 8
var y: u8 = 0
var z: u8 = 0
scene S {
  y = (((1 as u8) << c) + 4) / 2
  z = (((1 as u8) << c) + 4) % 3
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "y"), var(&r, "z")), (vec![2], vec![1]));
}

/// `-` and `~` on the shift are in the written type: as an `i8` at `c` = 8,
/// `-((1 as i8) << c) / 2` is -0 / 2; as a `u8`, `~((1 as u8) << c) >> 4`
/// is 255 >> 4.
#[test]
fn negation_and_complement_of_the_shift_are_in_the_written_type() {
    let src = "var c: u8 = 8
var j: i8 = 1
var u: u8 = 0
scene S {
  j = -((1 as i8) << c) / 2
  u = ~((1 as u8) << c) >> 4
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "j"), var(&r, "u")), (vec![0], vec![15]));
}

/// A `fn` returns the written type's value, whatever the caller does with
/// it after: `(1 as u16) << n` is 256.
#[test]
fn a_returned_shift_is_in_its_written_type() {
    let src = "var c: u8 = 8
var y: u8 = 0
fn wide(n: u8) -> u16 {
  return (1 as u16) << n
}
scene S {
  y = (wide(c) >> 4) as u8
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "y"), [16]);
}

/// A comparison of the shift is in its written type, on either side: as a
/// `u8` at `c` = 8 it is 0, which equals a `u8` `y` holding 0.
#[test]
fn a_shift_compares_in_its_written_type() {
    let src = "var c: u8 = 8
var y: u8 = 0
var e: bool = false
var f: bool = false
var g: bool = true
var h: bool = true
scene S {
  e = ((1 as u8) << c) == y
  f = y == ((1 as u8) << c)
  g = ((1 as u8) << c) != y
  h = ((1 as u8) << c) > y
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(
        (var(&r, "e"), var(&r, "f"), var(&r, "g"), var(&r, "h")),
        (vec![1], vec![1], vec![0], vec![0])
    );
}
