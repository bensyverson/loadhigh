//! When a constant's fault is reported (review rv27 F2; question 351,
//! option (a), provisional): when a read reaches that constant, never
//! because a definition names it in an operand it does not take.

use ldh_interp::{DebugCheck, RunError};

use super::{outcome, records, refused, var};

const ZERO: &str = "fn zero() -> u8 {\n  return 0\n}\nlet B: u8 = 10 / zero()\n";

fn stops_dividing_by_zero(body: &str, ticks: u32) -> u32 {
    match outcome(&format!("{ZERO}{body}"), ticks, &[]) {
        Err(RunError::Debug {
            tick,
            check: DebugCheck::DivisionByZero,
        }) => tick,
        other => panic!("{:?}", other.map(|_| ())),
    }
}

/// The taken operand reaches the faulting constant: the run stops.
#[test]
fn a_constant_in_a_taken_operand_stops_the_run() {
    let tick = stops_dividing_by_zero(
        "let A: bool = true && B > 1\nvar x: u8 = 0\nscene S {\n  if A {\n    x = 1\n  }\n  loop { yield }\n}\nstart S\n",
        2,
    );
    assert_eq!(tick, 0);
}

/// `||` whose left is true never reads its right.
#[test]
fn a_constant_behind_a_true_or_is_not_needed() {
    let src = format!(
        "{ZERO}let A: bool = true || B > 1\nvar x: u8 = 0\nscene S {{\n  if A {{\n    x = 1\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(var(&records(&src, 1, &[]), "x"), [1]);
}

/// A constant whose fault was met while settling another, unneeded there,
/// stops the run when a later read does reach it.
#[test]
fn a_skipped_fault_surfaces_at_the_read_that_reaches_it() {
    let tick = stops_dividing_by_zero(
        "let A: bool = false && B > 1\nvar x: u8 = 0\nvar y: u8 = 0\nscene S {\n  if A {\n    x = 1\n  }\n  yield\n  y = B\n  loop { yield }\n}\nstart S\n",
        3,
    );
    assert_eq!(tick, 1);
}

/// A cycle met while settling a constant is not kept as its fault: it
/// depends on what was being evaluated around it. Reading `T` evaluates
/// `X`, which settles `Y` first, whose `fn` reads `T`, then being
/// evaluated; `X` does not take `Y`, so `T` is 2, and `Y`, read later with
/// `T` done, is 2 too.
#[test]
fn a_cycle_met_while_settling_is_not_kept() {
    let src = "fn f() -> u8 {
  if X {
    return 1
  }
  return 2
}
fn g() -> u8 {
  return T
}
let T: u8 = f()
let X: bool = false && Y > 1
let Y: u8 = g()
var a: u8 = 0
var b: u8 = 0
scene S {
  a = T
  b = Y
  loop { yield }
}
start S
";
    // The checker refuses the cycle (D-RECURSION); the interpreter must
    // still read it rightly when handed the program unchecked.
    let r = refused(src, 1, &[], "D-RECURSION").expect("the run");
    assert_eq!((var(&r, "a"), var(&r, "b")), (vec![2], vec![2]));
}

/// The faulting constant named twice, in two definitions, neither taking
/// it: both read clean.
#[test]
fn two_definitions_skipping_one_faulting_constant_read_clean() {
    let src = format!(
        "{ZERO}let A: bool = false && B > 1\nlet C: bool = A && B == 3\nvar x: u8 = 0\nscene S {{\n  if C || A {{\n    x = 1\n  }} else {{\n    x = 2\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(var(&records(&src, 1, &[]), "x"), [2]);
}
