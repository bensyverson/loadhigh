//! Rulings ▸ Fifty-first round 1, question 351: every top-level constant is
//! evaluated before the program runs, and one whose evaluation faults is a
//! compile error, D-LET-FAULTS at its name, whether or not any path reads
//! it (`ldh_interp::constant_faults`, which `ldh check` calls once the
//! checker accepts the program); a run stops on it before tick 0.

use ldh_diag::{Code, Diagnostic};
use ldh_interp::{DebugCheck, RunError};

use crate::support::{check, input, parse_clean};

const ZERO: &str = "fn zero() -> u8 {\n  return 0\n}\n";
const SCENE: &str = "var x: u8 = 0\nscene S {\n  loop { yield }\n}\nstart S\n";

/// The constant faults of `src`, a program the checker accepts.
fn faults_within(src: &str, budget: u32) -> Vec<Diagnostic> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code)
        .collect();
    assert!(errors.is_empty(), "checker errors: {errors:?}");
    ldh_interp::constant_faults_within(&checked, budget)
}

fn faults(src: &str) -> Vec<Diagnostic> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(checked.runnable().is_some(), "{:#?}", checked.diagnostics);
    ldh_interp::constant_faults(&checked)
}

/// Each fault as `LINE:COL message`.
fn described(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| {
            assert_eq!(d.code, Code::LetFaults, "{d:#?}");
            assert_eq!(d.severity, ldh_diag::Severity::Error);
            format!("{}:{} {}", d.primary.line, d.primary.col, d.message)
        })
        .collect()
}

#[test]
fn a_fault_behind_a_fn_call_is_reported_at_the_constant_s_name() {
    let ds = faults(&format!("{ZERO}let B: u8 = 10 / zero()\n{SCENE}"));
    assert_eq!(
        described(&ds),
        ["4:5 let B cannot be computed: division by zero"]
    );
    let d = &ds[0];
    assert_eq!(d.primary.file, "t.ldh");
    assert_eq!(d.primary.end - d.primary.start, 1);
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "change B's definition so it computes: every top-level let is computed before the game starts, read or not"
        )
    );
}

#[test]
fn a_program_whose_constants_compute_has_no_fault() {
    let ds = faults(&format!(
        "{ZERO}let A: u8 = 10 / (zero() + 2)\nlet C: bool = A > 1\n{SCENE}"
    ));
    assert!(ds.is_empty(), "{ds:#?}");
}

#[test]
fn an_unread_constant_is_reported_whatever_reads_it() {
    // `A` never reads `B` (the `&&` stops), and nothing reads `B`: `B`
    // alone is reported, and `A` computes.
    let ds = faults(&format!(
        "{ZERO}let A: bool = false && B > 1\nlet B: u8 = 10 / zero()\n{SCENE}"
    ));
    assert_eq!(
        described(&ds),
        ["5:5 let B cannot be computed: division by zero"]
    );
}

#[test]
fn a_constant_that_reads_a_faulting_one_is_not_reported_again() {
    // One cause, one diagnostic (08 ▸ Style guide 3): `A` reads `B`
    // directly and `C` through a fn, and only `B` is reported, though it
    // is declared after both.
    let ds = faults(&format!(
        "{ZERO}fn b() -> u8 {{\n  return B\n}}\nlet A: u8 = B + 1\nlet C: u8 = b()\nlet B: u8 = 10 / zero()\n{SCENE}"
    ));
    assert_eq!(
        described(&ds),
        ["9:5 let B cannot be computed: division by zero"]
    );
}

#[test]
fn every_faulting_constant_is_reported_in_declaration_order() {
    let ds = faults(&format!(
        "{ZERO}let Z: u8 = 10 / zero()\nlet Y: u8 = 200 + 100 * (zero() + 1)\nlet A: u8 = 1\n{SCENE}"
    ));
    assert_eq!(
        described(&ds),
        [
            "4:5 let Z cannot be computed: division by zero",
            "5:5 let Y cannot be computed: 200 + 100 does not fit u8 (the ROM gives 44)",
        ]
    );
}

#[test]
fn a_fn_that_loops_past_the_step_budget_is_reported() {
    let src = format!(
        "fn spin() -> u8 {{\n  var n: u8 = 0\n  while n < 200 max 200 {{\n    n += 1\n  }}\n  return n\n}}\nlet B: u8 = spin()\n{SCENE}"
    );
    let ds = faults_within(&src, 100);
    assert_eq!(ds.len(), 1, "{ds:#?}");
    assert!(
        ds[0]
            .message
            .starts_with("let B cannot be computed: its evaluation ran past the step budget"),
        "{ds:#?}"
    );
    assert!(faults_within(&src, 1_000).is_empty());
}

#[test]
fn each_constant_has_a_step_budget_of_its_own() {
    // Each spins about 60 steps; together they pass 100.
    let src = format!(
        "fn spin() -> u8 {{\n  var n: u8 = 0\n  while n < 20 max 20 {{\n    n += 1\n  }}\n  return n\n}}\nlet A: u8 = spin()\nlet B: u8 = spin()\n{SCENE}"
    );
    assert!(
        faults_within(&src, 100).is_empty(),
        "{:#?}",
        faults_within(&src, 100)
    );
}

// ---- the run ---------------------------------------------------------------

#[test]
fn a_run_stops_before_tick_0_on_a_constant_no_path_reads() {
    let files = parse_clean(
        "t.ldh",
        &format!("{ZERO}let A: bool = false && B > 1\nlet B: u8 = 10 / zero()\n{SCENE}"),
    );
    let checked = check(&files);
    match ldh_interp::trace(&checked, &input(3, &[])) {
        Err(RunError::Debug {
            tick: 0,
            check: DebugCheck::DivisionByZero,
        }) => {}
        other => panic!("{:?}", other.map(|r| r.len())),
    }
}

/// Constant `CURVE`, a `u8` whose definition calls down a chain of 300
/// `fn`s, past the interpreter's nesting guard (depth.rs) and within the
/// checker's: a gap of the interpreter's own, which the ROM's fold does not
/// share (consts.rs ▸ is_gap). It stands for every such gap; until leaf
/// IH2f7A the stand-in was an array rule, which the interpreter now runs.
pub(crate) fn gap_constant() -> String {
    let mut src = String::from("let CURVE: u8 = f0()\n");
    for i in 0..300 {
        src.push_str(&format!("fn f{i}() -> u8 {{\n  return f{}()\n}}\n", i + 1));
    }
    src.push_str("fn f300() -> u8 {\n  return 0\n}\n");
    src
}

#[test]
fn a_constant_the_interpreter_does_not_run_is_no_fault_of_the_program() {
    // A constant past the interpreter's nesting guard is the interpreter's
    // gap, not a constant that cannot be computed, so the corpus checks as
    // before, and power-on passes over it (review rv125 F2): a run that
    // never reads it runs.
    let src = format!("{}{SCENE}", gap_constant());
    let ds = faults(&src);
    assert!(ds.is_empty(), "{ds:#?}");
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    match ldh_interp::trace(&checked, &input(2, &[])) {
        Ok(r) => assert_eq!(r.len(), 2),
        Err(e) => panic!("{e}"),
    }
}

/// The run of `src` for `ticks` ticks.
fn run(src: &str, ticks: u32) -> Result<usize, RunError> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    assert!(checked.runnable().is_some(), "{:#?}", checked.diagnostics);
    ldh_interp::trace(&checked, &input(ticks, &[])).map(|r| r.len())
}

/// The scene that reads `read` at its second tick.
fn reading(read: &str) -> String {
    format!("var x: u8 = 0\nscene S {{\n  yield\n  x = {read}\n  loop {{ yield }}\n}}\nstart S\n")
}

#[test]
fn a_read_of_a_constant_the_interpreter_does_not_run_stops_there() {
    // Directly, and through a constant that reads it: either stops on the
    // guard at the read's tick, not at power-on, and not as "a constant that
    // could not be computed" with no place. (Until leaf IH2f7A the gap was an
    // array rule, and the stop named it: an Unsupported's `at`.)
    for (consts, read) in [
        ("", "CURVE"),
        ("let A: u8 = CURVE + 1\n", "A"),
        ("let A: u8 = CURVE + 1\nlet B: u8 = A * 2\n", "B"),
    ] {
        let src = format!("{}{consts}{}", gap_constant(), reading(read));
        assert!(faults(&src).is_empty(), "{read}");
        match run(&src, 3) {
            Err(RunError::Limit {
                tick: 1,
                limit: ldh_interp::Limit::Depth,
                at,
            }) => assert!(at.starts_with('f') && at.ends_with("()"), "{read}: {at}"),
            other => panic!("{read}: {other:?}"),
        }
    }
}

#[test]
fn a_real_fault_still_stops_power_on_beside_a_constant_the_interpreter_does_not_run() {
    // Before and after the gap in declaration order.
    for src in [
        format!("{ZERO}let B: u8 = 10 / zero()\n{}{SCENE}", gap_constant()),
        format!("{ZERO}{}let B: u8 = 10 / zero()\n{SCENE}", gap_constant()),
    ] {
        match run(&src, 3) {
            Err(RunError::Debug {
                tick: 0,
                check: DebugCheck::DivisionByZero,
            }) => {}
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_constant_read_inside_a_definition_s_fn_does_not_reset_its_steps() {
    // A's definition spins about 60 steps, reads C through `c()` (C,
    // declared after A, is evaluated then, under a budget of its own),
    // then spins 60 more: past 100, counted across C's evaluation, which
    // takes a step or two.
    let src = format!(
        "fn spin() -> u8 {{\n  var n: u8 = 0\n  while n < 20 max 20 {{\n    n += 1\n  }}\n  return n\n}}\nfn c() -> u8 {{\n  return C\n}}\nlet A: u8 = spin() + c() + spin()\nlet C: u8 = 1\n{SCENE}"
    );
    let ds = faults_within(&src, 100);
    assert_eq!(ds.len(), 1, "{ds:#?}");
    assert!(
        ds[0]
            .message
            .starts_with("let A cannot be computed: its evaluation ran past the step budget"),
        "{ds:#?}"
    );
    assert!(faults_within(&src, 1_000).is_empty());
}
