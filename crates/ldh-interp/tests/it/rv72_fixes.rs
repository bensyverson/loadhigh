//! Review rv72's fixes beyond its probes (rv72_probes.rs): the verdicts a
//! run and a test run give the host (library + thin executable: which
//! outcomes fail, which exit-3 cause wins, whether a debug check fails a
//! run), the host's guard asked only between ticks, ROM-only reads in
//! every test condition, a failure message that evaluates each side once,
//! and a step budget of the test's own statements apart from the tick's.

use ldh_interp::{
    Control, DEFAULT_LOGIC_TICKS, DebugCheck, Limit, RunEnd, RunError, STEPS_PER_TICK, TestOptions,
    TestOutcome, TestRun, TestStatus, Unsupported, Verdict, run_tests, run_verdict,
};

use crate::support::{check, not_run, parse_clean};

const GAME: &str = "\
game Tests { target: dmg, edition: 1 }

var n: u8 = 0
var x: u16 = 0

proc bump() -> u8 {
  n += 1
  return n
}

proc spin() {
  repeat 100 { x += 1 }
}

fn peek() -> u8 {
  return n
}

scene Count {
  every frame {
    if held.a { n += 1 }
  }
}

scene Busy {
  loop {
    repeat 20 { x += 1 }
    wait 1
  }
}

start Count
";

fn run_with(body: &str, step_budget: u32, guard: &mut dyn FnMut() -> Control) -> TestRun {
    let source = format!("{GAME}\n{body}");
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
        step_budget,
    };
    run_tests(&checked, &options, guard).unwrap()
}

fn run(body: &str) -> TestRun {
    run_with(body, STEPS_PER_TICK, &mut || Control::Go)
}

fn one(body: &str) -> TestOutcome {
    let r = run(body);
    assert_eq!(r.reports.len(), 1);
    r.reports[0].outcome.clone()
}

fn failure(body: &str) -> String {
    match one(body) {
        TestOutcome::Failed(f) => f.message,
        other => panic!("{other:?}"),
    }
}

// ---- verdicts ----------------------------------------------------------

#[test]
fn each_outcome_has_one_status_and_word() {
    let r = run("test A \"a\" in Count {\n  tick 1\n}\n\
         test B \"b\" in Count {\n  expect n == 9\n}\n\
         test C \"c\" in Count {\n  expect lag == 0\n}\n\
         test D \"d\" in Count {\n  set n = 255\n  set n = n + 1\n}\n");
    let statuses: Vec<TestStatus> = r.reports.iter().map(|t| t.outcome.status()).collect();
    assert_eq!(
        statuses,
        [
            TestStatus::Pass,
            TestStatus::Fail,
            TestStatus::RomOnly,
            TestStatus::Error
        ]
    );
    let words: Vec<&str> = statuses.iter().map(|s| s.word()).collect();
    assert_eq!(words, ["pass", "fail", "rom-only", "error"]);
    assert_eq!(TestOutcome::Interrupted.status(), TestStatus::Error);
    let c = r.counts();
    assert_eq!((c.pass, c.fail, c.rom_only, c.error), (1, 1, 1, 1));
    assert_eq!(r.verdict(), Verdict::No);
}

#[test]
fn a_run_of_passes_and_rom_only_holds_and_so_does_one_with_no_tests() {
    let r = run("test A \"a\" in Count {\n  tick 1\n}\n\
         test C \"c\" in Count {\n  expect lag == 0\n}\n");
    assert_eq!(r.verdict(), Verdict::Holds);
    assert_eq!(run("").verdict(), Verdict::Holds);
    assert!(run("").reports.is_empty());
}

#[test]
fn a_test_past_the_step_budget_is_the_step_budget_verdict_naming_it() {
    let r = run_with(
        "test A \"a\" in Count {\n  tick 1\n}\n\
         test B \"b\" in Busy {\n  tick 1\n}\n",
        30,
        &mut || Control::Go,
    );
    match r.verdict() {
        Verdict::StepBudget { error, test } => {
            assert_eq!(test, Some("B"));
            assert!(
                matches!(
                    error,
                    RunError::Limit {
                        limit: Limit::StepBudget,
                        ..
                    }
                ),
                "{error:?}"
            );
        }
        other => panic!("{other:?}"),
    }
}

/// The run ends at the guard's stop, so a step budget in an earlier test
/// is not what ended it: the wall guard wins.
#[test]
fn the_wall_guard_wins_over_an_earlier_step_budget() {
    let mut calls = 0;
    let r = run_with(
        "test B \"b\" in Busy {\n  tick 1\n}\n\
         test C \"c\" in Count {\n  tick 5\n}\n",
        30,
        &mut || {
            calls += 1;
            if calls >= 2 {
                Control::Stop
            } else {
                Control::Go
            }
        },
    );
    assert_eq!(r.reports.len(), 2);
    assert_eq!(
        r.verdict(),
        Verdict::WallGuard {
            ticks: r.reports[1].ticks,
            test: Some("C")
        }
    );
}

#[test]
fn a_runs_verdict_holds_when_it_finished_and_a_debug_check_fails_it_unless_allowed() {
    let finished: Result<RunEnd, RunError> = Ok(RunEnd::Finished);
    assert_eq!(run_verdict(&finished, false), Ok(Verdict::Holds));
    let stopped = Ok(RunEnd::Stopped { ticks: 7 });
    assert_eq!(
        run_verdict(&stopped, false),
        Ok(Verdict::WallGuard {
            ticks: 7,
            test: None
        })
    );
    let debug = Err(RunError::Debug {
        tick: 3,
        check: DebugCheck::DivisionByZero,
    });
    assert_eq!(run_verdict(&debug, false), Ok(Verdict::No));
    assert_eq!(run_verdict(&debug, true), Ok(Verdict::Holds));
    let budget = Err(RunError::Limit {
        tick: 0,
        limit: Limit::StepBudget,
        at: String::new(),
    });
    let Err(e) = &budget else { unreachable!() };
    assert_eq!(
        run_verdict(&budget, false),
        Ok(Verdict::StepBudget {
            error: e,
            test: None
        })
    );
    let unsupported: Result<RunEnd, RunError> = Err(Unsupported::new("x", "").into());
    assert!(run_verdict(&unsupported, false).is_err());
}

#[test]
fn a_run_runs_600_ticks_by_default() {
    assert_eq!(DEFAULT_LOGIC_TICKS, 600);
}

// ---- the guard, asked between ticks ------------------------------------

/// A stop after a test's last tick ends nothing until another tick would
/// run: the test finished.
#[test]
fn a_stop_after_the_last_tests_last_tick_finishes_the_run() {
    let r = run_with(
        "test A \"a\" in Count {\n  tick 1\n  expect n == 0\n}\n",
        STEPS_PER_TICK,
        &mut || Control::Stop,
    );
    assert_eq!(r.reports[0].outcome, TestOutcome::Passed);
    assert_eq!(r.verdict(), Verdict::Holds);
}

#[test]
fn a_stop_after_one_tests_last_tick_interrupts_the_next_before_its_first() {
    let r = run_with(
        "test A \"a\" in Count {\n  tick 1\n}\n\
         test B \"b\" in Count {\n  tick 1\n}\n",
        STEPS_PER_TICK,
        &mut || Control::Stop,
    );
    assert_eq!(r.reports[0].outcome, TestOutcome::Passed);
    assert_eq!(r.reports[1].outcome, TestOutcome::Interrupted);
    assert_eq!(r.reports[1].ticks, 0);
}

// ---- ROM-only reads in every condition ---------------------------------

#[test]
fn hold_until_reading_lag_is_rom_only() {
    match one("test T \"x\" in Count {\n  hold a until lag == 0 within 3\n}\n") {
        TestOutcome::RomOnly(at) => {
            assert_eq!(at[0].text, "hold a until lag == 0 within 3");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rom_only_read_inside_a_conversion_or_a_conditional_is_rom_only() {
    for cond in ["(lag as u16) == 0", "(if n == 0 { lag } else { 0 }) == 0"] {
        match one(&format!(
            "test T \"x\" in Count {{\n  expect within 2: {cond}\n}}\n"
        )) {
            TestOutcome::RomOnly(_) => {}
            other => panic!("{cond}: {other:?}"),
        }
    }
}

// ---- a failure's message evaluates each side once ----------------------

#[test]
fn a_short_circuited_failure_shows_only_the_side_evaluated() {
    assert_eq!(
        failure("test T \"x\" in Count {\n  expect n != 0 && 10 / n == 1\n}\n"),
        "n != 0 && 10 / n == 1 is false: n != 0 is false"
    );
}

/// A failure message evaluated its condition's call again, so a proc there
/// ran twice. Since review rv242 F3 (leaf `yTKvcN`) a proc inside a test's
/// expression is D-PROC-IN-EXPRESSION, as in a body, so the checker keeps
/// such a condition from the interpreter, and a fn, the only call left
/// there, is pure: a second run would show nothing.
#[test]
fn a_failure_does_not_rerun_a_call_in_its_condition() {
    for body in [
        "test T \"x\" in Count {\n  expect bump() == 0\n}\n",
        "test T \"x\" in Count {\n  expect within 2: bump() == 0\n}\n",
    ] {
        let source = format!("{GAME}\n{body}");
        not_run(&parse_clean("t.ldh", &source), "D-PROC-IN-EXPRESSION");
    }
    assert_eq!(
        failure("test T \"x\" in Count {\n  expect peek() == 9\n}\n"),
        "peek() == 9 is false: peek() is 0"
    );
}

// ---- the test's own statements have their own step budget --------------

#[test]
fn a_tests_statements_past_the_step_budget_say_so_naming_the_next_tick() {
    let r = run_with(
        "test T \"x\" in Count {\n  tick 1\n  spin()\n}\n",
        50,
        &mut || Control::Go,
    );
    match &r.reports[0].outcome {
        TestOutcome::Stopped { error, .. } => {
            assert_eq!(
                error.to_string(),
                "the test's own statements ran past the step budget before tick 1, \
                 at `repeat 100 { x += 1 }`"
            );
            assert!(matches!(r.verdict(), Verdict::StepBudget { .. }));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_expect_within_poll_does_not_spend_the_ticks_budget() {
    let tick_only = "test T \"x\" in Busy {\n  tick 1\n}\n";
    let budget = (1..400)
        .find(|&b| {
            run_with(tick_only, b, &mut || Control::Go).reports[0].outcome == TestOutcome::Passed
        })
        .expect("some budget fits one tick");
    // A fn's call, not a proc's, which a test's expression refuses (review
    // rv242 F3).
    let polled = "test T \"x\" in Busy {\n  expect within 1: peek() == 9 || x > 0\n}\n";
    let r = run_with(polled, budget, &mut || Control::Go);
    assert_eq!(r.reports[0].outcome, TestOutcome::Passed, "budget {budget}");
}

// ---- power_cycle --------------------------------------------------------

/// A power cycle does not lift a finger: a button `hold … until` holds
/// stays held across it (07 ▸ ldh test).
#[test]
fn power_cycle_keeps_the_buttons_the_test_holds() {
    let r = run(
        "test T \"x\" in Count {\n  hold a until n == 2 within 5\n  power_cycle\n  set n = 0\n  tick 3\n  expect n == 3\n}\n",
    );
    assert_eq!(r.reports[0].outcome, TestOutcome::Passed);
}

// ---- wording -----------------------------------------------------------

/// A debug check in the test's own statements fired between ticks: it
/// names the tick not yet run, as the step budget's message does.
#[test]
fn a_debug_check_in_a_tests_statements_names_the_next_tick() {
    let r = run("test T \"x\" in Count {\n  tick 2\n  set n = 250\n  set n = n + 10\n}\n");
    match &r.reports[0].outcome {
        TestOutcome::Stopped { error, .. } => {
            assert_eq!(
                error.to_string(),
                "a debug check fired in the test's own statements before tick 2: \
                 250 + 10 does not fit u8 (the ROM gives 4)"
            );
            assert_eq!(error.debug_check().map(|c| c.name()), Some("overflow"));
        }
        other => panic!("{other:?}"),
    }
}

/// `Unsupported`'s `what` is a bare phrase: the message adds "the
/// interpreter does not run … yet" around it, so a phrase that says "yet"
/// itself reads "yet yet" (review rv72, the integrator's follow-up). A
/// checker defect's says no "yet" at all: "the interpreter stopped at …"
/// (review rv210 F2).
#[test]
fn no_unsupported_message_says_yet_twice() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut phrases: Vec<String> = vec![
        ldh_interp::OPTIONAL_VALUE.into(),
        ldh_interp::REFUSED.into(),
        ldh_interp::MISTYPED.into(),
    ];
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        // Each phrase is written in a call or as a `&str` constant.
        for head in ["Unsupported::new(", ": &str ="] {
            for (i, _) in source.match_indices(head) {
                let rest = source[i + head.len()..].trim_start();
                if let Some(body) = rest.strip_prefix('"') {
                    phrases.push(body[..body.find('"').unwrap()].to_owned());
                }
            }
        }
    }
    assert!(phrases.len() > 40, "{}", phrases.len());
    for what in phrases {
        let u = Unsupported::new(Box::leak(what.into_boxed_str()), "");
        let want = usize::from(!u.is_checker_defect());
        let text = RunError::Unsupported(u).to_string();
        assert_eq!(text.matches("yet").count(), want, "{text}");
    }
}
