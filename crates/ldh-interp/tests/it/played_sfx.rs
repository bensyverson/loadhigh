//! `played(s)` (07 ▸ `ldh test`, What the screen and the speaker gave):
//! true when a `play s` ran in the tick just run, by name or through a
//! handle; false for another sound, and once a tick has passed without it.

use ldh_interp::{Control, STEPS_PER_TICK, TestOptions, TestOutcome, run_tests};

use crate::support::{check, parse_clean};

const GAME: &str = "\
game Sounds { target: dmg, edition: 1 }

sfx boop beep

proc sound(s: sfx) { play s }

scene Main {
  wait 1
  play boop
  wait 1
  sound(beep)
  wait press a
  play boop
}

start Main
";

fn outcome(name: &str, body: &str) -> TestOutcome {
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
        only: Some(name.to_owned()),
        step_budget: STEPS_PER_TICK,
    };
    let mut reports = run_tests(&checked, &options, &mut || Control::Go)
        .unwrap()
        .reports;
    assert_eq!(reports.len(), 1);
    reports.remove(0).outcome
}

fn passes(name: &str, body: &str) {
    let o = outcome(name, body);
    assert!(matches!(o, TestOutcome::Passed), "{o:?}");
}

#[test]
fn nothing_has_played_before_the_first_play() {
    passes(
        "S1",
        "test S1 \"none\" {\n  tick 1\n  expect !played(boop) && !played(beep)\n}",
    );
}

#[test]
fn a_play_counts_in_the_tick_that_ran_it() {
    passes(
        "S2",
        "test S2 \"named\" {\n  tick 2\n  expect played(boop) && !played(beep)\n}",
    );
}

#[test]
fn a_play_through_a_handle_counts_and_the_last_tick_s_play_is_forgotten() {
    passes(
        "S3",
        "test S3 \"handle\" {\n  tick 3\n  expect played(beep) && !played(boop)\n  tick 1\n  expect !played(beep)\n}",
    );
}

#[test]
fn a_press_tick_counts() {
    passes(
        "S4",
        "test S4 \"press\" {\n  tick 4\n  press a\n  expect played(boop)\n}",
    );
}
