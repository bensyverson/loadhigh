//! Review rv76 F1 in the library: whatever stops a run part way through a
//! tick, the state a [`play`] session keeps is the one at the last tick
//! boundary (the last whole tick's record, the one a trace ends with, or
//! power-on's when the stop came in tick 0), never the stopped tick's
//! partial world.

use ldh_interp::{Control, RunError, RunOptions, Verdict, play};

use crate::support::{check, input, parse_clean};

fn go(_: &ldh_interp::Interp<'_>) -> Control {
    Control::Go
}

/// Tick 0 sets `c` to 1; tick 1 sets it to 200, then overflows it.
const DEBUG_IN_TICK_1: &str = "\
game Demo { target: dmg, edition: 1 }
var c: u8 = 0
scene Play {
  c = 1
  yield
  c = 200
  c = c + c
  loop { yield }
}
start Play
";

/// Tick 0 sets `c` to 200, then overflows it.
const DEBUG_IN_TICK_0: &str = "\
game Demo { target: dmg, edition: 1 }
var c: u8 = 0
scene Play {
  c = 200
  c = c + c
  loop { yield }
}
start Play
";

/// Tick 1's `goto T` moves to T in phase 5, and T's field default
/// overflows as it starts, in the same tick.
const GOTO_THEN_DEBUG: &str = "\
game Demo { target: dmg, edition: 1 }
var v: u8 = 200
scene Play {
  yield
  goto T
}
scene T {
  f: u8 = v + v
  loop { yield }
}
start Play
";

#[test]
fn a_debug_check_mid_tick_keeps_the_last_whole_ticks_state() {
    let files = parse_clean("d.ldh", DEBUG_IN_TICK_1);
    let checked = check(&files);
    let s = play(&checked, &RunOptions::default(), &input(5, &[]), &mut go).unwrap();
    assert!(
        matches!(s.end, Err(RunError::Debug { tick: 1, .. })),
        "{:?}",
        s.end
    );
    // With --allow-debug the run holds, and the state is the same.
    assert_eq!(s.verdict(true), Ok(Verdict::Holds));
    let r = s.record().expect("tick 0 was whole");
    assert_eq!((s.ticks(), r.tick, r.vars["c"]), (1, 1, 1));
}

#[test]
fn a_stop_in_tick_0_keeps_power_ons_state() {
    let files = parse_clean("d.ldh", DEBUG_IN_TICK_0);
    let checked = check(&files);
    let s = play(&checked, &RunOptions::default(), &input(5, &[]), &mut go).unwrap();
    assert!(
        matches!(s.end, Err(RunError::Debug { tick: 0, .. })),
        "{:?}",
        s.end
    );
    let r = s.record().expect("power-on was whole");
    assert_eq!((s.ticks(), r.tick, r.vars["c"]), (0, 0, 0));
}

#[test]
fn the_scene_a_stop_reports_is_the_kept_states() {
    let files = parse_clean("g.ldh", GOTO_THEN_DEBUG);
    let checked = check(&files);
    let s = play(&checked, &RunOptions::default(), &input(5, &[]), &mut go).unwrap();
    assert!(
        matches!(s.end, Err(RunError::Debug { tick: 1, .. })),
        "{:?}",
        s.end
    );
    let r = s.record().expect("tick 0 was whole");
    assert_eq!(r.scene, "Play");
    assert_eq!(s.scene(), "Play", "the scene beside the state is its own");
}
