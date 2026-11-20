//! Leaf zkgx2s: a record construction whose default runs a proc counts as
//! a pure right side (question 743 (a)), so an assignment reads the
//! place's indexes first, left to right, and the value after
//! (04 ▸ 6, Revision 999). The ROM side is ldh-oracle's place_order.rs,
//! which compares the two executors.

use ldh_interp::{Control, STEPS_PER_TICK, TestOptions, TestOutcome, run_tests};

use crate::support::{check, parse_clean};

/// `bump` sets both indexes to 1 and returns 7; `count` returns 1, 2, ...
const HEAD: &str = r"game PlaceOrder { target: dmg, edition: 1 }
var i: u8 = 0
var j: u8 = 0
var n: u8 = 0
proc bump() -> u8 {
  i = 1
  j = 1
  return 7
}
proc count() -> u8 {
  n += 1
  return n
}
record Q { b: u8 = bump() }
record C { c: u8 = count() }
record Wrap { q: Q = Q() }
record Cell { xs: u8[2] = [0, 0], a: u8 = 0 }
var arr: u8[2] = [0, 0]
var g: u8[4][4] = [[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]]
var recs: Cell[2] = [Cell(), Cell()]
var bx: Cell = Cell()
var xs: u8[4] = [3, 4, 0, 0]
";

/// Runs `every` each tick (after resetting the indexes) and the test's
/// `expect`s after one tick.
fn passes(every: &str, expects: &str) {
    let source = format!(
        "{HEAD}scene S {{\n  every frame {{\n    i = 0\n    j = 0\n    n = 0\n    {every}\n  }}\n  loop {{ yield }}\n}}\nstart S\ntest T \"order\" in S {{\n  tick 1\n  {expects}\n}}\n"
    );
    let files = parse_clean("t.ldh", &source);
    let checked = check(&files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let reports = run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports;
    assert_eq!(reports[0].outcome, TestOutcome::Passed, "{every}");
}

#[test]
fn a_plain_store_reads_its_index_before_the_default_ran() {
    passes("arr[i] = Q().b", "expect arr[0] == 7 && arr[1] == 0");
}

#[test]
fn a_compound_store_reads_its_index_before_the_default_ran() {
    passes("arr[i] += Q().b", "expect arr[0] == 7 && arr[1] == 0");
}

#[test]
fn a_nested_index_is_read_before_the_default_ran() {
    passes("g[i][j] = Q().b", "expect g[0][0] == 7 && g[1][1] == 0");
    passes("g[i][j] += Q().b", "expect g[0][0] == 7 && g[1][1] == 0");
}

#[test]
fn a_field_below_an_index_is_read_before_the_default_ran() {
    passes("bx.xs[i] = Q().b", "expect bx.xs[0] == 7 && bx.xs[1] == 0");
    passes(
        "recs[i].xs[j] = Q().b",
        "expect recs[0].xs[0] == 7 && recs[1].xs[1] == 0",
    );
    passes(
        "recs[i].a += Q().b",
        "expect recs[0].a == 7 && recs[1].a == 0",
    );
    passes(
        "recs[i] = Cell(a: Q().b)",
        "expect recs[0].a == 7 && recs[1].a == 0",
    );
}

#[test]
fn a_default_reached_through_another_record_counts() {
    passes("arr[i] = Wrap().q.b", "expect arr[0] == 7 && arr[1] == 0");
}

#[test]
fn an_effectful_index_runs_before_an_effectful_value() {
    passes(
        "xs[C().c] = C().c",
        "expect xs[1] == 2 && xs[2] == 0 && xs[0] == 3",
    );
    passes("g[C().c][i] += C().c", "expect g[1][0] == 2");
}

#[test]
fn a_value_that_reads_the_place_sees_the_same_index() {
    passes("xs[i] = xs[i] + Q().b", "expect xs[0] == 10 && xs[1] == 4");
}

#[test]
fn a_compound_on_a_variable_reads_it_before_the_default_ran() {
    // question 743 (a): `n` is 1, `bump2` makes it 2, and 1 + 2 is stored.
    let source = "game P { target: dmg, edition: 1 }
var n: u8 = 1
proc bump() -> u8 {
  n += 1
  return n
}
record Q { b: u8 = bump() }
scene S {
  every frame { n += Q().b }
  loop { yield }
}
start S
test T \"compound\" in S {
  tick 1
  expect n == 3
}
";
    let files = parse_clean("t.ldh", source);
    let checked = check(&files);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let reports = run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports;
    assert_eq!(reports[0].outcome, TestOutcome::Passed);
}
