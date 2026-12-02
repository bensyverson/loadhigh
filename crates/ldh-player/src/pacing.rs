//! Fixed-timestep pacing at the DMG's real frame rate.
//!
//! The host owns the clock and says how long it has been; the pacer owes
//! it whole ticks. Time is held as nanoseconds times the DMG's clock rate,
//! so a frame is exactly [`CYCLES_PER_FRAME`] nanosecond-seconds and no
//! rounding of the 16.7427 ms period drifts the rate over a long session.

use core::time::Duration;

/// The DMG's clock, in cycles a second.
pub const CYCLES_PER_SECOND: u64 = 4_194_304;

/// The cycles of one frame: 154 lines of 456.
pub const CYCLES_PER_FRAME: u64 = 70_224;

/// The most ticks one [`Pacer::advance`] owes, however late the host is.
pub const MAX_CATCH_UP: u32 = 4;

const NS_PER_SECOND: u128 = 1_000_000_000;

/// One frame, in the pacer's unit: nanoseconds times cycles a second.
const FRAME: u128 = CYCLES_PER_FRAME as u128 * NS_PER_SECOND;

/// The host's clock turned into whole ticks.
#[derive(Clone, Debug, Default)]
pub struct Pacer {
    /// The time passed that no tick has used yet, always under a frame.
    owed: u128,
}

impl Pacer {
    pub fn new() -> Self {
        Pacer::default()
    }

    /// Takes `elapsed` host time since the last call and returns the ticks
    /// now due. A frame is owed once: the fraction left over is carried,
    /// and a stall owes at most [`MAX_CATCH_UP`] ticks, the rest of what it
    /// missed forgotten rather than played at speed.
    pub fn advance(&mut self, elapsed: Duration) -> u32 {
        self.owed += elapsed.as_nanos() * u128::from(CYCLES_PER_SECOND);
        let due = self.owed / FRAME;
        self.owed %= FRAME;
        if due > u128::from(MAX_CATCH_UP) {
            self.owed = 0;
            return MAX_CATCH_UP;
        }
        due as u32
    }

    /// How long until the next tick is due, rounded up to a nanosecond so
    /// that waiting it out makes [`Pacer::advance`] owe one.
    pub fn until_next(&self) -> Duration {
        let left = FRAME - self.owed;
        let per_ns = u128::from(CYCLES_PER_SECOND);
        let ns = left.div_ceil(per_ns);
        Duration::from_nanos(ns as u64)
    }
}
