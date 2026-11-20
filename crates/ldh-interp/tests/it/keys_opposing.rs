//! D-KEYS-OPPOSING in the interpreter's two key-script readers (04 ▸ 3;
//! rulings ▸ Twelfth round 16): a `--keys` script's `Input`, refused at the
//! host's door by `refuse_opposing`, and a test block's `press` and `hold`,
//! refused at the tick that would hold the pair. Phase 1's reading of the
//! pair as neither stays (semantics.rs), so a run given such an `Input`
//! directly still runs.

use ldh_interp::{
    Control, RunError, STEPS_PER_TICK, TestOptions, TestOutcome, Verdict, refuse_opposing,
    run_tests,
};
use ldh_ir::{Button, Input, KeyChange};

use crate::support::{check, parse_clean};

const MESSAGE: &str = "D-KEYS-OPPOSING: key script holds left and right together at tick 12; phase 1 reads that as neither";

fn input(ticks: u32, keys: &[(u32, &[Button])]) -> Input {
    Input {
        ticks,
        keys: keys
            .iter()
            .map(|(t, h)| KeyChange::from((*t, h.to_vec())))
            .collect(),
        pokes: Vec::new(),
    }
}

#[test]
fn an_input_holding_a_pair_is_refused_at_its_first_tick_with_08s_message() {
    let i = input(30, &[(12, &[Button::Left, Button::Right]), (20, &[])]);
    let e = refuse_opposing(&i).unwrap_err();
    assert_eq!(
        e,
        RunError::KeysOpposing {
            tick: 12,
            a: Button::Left,
            b: Button::Right
        }
    );
    assert_eq!(e.to_string(), MESSAGE);
}

#[test]
fn up_with_down_is_refused_too() {
    let i = input(5, &[(3, &[Button::Down, Button::Up, Button::A])]);
    let e = refuse_opposing(&i).unwrap_err();
    assert!(
        e.to_string()
            .contains("holds up and down together at tick 3"),
        "{e}"
    );
}

#[test]
fn simultaneous_keys_that_do_not_oppose_run() {
    let i = input(
        30,
        &[
            (2, &[Button::Right, Button::A]),
            (5, &[Button::Up, Button::Left, Button::Start]),
        ],
    );
    assert_eq!(refuse_opposing(&i), Ok(()));
}

#[test]
fn a_pair_that_starts_past_the_last_tick_is_never_held() {
    let i = input(10, &[(10, &[Button::Up, Button::Down])]);
    assert_eq!(refuse_opposing(&i), Ok(()));
}

const GAME: &str = "game K { target: dmg, edition: 1 }
var n: u8 = 0
scene S {
  every frame { n += 1 }
  loop { yield }
}
start S
";

fn tests(body: &str) -> Vec<(TestOutcome, String)> {
    let src = format!("{GAME}{body}");
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let run = run_tests(&checked, &options, &mut || Control::Go).unwrap();
    run.reports
        .iter()
        .map(|r| (r.outcome.clone(), r.name.clone()))
        .collect()
}

fn stopped_at(outcome: &TestOutcome) -> Option<&RunError> {
    match outcome {
        TestOutcome::Stopped { error, .. } => Some(error),
        _ => None,
    }
}

#[test]
fn a_press_of_both_directions_stops_the_test_before_its_tick() {
    let got = tests("test A \"mash\" {\n  tick 2\n  press left, right\n  expect n == 3\n}\n");
    let e = stopped_at(&got[0].0).unwrap_or_else(|| panic!("{:?}", got[0].0));
    assert_eq!(
        *e,
        RunError::KeysOpposing {
            tick: 2,
            a: Button::Left,
            b: Button::Right
        }
    );
}

#[test]
fn a_hold_left_open_and_a_press_of_right_meet_at_the_press_tick() {
    let src = "test A \"held\" {\n  hold left until n == 2 within 5\n  press right\n}\n";
    let got = tests(src);
    let e = stopped_at(&got[0].0).unwrap_or_else(|| panic!("{:?}", got[0].0));
    match e {
        RunError::KeysOpposing { a, b, .. } => assert_eq!((*a, *b), (Button::Left, Button::Right)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn releasing_one_before_pressing_the_other_runs() {
    let src = "test A \"released\" {\n  hold left until n == 2 within 5\n  release left\n  press right\n  expect n == 3\n}\n\
               test B \"non-opposing\" {\n  press right, a\n  expect n == 1\n}\n";
    let got = tests(src);
    assert_eq!(got[0].0, TestOutcome::Passed, "{:?}", got[0]);
    assert_eq!(got[1].0, TestOutcome::Passed, "{:?}", got[1]);
}

#[test]
fn the_test_run_answers_bad_keys_naming_the_test() {
    let src = format!(
        "{GAME}test Fine \"ok\" {{\n  press a\n}}\ntest Bad \"mash\" {{\n  press up, down\n}}\n"
    );
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let options = TestOptions {
        only: None,
        step_budget: STEPS_PER_TICK,
    };
    let run = run_tests(&checked, &options, &mut || Control::Go).unwrap();
    match run.verdict() {
        Verdict::BadKeys { error, test } => {
            assert!(
                matches!(error, RunError::KeysOpposing { tick: 0, .. }),
                "{error:?}"
            );
            assert_eq!(test, Some("Bad"));
        }
        other => panic!("{other:?}"),
    }
}
