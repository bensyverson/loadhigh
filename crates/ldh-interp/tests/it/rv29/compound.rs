//! Probes of rv28 F3's fix (stmts.rs ▸ compound → arith::operate): every
//! compound operator on a literal-only local, here with a literal right
//! operand, which rv28_fixes/compound.rs did not try for `+|=` and `-|=`.

use super::{records, var};

/// rv29 F8, the local: `var m = 250` then `m +|= 10` stopped the run
/// (arith.rs ▸ saturate → typed_pair: "operands that are not numbers").
/// 04 ▸ 6: `x +|= e` saturates in `x`'s type, and `m` is a `u8` by 03 ▸
/// Inference, so it is 255; `p -|= 3` from 2 is 0.
#[test]
fn saturating_compound_assignment_on_a_literal_only_local_runs_in_its_type() {
    let local = "var r: u8 = 0
var q: u8 = 9
scene S {
  var m = 250
  m +|= 10
  r = m
  var p = 2
  p -|= 3
  q = p
  loop { yield }
}
start S
";
    let r = records(local, 1, &[]);
    assert_eq!((var(&r, "r"), var(&r, "q")), (vec![255], vec![0]));
}

/// rv29 F8, two literals: `250 +| 10` stored in a `u8` checked clean and
/// stopped the run. Rulings ▸ Fifty-first round 9 (question 381): literals
/// alone saturate in the smallest type both fit, the type an untyped local
/// of them takes (03 ▸ Inference), so `250 +| 10` is a `u8` 255, `2 -| 3`
/// and `0 -| 5` a `u8` 0, and `-100 -| 100` an `i8` -128, stored here in
/// an `i16`.
#[test]
fn saturating_operators_on_literals_alone_run() {
    let binary = "var r: u8 = 0
var q: u8 = 9
var z: u8 = 9
var s: i16 = 0
var w: u16 = 0
scene S {
  r = 250 +| 10
  q = 2 -| 3
  z = 0 -| 5
  s = -100 -| 100
  w = 250 +| 10
  loop { yield }
}
start S
";
    let r = records(binary, 1, &[]);
    assert_eq!(
        (
            var(&r, "r"),
            var(&r, "q"),
            var(&r, "z"),
            var(&r, "s"),
            var(&r, "w")
        ),
        (vec![255], vec![0], vec![0], vec![-128], vec![255])
    );
}

/// A local saturates in its declared type: `k` is a `u16`, so `k +| 10` from
/// 250 is 260 (a literal-only local `k = 300` promoted until rulings ▸
/// Eighty-first round 2; it is a `u8` now, and `k = 300` is refused).
#[test]
fn a_local_saturates_in_its_declared_type() {
    let src = "var w: u16 = 0
scene S {
  var k: u16 = 250
  w = k +| 10
  k = 300
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(var(&r, "w"), vec![260]);
}

/// A shift with its type written, as a compound operand: `y += ((1 as u8)
/// << c) >> 4` adds 0 to a `u8`; with `u16` written, 16 to a `u16`.
#[test]
fn a_written_shift_as_a_compound_operand() {
    let src = "var c: u8 = 8
var y: u8 = 1
var w: u16 = 1
scene S {
  y += ((1 as u8) << c) >> 4
  w += ((1 as u16) << c) >> 4
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!((var(&r, "y"), var(&r, "w")), (vec![1], vec![17]));
}
