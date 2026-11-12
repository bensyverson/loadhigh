//! Inputs that must never panic or overflow the host: degenerate counts,
//! literals past i64, the checker's depth limits, and runaway `emit`s.

use ldh_interp::{Limit, RunError};
use ldh_ir::Button::A;

use super::{outcome, refused, var};
use crate::support::{input, parse_clean, run};

/// `every 0` is D-WAIT-ZERO (leaf `1RMWGH`); whatever it means, the run
/// must not panic (it underflowed phase 2's countdown).
#[test]
fn every_zero_does_not_panic() {
    let src = "var n: u8 = 0
scene S {
  every 0 {
    n += 1
  }
  loop { yield }
}
start S
";
    assert_eq!(limit_refused(src, 3, "D-WAIT-ZERO"), Limit::EveryZero);
}

/// The run of `src`, which `ldh check` refuses with `code`, for `ticks`
/// must stop with a typed limit, never a panic; that limit.
fn limit_refused(src: &str, ticks: u32, code: &str) -> Limit {
    let out = std::panic::catch_unwind(|| refused(src, ticks, &[], code));
    match out.expect("the run panicked") {
        Err(RunError::Limit { limit, .. }) => limit,
        other => panic!("expected a limit, got {other:?}"),
    }
}

/// 04 ▸ 6: on literals alone an operation is exact; a product past i64 is
/// D-LITERAL-RANGE (leaf `1RMWGH`) and must not panic the host.
#[test]
fn a_huge_literal_product_does_not_panic() {
    let src = "var big: bool = false
scene S {
  big = 3000000000 * 3000000000 * 3000000000 > 0
  loop { yield }
}
start S
";
    assert_eq!(
        limit_refused(src, 1, "D-LITERAL-RANGE"),
        Limit::LiteralOverflow
    );
}

/// A `wait` whose count is a `u32` near its maximum (which `ldh check`
/// accepts) must not overflow the tick arithmetic: it waits past the run.
#[test]
fn a_huge_wait_does_not_panic() {
    let src = "var d: u32 = 4294967295
var k: u8 = 0
scene S {
  yield
  wait d
  k = 1
}
start S
";
    let out = std::panic::catch_unwind(|| outcome(src, 3, &[]));
    let r = out.expect("the run panicked").expect("the run");
    assert_eq!(var(&r, "k"), [0; 3]);
}

/// The same wait while frozen, whose countdown stands still by raising
/// its end (race.rs ▸ freeze_waits).
#[test]
fn a_huge_wait_frozen_does_not_panic() {
    let src = "var d: u32 = 4294967295
actor W 8x8 {
  wait d
}
scene S {
  spawn W
  wait 2
  suspend others {
    wait 3
  }
  loop { yield }
}
start S
";
    let out = std::panic::catch_unwind(|| outcome(src, 6, &[]));
    assert!(out.expect("the run panicked").is_ok());
}

/// `wait m` with an `i8` of -1 is D-TYPE-MISMATCH (leaf `1RMWGH`); the run
/// must not panic.
#[test]
fn a_negative_wait_does_not_panic() {
    let src = "var m: i8 = -1
scene S {
  yield
  wait m
  loop { yield }
}
start S
";
    assert_eq!(
        limit_refused(src, 3, "D-TYPE-MISMATCH"),
        Limit::NegativeWait
    );
}

/// Negating the most negative literal is past 64 bits.
#[test]
fn negating_the_most_negative_literal_does_not_panic() {
    let src = "var big: bool = false
scene S {
  big = -(0 - 9223372036854775807 - 1) > 0
  loop { yield }
}
start S
";
    assert_eq!(
        limit_refused(src, 1, "D-LITERAL-RANGE"),
        Limit::LiteralOverflow
    );
}

/// `on ping { emit ping }` in every slot of a pool of `k` is D-EVENT-CYCLE
/// (04 ▸ 3's compile-time depth bound, ruling 2; leaf `1RMWGH`). Each
/// entry's `emit` re-walks every owner and re-enters each slot that has
/// finished, so one `emit` makes a(k) = k·a(k-1) + 1 entries, factorial
/// growth. The run of tick 1 (the press).
fn self_emitting_pool(k: usize) -> Result<Vec<ldh_ir::TraceRecord>, RunError> {
    let src = format!(
        "var n: u32 = 0
pool ps: P[{k}]
actor P 8x8 {{
  on ping {{
    n += 1
    emit ping
  }}
  loop {{ yield }}
}}
scene S {{
  on press a {{ emit ping }}
  repeat {k} {{
    spawn P in ps
  }}
  loop {{ yield }}
}}
start S
"
    );
    refused(&src, 2, &[(1, &[A])], "D-EVENT-CYCLE")
}

/// Up to 6 slots the entries fit the tick's step budget and grow as a(k)
/// says. (This was the reviewer's pin of the growth, unchanged.)
#[test]
fn a_self_emitting_pool_handler_enters_exponentially_often() {
    let got: Vec<i64> = (1..=6)
        .map(|k| var(&self_emitting_pool(k).expect("the run"), "n")[1])
        .collect();
    assert_eq!(got, [1, 4, 15, 64, 325, 1956]);
}

/// At 12 slots (about 1.3 billion entries) and 60, which ran past 180 s
/// when the step bound was per trail run, the tick's step budget stops the
/// run by name (exec.rs ▸ STEPS_PER_TICK). Pre-release since the budget
/// was raised past a long bounded loop (review rv25 F7): reaching it takes
/// some 7 s a run in a debug build.
#[test]
#[ignore = "pre-release: runs to the step budget twice, about 15 s in a debug build"]
fn prerelease_a_self_emitting_pool_handler_stops_at_the_step_budget() {
    for k in [12, 60] {
        let out = std::panic::catch_unwind(|| self_emitting_pool(k));
        match out.expect("the run panicked") {
            Err(RunError::Limit {
                tick: 1,
                limit: Limit::StepBudget,
                ..
            }) => {}
            other => panic!("{k}: expected the step budget, got {:?}", other.map(|_| ())),
        }
    }
}

/// The largest `n` for which `make(n)` parses and checks with no error.
fn deepest_clean(make: &dyn Fn(usize) -> String) -> usize {
    let ok = |n: usize| {
        let parse = ldh_syntax::check("t.ldh", &make(n));
        parse.errors().is_empty()
            && !ldh_check::check(&[parse])
                .diagnostics
                .iter()
                .any(|d| d.severity == ldh_diag::Severity::Error)
    };
    let (mut lo, mut hi) = (1, 2);
    while ok(hi) && hi < 4096 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// A scene that evaluates `expr` into `x` (an `i8`) once. `z` is 0, so a
/// sum of any length of it fits `i8` (a sum of `a`, 1, overflows past 127
/// since the hard line, rulings ▸ Fifty-second round 1).
fn expr_program(expr: &str) -> String {
    format!(
        "fn g(v: i8) -> i8 {{ return v }}\nvar a: i8 = 1\nvar z: i8 = 0\nvar x: i8 = 0\nscene S {{\n  x = {expr}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// Runs the deepest `make(n)` that checks clean on the test harness's 2 MiB
/// thread stack: it must run, or stop with a typed error, never overflow
/// (which aborts the whole binary without a FAILED line; grep a run for
/// `has overflowed`). Gives the run's result.
fn run_deepest(make: &dyn Fn(usize) -> String) -> Result<(), RunError> {
    let n = deepest_clean(make);
    let files = parse_clean("t.ldh", &make(n));
    run(&files, &input(1, &[])).map(|_| ())
}

/// At its own depth limit the checker leaves the innermost name unresolved
/// and reports nothing, so the interpreter cannot read it: a checker gap,
/// reported by name. Any other error is a failure.
fn runs_or_meets_the_checker_gap(out: Result<(), RunError>) {
    match out {
        Ok(()) => {}
        Err(RunError::Unsupported(u)) if u.what == "a name the interpreter cannot read yet" => {}
        Err(e) => panic!("{e:?}"),
    }
}

#[test]
fn the_deepest_checked_nested_calls_run() {
    runs_or_meets_the_checker_gap(run_deepest(&|n| {
        expr_program(&format!("{}a{}", "g(".repeat(n), ")".repeat(n)))
    }));
}

/// One call short of the checker's limit, every name resolves, and 255
/// nested calls run inside the guard.
#[test]
fn nested_calls_one_short_of_the_checkers_limit_run() {
    let n = deepest_clean(&|n| expr_program(&format!("{}a{}", "g(".repeat(n), ")".repeat(n))));
    let src = expr_program(&format!("{}a{}", "g(".repeat(n - 1), ")".repeat(n - 1)));
    let r = run(&parse_clean("t.ldh", &src), &input(1, &[])).expect("the run");
    assert_eq!(r[0].vars["x"], 1);
}

#[test]
fn the_deepest_checked_sum_runs() {
    run_deepest(&|n| expr_program(&format!("z{}", " + z".repeat(n)))).expect("the run");
}

#[test]
fn the_deepest_checked_parens_run() {
    runs_or_meets_the_checker_gap(run_deepest(&|n| {
        expr_program(&format!("{}a{}", "(".repeat(n), ")".repeat(n)))
    }));
}

#[test]
fn the_deepest_checked_negations_run() {
    runs_or_meets_the_checker_gap(run_deepest(&|n| {
        expr_program(&format!("{}a", "-".repeat(n)))
    }));
}

#[test]
fn the_deepest_checked_casts_run() {
    runs_or_meets_the_checker_gap(run_deepest(&|n| {
        expr_program(&format!("{}a{}", "(".repeat(n), " as i8)".repeat(n)))
    }));
}

#[test]
fn the_deepest_checked_builtin_calls_run() {
    runs_or_meets_the_checker_gap(run_deepest(&|n| {
        expr_program(&format!("{}a{}", "min(".repeat(n), ", a)".repeat(n)))
    }));
}

#[test]
fn the_deepest_checked_right_sum_runs() {
    runs_or_meets_the_checker_gap(run_deepest(&|n| {
        expr_program(&format!("{}z{}", "z + (".repeat(n), ")".repeat(n)))
    }));
}

/// A chain of calls, each from its callee's body, stacks `run` and `stmt`
/// at every level; `ldh check` bounds it nowhere (4,095 checked clean), so
/// the guard stops it by name.
#[test]
fn a_long_call_chain_stops_at_the_depth_guard() {
    let n = 300;
    let mut src = String::new();
    for i in 0..n {
        src.push_str(&format!(
            "fn f{i}(v: i8) -> i8 {{ return f{}(v) }}\n",
            i + 1
        ));
    }
    src.push_str(&format!("fn f{n}(v: i8) -> i8 {{ return v }}\n"));
    src.push_str(&expr_program("f0(a)"));
    match run(&parse_clean("t.ldh", &src), &input(1, &[])) {
        Err(RunError::Limit {
            limit: Limit::Depth,
            ..
        }) => {}
        other => panic!("expected the depth guard, got {other:?}"),
    }
}

/// A short chain runs.
#[test]
fn a_short_call_chain_runs() {
    let n = 20;
    let mut src = String::new();
    for i in 0..n {
        src.push_str(&format!(
            "fn f{i}(v: i8) -> i8 {{ return f{}(v) }}\n",
            i + 1
        ));
    }
    src.push_str(&format!("fn f{n}(v: i8) -> i8 {{ return v }}\n"));
    src.push_str(&expr_program("f0(a)"));
    let r = run(&parse_clean("t.ldh", &src), &input(1, &[])).expect("the run");
    assert_eq!(r[0].vars["x"], 1);
}

/// `n` races, each nested in the first branch of the one around it.
fn nested_races(n: usize) -> String {
    let mut body = String::from("wait 5");
    for _ in 0..n {
        body = format!("race {{\n{body}\n}} with {{\nwait 9\n}}");
    }
    format!("var x: u8 = 0\nscene S {{\n{body}\nloop {{ yield }}\n}}\nstart S\n")
}

/// Races nested in races stack `race_turn` and `run` once per level: 256,
/// which `ldh check` accepts, overflowed the stack (found with the rv22
/// fixes); the guard now stops them by name.
#[test]
fn the_deepest_checked_nested_races_stop_at_the_depth_guard() {
    let n = deepest_clean(&nested_races);
    match run(&parse_clean("t.ldh", &nested_races(n)), &input(8, &[])) {
        Err(RunError::Limit {
            limit: Limit::Depth,
            ..
        }) => {}
        other => panic!("{n}: expected the depth guard, got {:?}", other.map(|_| ())),
    }
}

/// A few nested races run.
#[test]
fn a_few_nested_races_run() {
    let r = run(&parse_clean("t.ldh", &nested_races(20)), &input(8, &[]));
    assert!(r.is_ok(), "{:?}", r.map(|_| ()));
}
