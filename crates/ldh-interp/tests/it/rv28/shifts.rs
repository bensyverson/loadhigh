//! Strict shifts (rulings ▸ Fiftieth round 9; 04 ▸ 6, Shifts) where the
//! fiftieth/shifts.rs tests did not go: a literal shifted by a typed count
//! with more arithmetic before the store, a compound shift of an untyped
//! local, and a signed count.

use super::{outcome, records, var};

/// 04 ▸ 6: "A literal shifted by a typed count takes its context's type,
/// as any literal does." In `y = (1 << c) >> 4` with `y: u8` the context
/// of `1 << c` is `u8`, so at `c` = 8 it is 0 (bits shifted out are
/// dropped), and 0 >> 4 is 0. The interpreter keeps `1 << c` as the exact
/// literal 256 until the store (arith.rs ▸ shift, the `(Val::IntLit(x), _)
/// if left` arm), so the `>> 4` and the `/ 2` see 256.
#[test]
#[ignore = "rv28 F2: a literal shifted by a typed count stays exact through later literal operations, so (1 << c) >> 4 into a u8 is 16, not 0"]
fn a_literal_shifted_by_a_typed_count_wraps_before_more_arithmetic() {
    let src = "var c: u8 = 8
var y: u8 = 0
var z: u8 = 0
scene S {
  y = (1 << c) >> 4
  z = (1 << c) / 2
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "y"), var(&r, "z")), (vec![0], vec![0]));
}

/// The same with the typed operand in the expression: the literal meets
/// `c` itself, so it is typed there. Sound.
#[test]
fn a_literal_shifted_then_combined_with_a_typed_value_wraps() {
    let src = "var c: u8 = 8
var y: u8 = 0
scene S {
  y = (1 << c) + c
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 1, &[]), "y"), [8]);
}

/// A literal-only local (`var k = 1`) shifted in place by a typed count,
/// and one saturated in place (`+|=`). The checker accepts both, and 04 ▸
/// 6 defines them on any integer place; today the first stops with
/// Unsupported "a compound operator": stmts.rs ▸ compound returns through
/// `arith(table(op, at)?, …)` for an untyped current value before it
/// reaches the shift and saturating arms, and `table` has neither.
#[test]
#[ignore = "rv28 F3: <<=, >>= and +|= on a literal-only local are a typed Unsupported, though checked and defined"]
fn a_compound_shift_of_a_literal_only_local_runs() {
    let src = "var c: u8 = 3
var w: u8 = 0
var x: u8 = 0
var y: u8 = 0
scene S {
  var k = 1
  k <<= c
  w = k
  var j = 77
  j >>= c
  x = j
  var s = 250
  s +|= c
  y = s
  loop { yield }
}
start S
";
    match outcome(src, 1, &[]) {
        Ok(r) => assert_eq!(
            (var(&r, "w"), var(&r, "x"), var(&r, "y")),
            (vec![8], vec![9], vec![253])
        ),
        Err(e) => panic!("{e:?}"),
    }
}

/// The checker accepts a signed count (`y << s`, `s: i8`), though 04 ▸ 6
/// says "the count is any unsigned integer"; at -1 the interpreter stops
/// with a typed Unsupported, never a panic or a masked count. (A checker
/// gap, D-TYPE-MISMATCH as for `wait`'s count, Revision 73; reported, not
/// an interpreter finding.)
#[test]
fn a_negative_signed_count_stops_typed() {
    let src = "var s: i8 = -1
var y: u8 = 4
var q: u8 = 0
scene S {
  q = y << s
  loop { yield }
}
start S
";
    match outcome(src, 1, &[]) {
        Err(ldh_interp::RunError::Unsupported(u)) => assert_eq!(u.what, "a negative shift count"),
        other => panic!("{other:?}"),
    }
}
