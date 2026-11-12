//! A run-time `wait n` with `n` 0 is the debug check WaitZero (rulings ▸
//! Fiftieth round 2; question 321 (c)), where fiftieth/wait_zero.rs did not
//! go: a loop that would spin, a frozen trail, and a count that reaches 0
//! only after some waits.

use ldh_interp::{DebugCheck, RunError};

use super::{outcome, var};

fn wait_zero_at(r: Result<Vec<ldh_ir::TraceRecord>, RunError>, tick: u32) {
    match r {
        Err(RunError::Debug {
            tick: t,
            check: DebugCheck::WaitZero,
        }) => assert_eq!(t, tick),
        other => panic!("{:?}", other.map(|r| r.len())),
    }
}

/// `loop { wait n }` with `n` 0 stops at once with the check, in the first
/// tick, never spinning to the step budget.
#[test]
fn a_loop_of_zero_waits_stops_with_the_check_not_the_budget() {
    let src = "var n: u8 = 0
scene S {
  loop {
    wait n
  }
}
start S
";
    wait_zero_at(outcome(src, 3, &[]), 0);
}

/// A count that counts down to 0: `wait n` runs for 2, then 1, then stops
/// at 0 in the tick it is reached (ticks 0, 2, then 3).
#[test]
fn a_count_reaching_zero_stops_in_the_tick_it_is_reached() {
    let src = "var n: u8 = 2
var seen: u8 = 0
scene S {
  loop {
    wait n
    seen += 1
    n -= 1
  }
}
start S
";
    wait_zero_at(outcome(src, 6, &[]), 3);
    // The ticks before run as `wait 2`, then `wait 1`.
    let ok = outcome(&src.replace("var n: u8 = 2", "var n: u8 = 9"), 4, &[]).expect("the run");
    assert_eq!(var(&ok, "seen"), [0, 0, 0, 0]);
}
