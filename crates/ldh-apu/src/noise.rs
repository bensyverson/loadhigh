//! The noise channel: a linear-feedback shift register on a divided clock.

use crate::envelope::Envelope;
use crate::length::Length;

/// T-cycles a noise trigger adds before its first LFSR clock: the 64 T by
/// which SameBoy's channel edges reach the output late (see pulse.rs), and
/// a quarter of the clock period, which is where its free-running divider
/// leaves the first clock on average (measured, not derived: the oracle's
/// phase depends on a divider this model does not keep).
const OUTPUT_LAG: u32 = 68;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Noise {
    /// NR43.
    polynomial: u8,
    lfsr: u16,
    timer: u32,
    pub(crate) length: Length,
    pub(crate) envelope: Envelope,
    pub(crate) on: bool,
}

impl Noise {
    pub(crate) fn new() -> Noise {
        Noise {
            polynomial: 0,
            lfsr: 0x7FFF,
            timer: 0,
            length: Length::new(64),
            envelope: Envelope::default(),
            on: false,
        }
    }

    pub(crate) fn dac(&self) -> bool {
        self.envelope.dac()
    }

    /// T-cycles between LFSR clocks: 8 or 16 times the divisor code, shifted
    /// left by the clock shift.
    fn period(&self) -> u32 {
        let code = u32::from(self.polynomial & 7);
        let divisor = if code == 0 { 8 } else { 16 * code };
        divisor << (self.polynomial >> 4)
    }

    pub(crate) fn level(&self) -> u8 {
        if self.on && self.lfsr & 1 == 0 {
            self.envelope.volume
        } else {
            0
        }
    }

    pub(crate) fn tick(&mut self) {
        if self.timer > 0 {
            self.timer -= 1;
        }
        if self.timer == 0 {
            self.timer = self.period();
            // Shifts of 14 and 15 stop the register.
            if self.polynomial >> 4 < 14 {
                let bit = (self.lfsr ^ self.lfsr >> 1) & 1;
                self.lfsr = self.lfsr >> 1 | bit << 14;
                if self.polynomial & 8 != 0 {
                    self.lfsr = self.lfsr & !0x40 | bit << 6;
                }
            }
        }
    }

    pub(crate) fn write(&mut self, reg: u8, value: u8, next_step_odd: bool) {
        match reg {
            1 => self.length.load(value & 0x3F),
            2 => {
                self.envelope.write(value, self.on);
                if !self.envelope.dac() {
                    self.on = false;
                }
            }
            3 => self.polynomial = value,
            4 => {
                if self.length.set_enabled(value & 0x40 != 0, next_step_odd) {
                    self.on = false;
                }
                if value & 0x80 != 0 {
                    self.length.trigger(next_step_odd);
                    self.lfsr = 0x7FFF;
                    self.timer = self.period() * 5 / 4 + OUTPUT_LAG;
                    self.envelope.trigger();
                    self.on = self.dac();
                }
            }
            _ => {}
        }
    }

    pub(crate) fn clock_length(&mut self) {
        if self.length.clock() {
            self.on = false;
        }
    }

    pub(crate) fn clock_envelope(&mut self) {
        self.envelope.clock();
    }

    pub(crate) fn power_off(&mut self) {
        let mut length = self.length;
        length.power_off();
        *self = Noise::new();
        self.length = length;
    }
}
