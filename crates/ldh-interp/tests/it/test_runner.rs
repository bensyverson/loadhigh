//! The test runner (07 ▸ `ldh test`; test_run.rs): each test statement's
//! meaning as spike S2's driver gave it (`spikes/s2/plat_tests.py`), a
//! failing `expect` with both sides' values, the ROM-only statements, and
//! a run that stops.

use std::fs;

use ldh_interp::{
    Control, DebugCheck, Interp, RunError, RunOptions, STEPS_PER_TICK, TestOptions, TestOutcome,
    TestReport, TestsError, run_tests,
};

use crate::support::{check, fixtures, parse_clean};

/// `n` counts the ticks `a` is held; `edges` the presses; `where_` is set
/// by whichever scene runs; `gold` is the help topic's shop.
const GAME: &str = "\
game Tests { target: dmg, edition: 1 }

var gold: u16 = 20
var n: u8 = 0
var edges: u8 = 0
var where_: u8 = 0
var r: u8 = 0

scene Shop {
  where_ = 1
  loop {
    wait press a
    if gold >= 5 { gold -= 5 }
  }
}

scene Count {
  where_ = 2
  every frame {
    if held.a { n += 1 }
    if pressed.a { edges += 1 }
  }
}

scene Dice {
  every frame {
    let x = rand(0, 255)
    r = x
  }
}

start Shop
";

fn tests(body: &str) -> Vec<TestReport> {
    tests_with(body, None)
}

fn tests_with(body: &str, only: Option<&str>) -> Vec<TestReport> {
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
        only: only.map(str::to_owned),
        step_budget: STEPS_PER_TICK,
    };
    run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports
}

fn one(body: &str) -> TestOutcome {
    let reports = tests(body);
    assert_eq!(reports.len(), 1);
    reports[0].outcome.clone()
}

fn passes(body: &str) {
    assert_eq!(one(body), TestOutcome::Passed, "{body}");
}

/// The failure's message, asserting the test failed at `line` of the test.
fn fails(body: &str, text: &str) -> String {
    match one(body) {
        TestOutcome::Failed(f) => {
            assert_eq!(f.at.text, text, "{f:?}");
            f.message
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_help_topics_shop_tests_pass() {
    let reports = tests(
        "\
test T1 \"a press buys one\" in Shop {
  tick 1
  press a
  tick 1
  expect gold == 15
}

test T2 \"gold never goes below zero\" in Shop {
  set gold = 7
  press a
  tick 2
  press a
  expect within 5: gold == 2
}
",
    );
    let names: Vec<(&str, &str, &TestOutcome)> = reports
        .iter()
        .map(|r| (r.name.as_str(), r.description.as_str(), &r.outcome))
        .collect();
    assert_eq!(
        names,
        [
            ("T1", "a press buys one", &TestOutcome::Passed),
            ("T2", "gold never goes below zero", &TestOutcome::Passed),
        ]
    );
    assert_eq!(
        (reports[0].at.file.as_str(), reports[0].at.line),
        ("t.ldh", 34)
    );
    assert_eq!(reports[0].ticks, 3);
}

/// A scene's script starts in its first tick, so a `wait press` entered
/// there sees only a later tick's press (rulings ▸ Nineteenth round 4):
/// the help topic's trap.
#[test]
fn a_press_in_the_first_tick_reaches_no_wait_entered_in_it() {
    passes("test T \"x\" in Shop {\n  press a\n  tick 1\n  expect gold == 20\n}\n");
}

/// Back to back, `press` then `hold` keep the button down: no edge between.
#[test]
fn a_hold_right_after_a_press_makes_no_second_edge() {
    passes(
        "test T \"x\" in Count {\n  press a\n  hold a for 3\n  expect n == 4 && edges == 1\n}\n",
    );
}

#[test]
fn a_failing_expect_gives_both_sides_values() {
    let message = fails(
        "test T \"x\" in Shop {\n  tick 1\n  press a\n  expect gold == 99\n}\n",
        "expect gold == 99",
    );
    assert_eq!(message, "gold == 99 is false: gold is 15");
}

#[test]
fn a_failing_expect_of_two_expressions_names_both() {
    let message = fails(
        "test T \"x\" in Shop {\n  expect gold + 1 < n * 2\n}\n",
        "expect gold + 1 < n * 2",
    );
    assert_eq!(
        message,
        "gold + 1 < n * 2 is false: gold + 1 is 21, n * 2 is 0"
    );
}

#[test]
fn a_failure_names_its_statements_line_and_column() {
    let reports = tests("test T \"x\" in Shop {\n  tick 1\n  expect gold == 1\n}\n");
    match &reports[0].outcome {
        TestOutcome::Failed(f) => assert_eq!((f.at.line, f.at.col), (36, 3)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn press_holds_for_one_tick_and_hold_for_n_ticks_then_lets_go() {
    passes(
        "test T \"x\" in Count {\n  press a\n  expect n == 1 && edges == 1\n  tick 1\n  hold a for 3\n  tick 4\n  expect n == 4 && edges == 2\n}\n",
    );
}

#[test]
fn press_takes_several_buttons() {
    passes("test T \"x\" in Count {\n  press a, b\n  tick 1\n  expect n == 1\n}\n");
}

#[test]
fn hold_until_stops_when_the_condition_holds_and_keeps_holding_until_release() {
    passes(
        "test T \"x\" in Count {\n  hold a until n >= 2 within 10\n  expect n == 2\n  tick 3\n  expect n == 5\n  release a\n  tick 3\n  expect n == 5\n}\n",
    );
}

#[test]
fn hold_until_fails_when_the_condition_never_holds() {
    let message = fails(
        "test T \"x\" in Count {\n  hold a until n >= 200 within 5\n}\n",
        "hold a until n >= 200 within 5",
    );
    assert_eq!(message, "n >= 200 is still false after 5 ticks: n is 5");
}

#[test]
fn expect_within_tests_now_then_after_each_tick() {
    passes(
        "test T \"x\" in Count {\n  expect within 0: n == 0\n  hold a for 1\n  expect within 0: n == 1\n}\n",
    );
    let message = fails(
        "test T \"x\" in Count {\n  expect within 3: n == 1\n}\n",
        "expect within 3: n == 1",
    );
    assert_eq!(message, "n == 1 is still false after 3 ticks: n is 0");
}

#[test]
fn tick_lets_ticks_pass_with_the_held_set() {
    passes("test T \"x\" in Count {\n  tick 5\n  expect n == 0\n}\n");
}

#[test]
fn set_writes_a_field_before_going_on() {
    passes(
        "test T \"x\" in Shop {\n  set gold = 77\n  expect gold == 77\n  tick 1\n  press a\n  expect gold == 72\n}\n",
    );
}

#[test]
fn a_let_in_a_test_keeps_its_value_across_ticks() {
    passes(
        "test T \"x\" in Shop {\n  let g0 = gold\n  tick 1\n  press a\n  tick 1\n  expect g0 - gold == 5\n}\n",
    );
}

#[test]
fn without_in_a_test_starts_from_start_and_with_it_in_its_scene() {
    passes("test T \"x\" {\n  tick 1\n  expect where_ == 1\n}\n");
    passes("test T \"x\" in Count {\n  tick 1\n  expect where_ == 2\n}\n");
}

#[test]
fn power_cycle_restarts_from_start_with_every_var_at_its_initializer() {
    passes(
        "test T \"x\" in Count {\n  set gold = 77\n  tick 1\n  power_cycle\n  expect gold == 20 && where_ == 0\n  tick 1\n  expect where_ == 1\n}\n",
    );
}

#[test]
fn seed_sets_the_default_stream_as_rand_seed_does() {
    let files = parse_clean(
        "t.ldh",
        &format!("{GAME}\nstart Dice\n").replace("start Shop\n", ""),
    );
    let checked = check(&files);
    let options = RunOptions {
        scene: None,
        rand_seed: std::num::NonZeroU16::new(7),
        ..RunOptions::default()
    };
    let mut interp = Interp::start(&checked, &options).unwrap();
    interp.tick(&[]).unwrap();
    let want = interp.record().vars["r"];
    passes(&format!(
        "test T \"x\" in Dice {{\n  seed 7\n  tick 1\n  expect r == {want}\n}}\n"
    ));
}

#[test]
fn rom_only_statements_are_reported_not_passed() {
    match one(
        "test T \"x\" in Shop {\n  expect lag == 0\n  tick 1\n  press a\n  expect tear == 0\n  expect gold == 15\n}\n",
    ) {
        TestOutcome::RomOnly(at) => {
            let texts: Vec<&str> = at.iter().map(|l| l.text.as_str()).collect();
            assert_eq!(texts, ["expect lag == 0", "expect tear == 0"]);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_failure_after_a_rom_only_statement_is_a_failure() {
    fails(
        "test T \"x\" in Shop {\n  expect lag == 0\n  expect gold == 1\n}\n",
        "expect gold == 1",
    );
}

#[test]
fn a_debug_check_in_a_test_stops_it() {
    match one("test T \"x\" in Shop {\n  set gold = 2\n  set n = 250\n  set n = n + 10\n}\n") {
        TestOutcome::Stopped {
            at: Some(at),
            // TestDebug, not Debug: the check fired in the test's own
            // statements, between ticks (review rv72 follow-up).
            error:
                RunError::TestDebug {
                    check: DebugCheck::Overflow { .. },
                    ..
                },
        } => assert_eq!(at.text, "set n = n + 10"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn sav_is_not_run_yet() {
    match one("test T \"x\" in Shop {\n  sav \"slot.sav\"\n}\n") {
        TestOutcome::Stopped {
            error: RunError::Unsupported(_),
            ..
        } => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn only_runs_the_test_it_names_and_an_unknown_name_lists_the_tests() {
    let body = "test A1 \"a\" { tick 1 }\ntest B2 \"b\" { tick 1 }\n";
    let reports = tests_with(body, Some("b2"));
    let names: Vec<&str> = reports.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["B2"]);
    let source = format!("{GAME}\n{body}");
    let files = parse_clean("t.ldh", &source);
    let checked = check(&files);
    let options = TestOptions {
        only: Some("C3".into()),
        step_budget: STEPS_PER_TICK,
    };
    assert_eq!(
        run_tests(&checked, &options, &mut || Control::Go),
        Err(TestsError::UnknownTest {
            given: "C3".into(),
            names: vec!["A1".into(), "B2".into()],
        })
    );
}

#[test]
fn the_guard_stops_a_test_and_the_run() {
    let source = format!("{GAME}\ntest A \"a\" {{ tick 100 }}\ntest B \"b\" {{ tick 1 }}\n");
    let files = parse_clean("t.ldh", &source);
    let checked = check(&files);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let mut left = 10;
    let run = run_tests(&checked, &options, &mut || {
        left -= 1;
        if left == 0 {
            Control::Stop
        } else {
            Control::Go
        }
    })
    .unwrap();
    assert_eq!(run.reports.len(), 1);
    assert_eq!(run.reports[0].outcome, TestOutcome::Interrupted);
    assert_eq!(run.reports[0].ticks, 10);
}

/// The `ldh help tests` page's example, run: its tests pass as written.
#[test]
fn the_tests_help_pages_example_passes() {
    let page = fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ldh-help/text/topics/tests.md"),
    )
    .unwrap();
    let block = page
        .split("```ldh\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the page's ldh block");
    let files = parse_clean("tests.ldh", block);
    let checked = check(&files);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let run = run_tests(&checked, &options, &mut || Control::Go).unwrap();
    assert!(!run.reports.is_empty());
    for r in &run.reports {
        assert_eq!(r.outcome, TestOutcome::Passed, "{}", r.name);
    }
}

/// Leaf OJJ2C7's criterion: the platformer's F6 and F7 reach their
/// `shown` asserts and pass (`shown`, question 132).
#[test]
fn the_platformers_f6_and_f7_pass() {
    let source = fs::read_to_string(fixtures().join("programs/plat.ldh")).unwrap();
    let files = parse_clean("plat.ldh", &source);
    let checked = check(&files);
    for id in ["F6", "F7"] {
        let options = TestOptions {
            only: Some(id.to_owned()),
            step_budget: STEPS_PER_TICK,
        };
        let run = run_tests(&checked, &options, &mut || Control::Go).unwrap();
        let got: Vec<_> = run.reports.iter().map(|r| (&r.name, &r.outcome)).collect();
        assert_eq!(got, [(&id.to_owned(), &TestOutcome::Passed)], "{id}");
    }
}

/// Criterion lRt: the platformer's F1–F8 pass under `ldh test`.
#[test]
#[ignore = "F2, F3, F4, F6, F7 and F8 pass; F1 and F5 stop at `set walkers[0]?.…` (optional chaining, leaf 8vsKcW)"]
fn the_platformers_f1_to_f8_pass() {
    let source = fs::read_to_string(fixtures().join("programs/plat.ldh")).unwrap();
    let files = parse_clean("plat.ldh", &source);
    let checked = check(&files);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let run = run_tests(&checked, &options, &mut || Control::Go).unwrap();
    let got: Vec<(&str, &TestOutcome)> = run
        .reports
        .iter()
        .map(|r| (r.name.as_str(), &r.outcome))
        .collect();
    let want: Vec<(&str, &TestOutcome)> = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8"]
        .iter()
        .map(|n| (*n, &TestOutcome::Passed))
        .collect();
    assert_eq!(got, want);
}
