//! Review rv72's probes of commit b4dc1a60 (the run session and the test
//! runner). Each is ignored with its finding and fails under
//! `--include-ignored` while the finding stands.

use ldh_interp::{
    Control, Interp, RunEnd, STEPS_PER_TICK, TestOptions, TestOutcome, TestReport, drive, run_tests,
};

use ldh_ir::Input;

use crate::support::{check, parse_clean};

const GAME: &str = "\
game Tests { target: dmg, edition: 1 }

var n: u8 = 0
var edges: u8 = 0
var x: u16 = 0

scene Count {
  every frame {
    if held.a { n += 1 }
    if pressed.a { edges += 1 }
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

fn reports(body: &str, step_budget: u32) -> Vec<TestReport> {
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
    run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports
}

fn one(body: &str) -> TestOutcome {
    let r = reports(body, STEPS_PER_TICK);
    assert_eq!(r.len(), 1);
    r[0].outcome.clone()
}

/// 07 ▸ `ldh test` lists `expect lag`/`expect tear` as ROM-only; the
/// runner screens only a plain `expect` for them, so `expect within`
/// reading `lag` stops the test as an error instead of reporting rom-only.
#[test]
#[ignore = "rv72 F2: expect within N reading lag is an error, not rom-only"]
fn rv72_expect_within_reading_lag_is_rom_only() {
    match one("test T \"x\" in Count {\n  expect within 3: lag == 0\n}\n") {
        TestOutcome::RomOnly(_) => {}
        other => panic!("{other:?}"),
    }
}

/// A failing `expect a && b` whose left side is false: the message's
/// `sides` evaluates the right side, which the condition never evaluated,
/// so a right side that faults turns the failure into an error naming a
/// fault the test never caused.
#[test]
#[ignore = "rv72 F3: a failed expect's message evaluates a short-circuited side"]
fn rv72_a_failed_short_circuit_expect_is_a_failure() {
    match one("test T \"x\" in Count {\n  expect n != 0 && 10 / n == 1\n}\n") {
        TestOutcome::Failed(_) => {}
        other => panic!("{other:?}"),
    }
}

/// The step budget bounds one tick (rulings ▸ Seventy-third round 9). The
/// harness runs a test's own statements between ticks without resetting
/// the tick's count, so statements after a tick that fit its budget add
/// to that tick's steps and stop the test with StepBudget although no
/// tick ran past it.
#[test]
#[ignore = "rv72 F5: test statements between ticks count against the last tick's step budget"]
fn rv72_test_statements_do_not_spend_the_ticks_step_budget() {
    // Find a budget the Busy tick fits with no statements after it.
    let tick_only = "test T \"x\" in Busy {\n  tick 1\n}\n";
    let budget = (1..400)
        .find(|&b| reports(tick_only, b)[0].outcome == TestOutcome::Passed)
        .expect("some budget fits one tick");
    let sets: String = "  set n = 0\n".repeat(10);
    let body = format!("test T \"x\" in Busy {{\n  tick 1\n{sets}}}\n");
    let r = reports(&body, budget);
    assert_eq!(r[0].outcome, TestOutcome::Passed, "budget {budget}");
}

/// The host's guard is asked after the last tick too: a Stop there makes
/// `drive` report the run stopped after every tick ran, so `ldh run` exits
/// 3 (wall_guard) for a run that finished.
#[test]
#[ignore = "rv72 F6: a guard firing after the last tick reports a finished run as stopped"]
fn rv72_a_stop_after_the_last_tick_is_a_finished_run() {
    let files = parse_clean("t.ldh", GAME);
    let checked = check(&files);
    let input = Input {
        ticks: 5,
        keys: vec![],
        pokes: vec![],
    };
    let mut interp = Interp::new(&checked).unwrap();
    let end = drive(&mut interp, &input, &mut |i| {
        if i.ticks() == 5 {
            Control::Stop
        } else {
            Control::Go
        }
    })
    .unwrap();
    assert_eq!(end, RunEnd::Finished);
}
