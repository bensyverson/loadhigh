//! The length counter shared by all four channels.

/// A channel's length counter: counts down on sequencer steps 0, 2, 4 and 6
/// while enabled, and ends the note at zero.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Length {
    counter: u16,
    max: u16,
    enabled: bool,
}

impl Length {
    pub(crate) const fn new(max: u16) -> Length {
        Length {
            counter: 0,
            max,
            enabled: false,
        }
    }

    /// NRx1's length field: the counter becomes `max - value`.
    pub(crate) fn load(&mut self, value: u8) {
        self.counter = self.max - u16::from(value);
    }

    /// A length-clock step. Returns whether the note ends.
    pub(crate) fn clock(&mut self) -> bool {
        if self.enabled && self.counter > 0 {
            self.counter -= 1;
            return self.counter == 0;
        }
        false
    }

    /// NRx4 bit 6. Enabling it in the first half of a length period (the next
    /// step does not clock length) clocks once at once. Returns whether the
    /// note ends.
    pub(crate) fn set_enabled(&mut self, enabled: bool, next_step_odd: bool) -> bool {
        let extra = !self.enabled && enabled && next_step_odd;
        self.enabled = enabled;
        if extra && self.counter > 0 {
            self.counter -= 1;
            return self.counter == 0;
        }
        false
    }

    /// A trigger on an empty counter reloads it, one short when length is on
    /// and the next step does not clock length.
    pub(crate) fn trigger(&mut self, next_step_odd: bool) {
        if self.counter == 0 {
            self.counter = self.max;
            if self.enabled && next_step_odd {
                self.counter -= 1;
            }
        }
    }

    /// Power off: the DMG keeps the counter, but length stops being enabled.
    pub(crate) fn power_off(&mut self) {
        self.enabled = false;
    }
}
