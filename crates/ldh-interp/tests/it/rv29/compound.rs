//! Probes of rv28 F3's fix (stmts.rs ▸ compound → arith::operate): every
//! compound operator on a literal-only local, here with a literal right
//! operand, which rv28_fixes/compound.rs did not try for `+|=` and `-|=`.

use super::{outcome, records, var};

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

/// rv29 F8, two literals: `250 +| 10` stored in a `u8` checks clean and
/// stops the run. 04 ▸ 6 saturates "in the operands' common type", which
/// two literals do not have, and says operations on literals alone are
/// exact; which type bounds it is question 381.
#[test]
#[ignore = "question 381: a saturating operation on literals alone has no type to saturate in"]
fn saturating_operators_on_literals_alone_run() {
    let binary = "var r: u8 = 0
var q: u8 = 9
scene S {
  r = 250 +| 10
  q = 2 -| 3
  loop { yield }
}
start S
";
    let r = records(binary, 1, &[]);
    assert_eq!((var(&r, "r"), var(&r, "q")), (vec![255], vec![0]));
}

/// Until question 381 is ruled, the run stops with a typed Unsupported
/// naming it, never a panic.
#[test]
fn saturating_operators_on_literals_alone_stop_typed() {
    let src = "var r: u8 = 0
scene S {
  r = 250 +| 10
  loop { yield }
}
start S
";
    match outcome(src, 1, &[]) {
        Err(ldh_interp::RunError::Unsupported(u)) => {
            assert!(u.what.contains("question 381"), "{u:?}")
        }
        other => panic!("{other:?}"),
    }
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
