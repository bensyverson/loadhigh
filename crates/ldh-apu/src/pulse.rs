//! The pulse channels. Pulse one carries the frequency sweep.

use crate::envelope::Envelope;
use crate::length::Length;

/// The duty waveforms, one bit a step, step 0 in bit 7.
const DUTY: [u8; 4] = [0b0000_0001, 0b1000_0001, 0b1000_0111, 0b0111_1110];

/// T-cycles a trigger adds to the period before the first duty step, for a
/// note starting from silence and for a re-strike of a sounding one. SameBoy
/// adds 5 and 3 APU cycles (8 and 4 T over the period); its duty edges reach
/// its output another 64 T (half a sample at 32,768 Hz) later than that
/// arithmetic gives, measured against its WAV, so they are folded in here.
const START_DELAY: u32 = 72;
const RESTART_DELAY: u32 = 68;

#[derive(Clone, Copy, Debug)]
struct Sweep {
    register: u8,
    shadow: u16,
    timer: u8,
    enabled: bool,
    /// A calculation ran in negate mode since the trigger.
    negated: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pulse {
    sweep: Option<Sweep>,
    duty: u8,
    step: u8,
    /// The duty bit sampled at the last step; a write to the duty bits shows
    /// at the next step, not at once.
    duty_out: bool,
    /// The first step after a strike from silence has not happened yet.
    suppressed: bool,
    /// The duty sequencer runs from a strike until the DAC is switched off,
    /// though length or sweep ended the note (DMG: GEXU/BUTA).
    running: bool,
    timer: u32,
    frequency: u16,
    /// The 11-bit period last written through NRx3/NRx4. Sweeps update the
    /// active period without overwriting stored NR13/NR14 bytes, so a later
    /// NR14-only write recombines with the last written NR13.
    written_frequency: u16,
    pub(crate) length: Length,
    pub(crate) envelope: Envelope,
    pub(crate) on: bool,
}

impl Pulse {
    pub(crate) fn new(with_sweep: bool) -> Pulse {
        Pulse {
            sweep: with_sweep.then_some(Sweep {
                register: 0,
                shadow: 0,
                timer: 0,
                enabled: false,
                negated: false,
            }),
            duty: 0,
            step: 0,
            duty_out: false,
            suppressed: false,
            running: false,
            timer: 0,
            frequency: 0,
            written_frequency: 0,
            length: Length::new(64),
            envelope: Envelope::default(),
            on: false,
        }
    }

    pub(crate) fn frequency(&self) -> u16 {
        self.frequency
    }

    pub(crate) fn dac(&self) -> bool {
        self.envelope.dac()
    }

    /// The 4-bit sample fed to the DAC.
    pub(crate) fn level(&self) -> u8 {
        if self.on && !self.suppressed && self.duty_out {
            self.envelope.volume
        } else {
            0
        }
    }

    pub(crate) fn tick(&mut self) {
        if !self.running {
            return;
        }
        if self.timer > 0 {
            self.timer -= 1;
        }
        if self.timer == 0 {
            self.timer = (2048 - u32::from(self.frequency)) * 4;
            self.step = (self.step + 1) & 7;
            self.duty_out = DUTY[usize::from(self.duty)] >> (7 - self.step) & 1 != 0;
            self.suppressed = false;
        }
    }

    /// Writes to this channel's registers, `reg` 0 (NRx0) to 4 (NRx4).
    pub(crate) fn write(&mut self, reg: u8, value: u8, next_step_odd: bool) {
        match reg {
            0 => self.write_sweep(value),
            1 => {
                self.duty = value >> 6;
                self.length.load(value & 0x3F);
            }
            2 => {
                self.envelope.write(value, self.on);
                if !self.envelope.dac() {
                    self.on = false;
                    self.running = false;
                }
            }
            3 => {
                self.written_frequency = self.written_frequency & 0x700 | u16::from(value);
                self.frequency = self.written_frequency;
            }
            _ => {
                self.written_frequency = self.written_frequency & 0xFF | u16::from(value & 7) << 8;
                self.frequency = self.written_frequency;
                if self.length.set_enabled(value & 0x40 != 0, next_step_odd) {
                    self.on = false;
                }
                if value & 0x80 != 0 {
                    self.trigger(next_step_odd);
                }
            }
        }
    }

    fn write_sweep(&mut self, value: u8) {
        if let Some(sweep) = &mut self.sweep {
            if sweep.negated && value & 8 == 0 {
                self.on = false;
            }
            sweep.register = value;
        }
    }

    fn trigger(&mut self, next_step_odd: bool) {
        self.length.trigger(next_step_odd);
        let was_on = self.on;
        let delay = if was_on { RESTART_DELAY } else { START_DELAY };
        self.timer = (2048 - u32::from(self.frequency)) * 4 + delay;
        self.envelope.trigger();
        self.on = self.dac();
        self.running = self.on;
        self.suppressed = self.on && !was_on;
        if let Some(sweep) = &mut self.sweep {
            sweep.shadow = self.frequency;
            let period = sweep.register >> 4 & 7;
            let shift = sweep.register & 7;
            sweep.timer = if period == 0 { 8 } else { period };
            sweep.enabled = period != 0 || shift != 0;
            sweep.negated = false;
            if shift != 0 && Self::sweep_target(sweep) > 2047 {
                self.on = false;
                sweep.enabled = false;
            }
        }
    }

    /// The period the sweep would move to; a negate calculation is noted.
    fn sweep_target(sweep: &mut Sweep) -> u16 {
        let delta = sweep.shadow >> (sweep.register & 7);
        if sweep.register & 8 != 0 {
            sweep.negated = true;
            sweep.shadow.wrapping_sub(delta)
        } else {
            sweep.shadow + delta
        }
    }

    /// Sequencer steps 0, 2, 4, 6.
    pub(crate) fn clock_length(&mut self) {
        if self.length.clock() {
            self.on = false;
        }
    }

    /// Sequencer steps 2 and 6.
    pub(crate) fn clock_sweep(&mut self) {
        let Some(sweep) = &mut self.sweep else {
            return;
        };
        sweep.timer = sweep.timer.saturating_sub(1);
        if sweep.timer > 0 {
            return;
        }
        let period = sweep.register >> 4 & 7;
        sweep.timer = if period == 0 { 8 } else { period };
        if !sweep.enabled || period == 0 {
            return;
        }
        let target = Self::sweep_target(sweep);
        if target > 2047 {
            self.on = false;
            sweep.enabled = false;
        } else if sweep.register & 7 != 0 {
            sweep.shadow = target;
            self.frequency = target;
            if Self::sweep_target(sweep) > 2047 {
                self.on = false;
                sweep.enabled = false;
            }
        }
    }

    /// Sequencer step 7.
    pub(crate) fn clock_envelope(&mut self) {
        self.envelope.clock();
    }

    /// Power off: registers clear and the note ends. The duty step restarts.
    pub(crate) fn power_off(&mut self) {
        let sweep = self.sweep.is_some();
        let mut length = self.length;
        length.power_off();
        *self = Pulse::new(sweep);
        self.length = length;
    }
}
