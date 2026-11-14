//! Review rv75b's fixes in the library: a run from power-on ([`play`])
//! keeps what ran whatever ended it, and a debug check at power-on gets
//! the verdict a tick's gets, `--allow-debug` and all (F2), so `ldh run`
//! and `ldh trace` decide neither.

use ldh_interp::{Control, DebugCheck, RunEnd, RunError, RunOptions, Verdict, play};
use ldh_ir::Input;

use crate::support::{check, input, parse_clean};

/// A scene field's default overflows at power-on, before the first tick.
const POWER_ON: &str = "\
game Demo { target: dmg, edition: 1 }
var v: u8 = 200
scene Play {
  f: u8 = v + v
  wait 9
}
start Play
";

/// Ticks 0 and 1 run; tick 2's loop runs past a step budget of 1,000.
const LONG: &str = "\
game Demo { target: dmg, edition: 1 }
var c: u16 = 0
scene Play {
  yield
  yield
  while true max 60000 {
    c += 1
  }
  loop { yield }
}
start Play
";

fn go(_: &ldh_interp::Interp<'_>) -> Control {
    Control::Go
}

fn budget(steps: u32) -> RunOptions {
    RunOptions {
        step_budget: steps,
        ..RunOptions::default()
    }
}

#[test]
fn a_debug_check_at_power_on_is_a_no_unless_allowed_as_a_ticks_is() {
    let files = parse_clean("p.ldh", POWER_ON);
    let checked = check(&files);
    let s =
        play(&checked, &RunOptions::default(), &input(3, &[]), &mut go).expect("power-on began");
    assert!(s.interp.is_none(), "power-on stopped: no program to run");
    assert!(
        matches!(
            s.end,
            Err(RunError::Debug {
                tick: 0,
                check: DebugCheck::Overflow { .. }
            })
        ),
        "{:?}",
        s.end
    );
    assert_eq!(s.verdict(false), Ok(Verdict::No));
    assert_eq!(s.verdict(true), Ok(Verdict::Holds));
    assert_eq!((s.ticks(), s.scene()), (0, "Play"));
    assert_eq!(s.record(), None);
}

#[test]
fn an_error_before_power_on_is_no_session() {
    let files = parse_clean("p.ldh", POWER_ON);
    let checked = check(&files);
    let options = RunOptions {
        scene: Some("Nowhere".into()),
        ..RunOptions::default()
    };
    assert!(matches!(
        play(&checked, &options, &input(3, &[]), &mut go),
        Err(RunError::UnknownScene { .. })
    ));
}

#[test]
fn a_run_the_step_budget_ends_keeps_the_ticks_before_it_and_its_state() {
    let files = parse_clean("l.ldh", LONG);
    let checked = check(&files);
    let mut seen = 0;
    let s = play(&checked, &budget(1000), &input(5, &[]), &mut |_| {
        seen += 1;
        Control::Go
    })
    .expect("power-on began");
    assert_eq!(seen, 2, "the host saw ticks 0 and 1");
    assert_eq!(s.ticks(), 2);
    assert!(matches!(s.verdict(false), Ok(Verdict::StepBudget { .. })));
    // The last whole tick's state (review rv76 F1): tick 2's loop had
    // added to `c` when the budget stopped it, and none of that is kept.
    let r = s.record().expect("the last whole tick's state");
    assert_eq!((r.tick, r.vars["c"]), (2, 0));
    assert_eq!(s.scene(), "Play");
}

#[test]
fn a_finished_run_holds_and_ran_every_tick() {
    let files = parse_clean("l.ldh", LONG);
    let checked = check(&files);
    let s = play(&checked, &RunOptions::default(), &input(2, &[]), &mut go).unwrap();
    assert!(matches!(s.end, Ok(RunEnd::Finished)));
    assert_eq!(s.verdict(false), Ok(Verdict::Holds));
    assert_eq!(s.ticks(), 2);
    let empty = Input {
        ticks: 0,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let s = play(&checked, &RunOptions::default(), &empty, &mut go).unwrap();
    assert_eq!((s.ticks(), s.record().map(|r| r.tick)), (0, Some(0)));
}
