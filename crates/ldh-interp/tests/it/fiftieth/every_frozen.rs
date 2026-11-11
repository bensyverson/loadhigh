//! An `every N` firing that comes due in a tick frozen after phase 2 is
//! delayed to the handler's first unfrozen turn, not dropped (rulings ▸
//! Fiftieth round 3; question 322 (b); 04 ▸ 3). The timer keeps counting
//! from the tick it came due, so the firings after the delayed one keep
//! their phase (question 353 records the other reading).

use super::{records, var};

/// Q issues `suspend others` in tick 4, before P's turn in the walk, the
/// tick P's `every 3` comes due; Q kills itself inside the body in tick 5,
/// so the suspension ends in tick 5's phase 5. Tick 6 is P's first
/// unfrozen turn, and phase 2 counts its timer there: the delayed firing
/// runs in tick 6, and the next comes in tick 8, three counted ticks
/// after tick 4 (tick 5, frozen at phase 2, did not count), not in tick 9.
#[test]
fn a_delayed_firing_keeps_the_timers_phase() {
    let src = "var n: u8 = 0
actor Q 8x8 {
  wait 3
  suspend others {
    yield
    kill self
  }
}
actor P 8x8 {
  every 3 {
    n += 1
  }
  loop { yield }
}
scene S {
  spawn Q
  spawn P
  loop { yield }
}
start S
";
    let r = records(src, 12, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 2, 3]);
}

/// A firing that comes due while the handler is still busy with the last
/// one is dropped at its unfrozen turn, as before: it does not wait for
/// the handler to be idle. `every 3` from tick 1 fires in tick 4 and waits
/// to tick 8; the firing due in tick 7 is lost, so the next is tick 10.
#[test]
fn a_firing_due_while_busy_is_dropped_not_delayed() {
    let src = "var n: u8 = 0
actor P 8x8 {
  every 3 {
    n += 1
    wait 4
  }
  loop { yield }
}
scene S {
  spawn P
  loop { yield }
}
start S
";
    let r = records(src, 11, &[]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 2]);
}
