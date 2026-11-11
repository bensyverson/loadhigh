//! A run-time `wait n` whose count is 0 is a debug check: the interpreter
//! stops (rulings ▸ Fiftieth round 2; question 321 (c); 04 ▸ 4).

use ldh_interp::{DebugCheck, RunError};
use ldh_ir::Button::A;

use super::{outcome, records, var};

fn stops_at_wait_zero(r: Result<Vec<ldh_ir::TraceRecord>, RunError>) -> u32 {
    match r {
        Err(RunError::Debug {
            tick,
            check: DebugCheck::WaitZero,
        }) => tick,
        other => panic!("{:?}", other.map(|_| ())),
    }
}

/// A count computed to 0 in a race branch, in a handler: the run stops in
/// the tick the `wait` is reached.
#[test]
fn a_computed_zero_wait_in_a_race_branch_stops() {
    let src = "var n: u8 = 3
scene S {
  on press a {
    race {
      wait n / 4
    } with {
      wait 9
    }
  }
  loop { yield }
}
start S
";
    assert_eq!(stops_at_wait_zero(outcome(src, 4, &[(2, &[A])])), 2);
}

/// A count of 1 from the same variable waits one tick, as before.
#[test]
fn a_run_time_wait_of_one_still_waits_a_tick() {
    let src = "var z: u8 = 1
var k: u8 = 0
scene S {
  wait z
  k = 1
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 3, &[]), "k"), [0, 1, 1]);
}
