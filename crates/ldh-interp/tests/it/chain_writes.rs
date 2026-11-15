//! Writes and calls through a chain (rulings ▸ Fifty-first round 12 (b)
//! and 13 (b); the optional-chaining design ▸ P7, P11): they do nothing
//! when a link is absent, their right side unevaluated, and a test's
//! `set` through one likewise; and an optional value that reaches
//! arithmetic, which only an unchecked tree holds, stops with a typed
//! internal error (leaf 8vsKcW).

use ldh_interp::{
    Control, DebugCheck, OPTIONAL_VALUE, RunError, STEPS_PER_TICK, TestOptions, TestOutcome,
    run_tests,
};
use ldh_ir::TraceRecord;
use ldh_ir::ast::{ExprKind, StmtKind};

use crate::support::{check, input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }
actor K 8x8 {
  hp: u8 = 3
  next: K? = none
  loop { yield }
}
pool ks: K[2]
var x: u8 = 0
var y: u8 = 0
var z: u8 = 0
";

/// `ks[0]` is live from tick 1 and `ks[1]` never is; `body` runs in tick 1.
fn after(body: &str) -> Result<TraceRecord, RunError> {
    let src = format!(
        "{HEAD}scene S {{\n  spawn K in ks\n  yield\n  {body}\n  x = ks[0]?.hp ?? 0\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(2, &[])).map(|r| r.last().cloned().expect("a record"))
}

#[track_caller]
fn x_after(body: &str) -> i64 {
    after(body).unwrap_or_else(|e| panic!("{body}\n{e:?}")).vars["x"]
}

#[test]
fn a_write_through_a_present_chain_writes() {
    assert_eq!(x_after("ks[0]?.hp = 7"), 7);
}

#[test]
fn a_write_through_an_empty_chain_does_nothing() {
    assert_eq!(x_after("ks[1]?.hp = 7"), 3);
}

/// Its right side is not evaluated either: `10 / z` divides by zero only
/// where the chain is present.
#[test]
fn an_empty_chains_write_evaluates_no_right_side() {
    assert_eq!(x_after("ks[1]?.hp = 10 / z"), 3);
    match after("ks[0]?.hp = 10 / z") {
        Err(RunError::Debug {
            check: DebugCheck::DivisionByZero,
            ..
        }) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_compound_write_through_a_chain_does_nothing_when_empty() {
    assert_eq!(x_after("ks[0]?.hp -= 1\n  ks[1]?.hp -= 1"), 2);
}

#[test]
fn a_write_through_two_links_needs_both() {
    assert_eq!(x_after("ks[0]?.next?.hp = 9"), 3);
    assert_eq!(x_after("ks[0]?.next = ks[0]\n  ks[0]?.next?.hp = 9"), 9);
}

#[test]
fn a_write_into_a_chained_vector_writes_its_component() {
    let rec = after("ks[0]?.pos.x = 5\n  ks[1]?.pos.x = 6\n  y = (ks[0]?.pos.x ?? 0) as u8")
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(rec.vars["y"], 5);
}

/// A test's `set` through a chain, and its `expect` on one (the recipe
/// "one actor of a pool in a test", 03 ▸ Optional references).
#[test]
fn a_tests_set_and_expect_through_a_chain() {
    let src = format!(
        "{HEAD}scene S {{\n  spawn K in ks\n  loop {{ yield }}\n}}\nstart S\n\
         test A \"set and expect\" {{\n  tick 1\n  expect ks[0] != none\n  set ks[0]?.hp = 8\n  set ks[1]?.hp = 8\n  expect ks[0]?.hp == 8\n  expect ks[1]?.hp == none\n}}\n\
         test B \"absent\" {{\n  tick 1\n  expect ks[1]?.hp == 3\n}}\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let run = run_tests(&checked, &options, &mut || Control::Go).unwrap();
    assert_eq!(run.reports[0].outcome, TestOutcome::Passed);
    match &run.reports[1].outcome {
        TestOutcome::Failed(f) => {
            assert_eq!(f.message, "ks[1]?.hp == 3 is false: ks[1]?.hp is none");
        }
        other => panic!("{other:?}"),
    }
}

/// A ring call through a chain runs when the chain's links are present
/// and does nothing when one is none (rulings ▸ Sixty-first round 4): a
/// push through `ks[0]?` before the spawn lands is skipped, one after it
/// lands is kept. (Until leaf 434o0e the interpreter stored no ring and
/// this stopped at the field's storage.)
#[test]
fn a_call_through_a_chain_runs_on_the_ring() {
    let src = "game T { target: dmg, edition: 1 }
var x: u8 = 0
actor K 8x8 {
  hist: ring<u8, 4>
  loop { yield }
}
pool ks: K[2]
scene S {
  spawn K in ks
  ks[0]?.hist.push(1)
  yield
  ks[0]?.hist.push(2)
  x = ks[0]?.hist.size() ?? 9
  loop { yield }
}
start S
";
    let files = parse_clean("t.ldh", src);
    assert!(check(&files).runnable().is_some());
    let records = run(&files, &input(3, &[])).unwrap();
    assert_eq!(records.last().unwrap().vars["x"], 1);
}

/// `x = <rhs>` with `ks[i]` for `I` and its one `??` taken out, as no
/// checked tree holds it: the operator around it meets an optional
/// operand.
fn unchecked(rhs: &str, i: u8) -> Result<Vec<TraceRecord>, RunError> {
    let rhs = rhs.replace('I', &i.to_string());
    let src = format!(
        "{HEAD}scene S {{\n  spawn K in ks\n  yield\n  x = {rhs}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let mut checked = check(&files);
    let stmt = checked.typed.scenes[0]
        .script
        .block
        .iter_mut()
        .find(|s| matches!(s.kind, StmtKind::Assign { .. }))
        .expect("the assignment");
    let StmtKind::Assign { value, .. } = &mut stmt.kind else {
        unreachable!()
    };
    let operand = match &mut value.kind {
        ExprKind::Binary { lhs, .. } => lhs,
        ExprKind::Unary { operand, .. } => operand,
        _ => panic!("{value:?}"),
    };
    let ExprKind::Coalesce { value: chain, .. } = &operand.kind else {
        panic!("{operand:?}")
    };
    **operand = (**chain).clone();
    ldh_interp::trace(&checked, &input(2, &[]))
}

#[test]
fn an_optional_value_in_arithmetic_stops_typed_whether_or_not_present() {
    for rhs in ["(ksI?.hp ?? 0) + 1", "~(ksI?.hp ?? 0)"] {
        for i in [0, 1] {
            let rhs = rhs.replace("ksI", "ks[I]");
            match unchecked(&rhs, i) {
                Err(RunError::Unsupported(u)) => assert_eq!(u.what, OPTIONAL_VALUE, "{rhs} {i}"),
                other => panic!("{rhs} {i}: {:?}", other.map(|r| r.len())),
            }
        }
    }
}
