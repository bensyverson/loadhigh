//! Strict shifts (rulings ▸ Fiftieth round 9; 04 ▸ 6, Shifts) where the
//! fiftieth/shifts.rs tests did not go: a literal shifted by a typed count
//! with more arithmetic before the store (its type written since rulings ▸
//! Fifty-first round 7), a compound shift of an untyped local, and a signed
//! count.

use super::{outcome, records, var};

/// A literal shifted by a typed count has its type written (rulings ▸
/// Fifty-first round 7, which replaced rv28 F2's context type): in
/// `y = ((1 as u8) << c) >> 4` at `c` = 8 the shift is 0 (bits shifted
/// out are dropped), and 0 >> 4 is 0, as is 0 / 2. Written as `1 << c` this
/// program is refused (`a_literal_shifted_by_a_variable_stops_typed`).
#[test]
fn a_literal_shifted_by_a_typed_count_wraps_before_more_arithmetic() {
    let src = "var c: u8 = 8
var y: u8 = 0
var z: u8 = 0
scene S {
  y = ((1 as u8) << c) >> 4
  z = ((1 as u8) << c) / 2
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "y"), var(&r, "z")), (vec![0], vec![0]));
}

/// The same with a typed operand after the shift: a `u8` 0 plus `c`.
#[test]
fn a_literal_shifted_then_combined_with_a_typed_value_wraps() {
    let src = "var c: u8 = 8
var y: u8 = 0
scene S {
  y = ((1 as u8) << c) + c
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 1, &[]), "y"), [8]);
}

/// A literal-only local (`var k = 1`) shifted in place by a typed count,
/// and one saturated in place (`+|=`). The checker accepts both, and 04 ▸
/// 6 defines them on any integer place; the first stopped with Unsupported
/// "a compound operator": stmts.rs ▸ compound returned through
/// `arith(table(op, at)?, …)` for an untyped current value before it
/// reached the shift and saturating arms, and `table` had neither (fixed
/// in leaf TYlzXN).
#[test]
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

/// Unchecked: a signed count (`y << s`, `s: i8`) is D-TYPE-MISMATCH, since
/// 04 ▸ 6 says "the count is any unsigned integer" (leaf `6NHnRu`); handed
/// one anyway, at -1 the interpreter stops with a typed Unsupported, never
/// a panic or a masked count.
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
    let files = crate::support::parse_clean("t.ldh", &format!("{}{src}", super::HEAD));
    let input = crate::support::input(1, &[]);
    match crate::support::run_refused(&files, &input, "D-TYPE-MISMATCH") {
        Err(ldh_interp::RunError::Unsupported(u)) => assert_eq!(u.what, "a negative shift count"),
        other => panic!("{other:?}"),
    }
}

/// Unchecked: a literal shifted by a typed count is D-ANNOTATION-NEEDED
/// (rulings ▸ Fifty-first round 7: its type is written). Handed one anyway,
/// the interpreter has no type to shift it in and stops with a typed
/// Unsupported naming the rule, never a panic or a guessed type.
#[test]
fn a_literal_shifted_by_a_variable_stops_typed() {
    let src = "var c: u8 = 8
var y: u8 = 0
scene S {
  y = (1 << c) >> 4
  loop { yield }
}
start S
";
    let files = crate::support::parse_clean("t.ldh", &format!("{}{src}", super::HEAD));
    let input = crate::support::input(1, &[]);
    match crate::support::run_refused(&files, &input, "D-ANNOTATION-NEEDED") {
        Err(ldh_interp::RunError::Unsupported(u)) => {
            assert!(
                u.what
                    .starts_with("a literal shifted by a count that is not a constant"),
                "{u:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// Checked, a literal-only local is a typed value (03 ▸ Inference: `var k
/// = 1` is a `u8`), so `k << c` shifts in `u8`: 0 at a count of 8, even
/// into a `u16`. The interpreter keeps such a local as its literal (leaf
/// r1IqLV) and takes its type from the checker's type of the shift
/// (eval.rs ▸ literal_shift); it gave 256 while the shift took its context's
/// type.
#[test]
fn a_literal_only_local_shifts_in_its_inferred_type() {
    let src = "var c: u8 = 8
var w: u16 = 9
var x: u16 = 9
scene S {
  var k = 1
  w = k << c
  var j = 3
  j <<= c
  x = j
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "w"), var(&r, "x")), (vec![0], vec![0]));
}

/// A literal shifted by a constant the checker folds is literals alone, so
/// exact: `1 << SH` with `SH: u8 = 8` is 256 into a `u16`.
#[test]
fn a_literal_shifted_by_a_folded_constant_is_exact() {
    let src = "let SH: u8 = 8
var w: u16 = 9
var v: u8 = 9
scene S {
  w = 1 << SH
  v = 512 >> SH
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "w"), var(&r, "v")), (vec![256], vec![2]));
}
