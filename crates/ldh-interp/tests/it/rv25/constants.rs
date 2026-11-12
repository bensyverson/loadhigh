//! Top-level constants are evaluated once each, in dependency order, so a
//! long chain needs no deep recursion (rv25 F2, F3); a cycle, which `ldh
//! check` refuses (D-RECURSION) and a caller may hand it unchecked, stops
//! with a typed limit.

use ldh_interp::{Limit, RunError};

use super::{records, var};

/// `n` constants, each naming the one before, read by a scene.
fn chain(n: usize) -> String {
    let mut src = String::from("let C0: i8 = 1\n");
    for i in 1..n {
        src.push_str(&format!("let C{i}: i8 = C{}\n", i - 1));
    }
    src.push_str(&format!(
        "var x: i8 = 0\nscene S {{\n  x = C{}\n  loop {{ yield }}\n}}\nstart S\n",
        n - 1
    ));
    src
}

/// A chain longer than the depth guard could nest runs: each constant's
/// definition reads only constants already evaluated.
#[test]
fn a_chain_of_1500_constants_runs() {
    assert_eq!(var(&records(&chain(1500), 1, &[]), "x"), [1]);
}

/// The chain read in the reverse of declaration order, from a `var`'s
/// initializer at power-on.
#[test]
fn a_constant_declared_after_its_reader_reads() {
    let src = "var x: i8 = A
let A: i8 = B + 1
let B: i8 = 2
scene S {
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 1, &[]), "x"), [3]);
}

/// A constant read through a `fn` it calls, a dependency no walk of its
/// definition sees, still reads.
#[test]
fn a_constant_read_inside_a_fn_it_calls_reads() {
    let src = "let K: i8 = 4
fn twice() -> i8 {
  return K + K
}
let T: i8 = twice()
var x: i8 = 0
scene S {
  x = T
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 1, &[]), "x"), [8]);
}

/// `ldh check` refuses a cycle since leaf `RZoSi3` (D-RECURSION), so the
/// program runs past the checker.
fn cycle_limit(src: &str) {
    match super::refused(src, 1, "D-RECURSION") {
        Err(RunError::Limit {
            limit: Limit::ConstantCycle,
            ..
        }) => {}
        other => panic!("expected a constant cycle, got {:?}", other.map(|_| ())),
    }
}

/// Two constants defined by each other pass `ldh check`.
#[test]
fn a_constant_cycle_stops_with_a_typed_limit() {
    cycle_limit(
        "let A: i8 = B
let B: i8 = A
var x: i8 = 0
scene S {
  x = A
  loop { yield }
}
start S
",
    );
}

/// The same cycle through a `fn`.
#[test]
fn a_constant_cycle_through_a_fn_stops_with_a_typed_limit() {
    cycle_limit(
        "fn f() -> i8 {
  return C
}
let C: i8 = f()
var x: i8 = 0
scene S {
  x = C
  loop { yield }
}
start S
",
    );
}
