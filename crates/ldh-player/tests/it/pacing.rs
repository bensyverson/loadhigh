//! The fixed-timestep rule: 4194304 / 70224 Hz, a bounded catch-up, and no
//! tick owed twice for one completed frame.

use std::time::Duration;

use ldh_player::{CYCLES_PER_FRAME, CYCLES_PER_SECOND, MAX_CATCH_UP, Pacer};

/// One frame's period, rounded up to a whole nanosecond so it is due.
const PERIOD: Duration = Duration::from_nanos(16_742_707);

#[test]
fn the_rate_is_the_dmgs_not_sixty() {
    assert_eq!(CYCLES_PER_SECOND, 4_194_304);
    assert_eq!(CYCLES_PER_FRAME, 70_224);
    let mut pacer = Pacer::new();
    // 59.7275 Hz: a minute of 1 ms host ticks owes 3583 ticks, not 3600.
    let owed: u32 = (0..60_000)
        .map(|_| pacer.advance(Duration::from_millis(1)))
        .sum();
    assert_eq!(owed, 3583);
}

#[test]
fn a_frame_early_owes_nothing_and_a_frame_on_time_owes_one() {
    let mut pacer = Pacer::new();
    assert_eq!(pacer.advance(PERIOD - Duration::from_millis(1)), 0);
    assert_eq!(pacer.advance(Duration::from_millis(1)), 1);
}

#[test]
fn one_completed_frame_is_never_owed_twice() {
    let mut pacer = Pacer::new();
    assert_eq!(pacer.advance(PERIOD), 1);
    assert_eq!(pacer.advance(Duration::ZERO), 0);
    assert_eq!(pacer.advance(Duration::ZERO), 0);
}

#[test]
fn a_late_host_owes_the_ticks_it_missed_and_keeps_the_fraction() {
    let mut pacer = Pacer::new();
    // Three and a half periods late: three ticks, the half carried.
    assert_eq!(pacer.advance(PERIOD * 3 + PERIOD / 2), 3);
    assert_eq!(pacer.advance(PERIOD / 2 + Duration::from_micros(1)), 1);
}

#[test]
fn a_long_stall_owes_at_most_the_catch_up_and_forgets_the_rest() {
    let mut pacer = Pacer::new();
    assert_eq!(pacer.advance(Duration::from_secs(10)), MAX_CATCH_UP);
    // No debt is left to pay on the next call, or the one after.
    assert_eq!(pacer.advance(Duration::ZERO), 0);
    assert!(pacer.until_next() > PERIOD / 2);
    assert_eq!(pacer.advance(PERIOD), 1);
}

#[test]
fn the_catch_up_bound_is_small_enough_to_hide() {
    // A stall is at most four frames of fast play (about 67 ms).
    assert_eq!(MAX_CATCH_UP, 4);
    let mut pacer = Pacer::new();
    assert_eq!(pacer.advance(PERIOD * 4), 4);
    assert_eq!(pacer.advance(PERIOD * 5), MAX_CATCH_UP);
}

#[test]
fn until_next_counts_down_the_period() {
    let mut pacer = Pacer::new();
    let full = pacer.until_next();
    assert!(full >= PERIOD - Duration::from_nanos(2) && full <= PERIOD);
    pacer.advance(PERIOD / 2);
    let half = pacer.until_next();
    assert!(half < full && half > Duration::ZERO);
    assert_eq!(pacer.advance(half), 1);
}
