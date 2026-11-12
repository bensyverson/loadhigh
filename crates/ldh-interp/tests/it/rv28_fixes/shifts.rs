//! rv28 F2 and question 367: a literal shifted by a typed count "takes its
//! context's type, as any literal does" (04 ▸ 6, Shifts), so the shift is
//! done in that type before any literal arithmetic after it, and beside a
//! typed operand of a comparison it takes that operand's type (question 367
//! (a)), as `1 + c` does.

use super::{records, var};

/// The context is a `u16`: `1 << c` at `c` = 8 is 256 there, so the same
/// expressions that give 0 into a `u8` (rv28/shifts.rs) keep the bit.
#[test]
fn a_literal_shifted_by_a_typed_count_into_a_u16_keeps_its_bit() {
    let src = "var c: u8 = 8
var y: u16 = 0
var z: u16 = 0
var s: u16 = 0
scene S {
  y = (1 << c) >> 4
  z = (1 << c) / 2
  s = (1 << c) + 1000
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

/// The literal arithmetic is done in the context's type too: into a `u8`
/// at `c` = 8, `((1 << c) + 4) / 2` is (0 + 4) / 2, not 260 / 2 wrapped,
/// and `((1 << c) + 4) % 3` is 4 % 3, not 260 % 3.
#[test]
fn literal_arithmetic_after_the_shift_wraps_in_the_contexts_type() {
    let src = "var c: u8 = 8
var y: u8 = 0
var z: u8 = 0
scene S {
  y = ((1 << c) + 4) / 2
  z = ((1 << c) + 4) % 3
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "y"), var(&r, "z")), (vec![2], vec![1]));
}

/// `-` and `~` on the shifted literal are done in the context's type too:
/// into an `i8` at `c` = 8, `-(1 << c) / 2` is -0 / 2, not -256 / 2; into
/// a `u8`, `~(1 << c) >> 4` is 255 >> 4, not !256 >> 4 wrapped.
#[test]
fn negation_and_complement_of_the_shift_are_in_the_contexts_type() {
    let src = "var c: u8 = 8
var j: i8 = 1
var u: u8 = 0
scene S {
  j = -(1 << c) / 2
  u = ~(1 << c) >> 4
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "j"), var(&r, "u")), (vec![0], vec![15]));
}

/// A `fn`'s `return` is a context: `1 << c` returned as a `u16` is 256
/// there, whatever the caller does with it after.
#[test]
fn a_returned_shift_takes_the_return_type_not_the_callers_context() {
    let src = "var c: u8 = 8
var y: u8 = 0
fn wide(n: u8) -> u16 {
  return 1 << n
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

/// Question 367 (a): beside a typed operand of a comparison the shifted
/// literal takes that operand's type, so `(1 << c) == y` at `c` = 8 with a
/// `u8` `y` holding 0 compares 0 with 0, on either side.
#[test]
fn a_literal_shifted_by_a_typed_count_compares_in_the_other_operands_type() {
    let src = "var c: u8 = 8
var y: u8 = 0
var e: bool = false
var f: bool = false
var g: bool = true
var h: bool = true
scene S {
  e = (1 << c) == y
  f = y == (1 << c)
  g = (1 << c) != y
  h = (1 << c) > y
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
