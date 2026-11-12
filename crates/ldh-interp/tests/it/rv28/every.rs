//! Delayed `every` firings (rulings ▸ Fiftieth round 3; question 322 (b))
//! where fiftieth/every_frozen.rs did not go.

use super::{records, var};

/// Two `every 3` handlers of one owner, both due in the tick a suspension
/// freezes them after phase 2: both firings are delayed to the first
/// unfrozen turn, and both keep the timer's phase, as the single handler of
/// fiftieth/every_frozen.rs ▸ a_delayed_firing_keeps_the_timers_phase does.
#[test]
fn two_handlers_due_in_one_frozen_tick_both_fire_at_the_unfrozen_turn() {
    let src = "var n: u8 = 0
var m: u8 = 0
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
  every 3 {
    m += 1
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
    let want = [0, 0, 0, 0, 0, 0, 1, 1, 2, 2, 2, 3];
    assert_eq!(var(&r, "n"), want);
    assert_eq!(var(&r, "m"), want);
}

/// A freeze that spans several periods delays one firing, not one per
/// period: phase 2 does not count a frozen handler's timer at all (04 ▸
/// 5), so only the tick frozen after phase 2 can come due. `every 2` from
/// tick 1 fires in tick 3 and comes due in tick 5, where Q's `suspend
/// others` freezes it after phase 2; the freeze lasts to tick 10's phase 5.
/// The delayed firing runs in tick 11, and the timer, which counted tick 5
/// and counts again from tick 11, comes due in tick 12 (the phase is kept,
/// so two firings may be adjacent; question 353 records the other reading).
#[test]
fn a_long_freeze_delays_one_firing() {
    let src = "var n: u8 = 0
actor Q 8x8 {
  wait 4
  suspend others {
    wait 5
    kill self
  }
}
actor P 8x8 {
  every 2 {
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
    let r = records(src, 16, &[]);
    assert_eq!(
        var(&r, "n"),
        [0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3, 3, 4, 4]
    );
}
