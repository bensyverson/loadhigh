//! The noise channel: SameBoy's DMG noise, a free-running 14-bit counter
//! whose bit edges clock a linear-feedback shift register.

use crate::envelope::Envelope;
use crate::length::Length;

/// T-cycles by which an LFSR step reaches the output after the counter edge
/// that causes it: SameBoy's channel edges arrive half a sample late (see
/// pulse.rs). The steps travel a 64-bit shift register, one bit a cycle.
const OUTPUT_LAG: u32 = 116;
/// APU cycles (two T) a strike is held back while the divider's alignment
/// is not a multiple of four.
const DELAYED_START: u32 = 6;
/// T-cycles added to the model's clock so that `alignment` agrees with
/// SameBoy's at gbcli's boot handoff (measured: 94 at the first strike of
/// the noise fixture).
const ALIGNMENT_BIAS: u64 = 264;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Noise {
    /// NR43.
    polynomial: u8,
    /// Bit 0 is the sound (SameBoy's sense: set means the volume plays).
    lfsr: u16,
    latch: bool,
    /// The 14-bit divider, reset only by power off.
    counter: u16,
    /// APU cycles to the next counter increment.
    countdown: u32,
    /// Counting: from a strike until the DAC is switched off.
    background: bool,
    counter_active: bool,
    /// The counter fired on the last APU cycle.
    reloaded: bool,
    since_fire: u32,
    /// The counter has incremented since the strike (SameBoy's
    /// `did_step_counter`, set at a strike when alignment is 2).
    did_step: bool,
    started_dac_off: bool,
    /// The sound bit of the last 64 T-cycles, newest in bit 0: the output
    /// sees the register half a sample late.
    pipe: u128,
    /// T-cycles since power on.
    clock: u64,
    /// A strike held back, APU cycles left.
    delayed: Option<u32>,
    pub(crate) length: Length,
    pub(crate) envelope: Envelope,
    pub(crate) on: bool,
}

impl Noise {
    pub(crate) fn new() -> Noise {
        Noise {
            polynomial: 0,
            lfsr: 0,
            latch: false,
            counter: 0,
            countdown: 0,
            background: false,
            counter_active: false,
            reloaded: false,
            since_fire: 99,
            did_step: false,
            started_dac_off: false,
            pipe: 0,
            clock: 0,
            delayed: None,
            length: Length::new(64),
            envelope: Envelope::default(),
            on: false,
        }
    }

    pub(crate) fn dac(&self) -> bool {
        self.envelope.dac()
    }

    fn code(&self) -> u32 {
        u32::from(self.polynomial & 7)
    }

    fn shift(&self) -> u32 {
        u32::from(self.polynomial >> 4)
    }

    /// APU cycles between counter increments.
    fn divisor(&self) -> u32 {
        match self.code() {
            0 => 2,
            code => code * 4,
        }
    }

    /// SameBoy's alignment: APU cycles since power on, mod 256.
    fn alignment(&self) -> u32 {
        ((self.clock + ALIGNMENT_BIAS) / 2 % 256) as u32
    }

    pub(crate) fn level(&self) -> u8 {
        if self.on && self.pipe >> (OUTPUT_LAG - 1) & 1 != 0 {
            self.envelope.volume
        } else {
            0
        }
    }

    fn feedback(&self) -> bool {
        (self.lfsr ^ self.lfsr >> 1 ^ 1) & 1 != 0
    }

    pub(crate) fn tick(&mut self) {
        self.clock += 1;
        self.pipe = self.pipe << 1 | u128::from(self.lfsr & 1);
        if !self.clock.is_multiple_of(2) {
            return;
        }
        if let Some(left) = self.delayed {
            if left <= 1 {
                self.delayed = None;
                self.start();
            } else {
                self.delayed = Some(left - 1);
            }
        }
        if !self.background && !self.counter_active {
            return;
        }
        if self.countdown == 0 {
            self.countdown = self.divisor();
        }
        self.countdown -= 1;
        self.reloaded = self.countdown == 0;
        self.since_fire = if self.reloaded {
            0
        } else {
            self.since_fire + 1
        };
        if self.countdown == 0 {
            self.countdown = self.divisor();
            let mask = 1u16 << self.shift();
            let old = self.counter & mask != 0;
            self.counter = (self.counter + 1) & 0x3FFF;
            self.did_step = true;
            let new = self.counter & mask != 0;
            if self.on && old && !new {
                self.latch = self.feedback();
            }
            if self.on && new && !old {
                self.step_lfsr();
            }
        }
    }

    fn step_lfsr(&mut self) {
        let mask = if self.polynomial & 8 != 0 {
            0x4040
        } else {
            0x4000
        };
        self.lfsr >>= 1;
        if self.latch {
            self.lfsr |= mask;
        } else {
            self.lfsr &= !mask;
        }
    }

    pub(crate) fn write(&mut self, reg: u8, value: u8, next_step_odd: bool) {
        match reg {
            1 => self.length.load(value & 0x3F),
            2 => {
                self.envelope.write(value, self.on);
                if !self.envelope.dac() {
                    self.on = false;
                    self.background = false;
                    self.counter_active = false;
                }
            }
            3 => {
                if self.since_fire <= 1 {
                    let divisor = match value & 7 {
                        0 => 2,
                        code => u32::from(code) * 4,
                    };
                    let skew = [2, 1, 4, 3][(self.alignment() & 3) as usize];
                    self.countdown = divisor + if divisor == 2 { 0 } else { skew };
                }
                self.polynomial = value;
            }
            4 => {
                if self.length.set_enabled(value & 0x40 != 0, next_step_odd) {
                    self.on = false;
                }
                if value & 0x80 != 0 {
                    self.length.trigger(next_step_odd);
                    self.start();
                }
            }
            _ => {}
        }
    }

    /// A trigger: held back 6 APU cycles at a time until the divider's
    /// alignment is a multiple of four (SameBoy re-issues the NR44 write).
    fn start(&mut self) {
        if self.alignment() & 3 != 0 {
            self.delayed = Some(DELAYED_START);
        } else {
            self.strike();
        }
    }

    /// SameBoy's `prepare_noise_start` and what follows it in the NR44 write.
    fn strike(&mut self) {
        let a = self.alignment();
        let code = self.code() as i32;
        let active = self.on;
        let counter_active = self.dac();
        self.counter_active = counter_active;
        let was_started_dac_off = self.started_dac_off;
        self.started_dac_off = !counter_active;
        let was_background = self.background;
        self.background = true;
        let mut divisor = code;
        let mut instant_step = false;
        let mut div_1_glitch = false;
        if divisor > 1 && self.countdown == 1 {
            self.counter = (self.counter + 1) & 0x3FFF;
        } else if self.countdown == 2 && a & 3 == 0 && active {
            if divisor == 0 {
                divisor = 8;
            } else if divisor == 1 {
                div_1_glitch = !self.did_step;
                let mask = 1u16 << self.shift();
                let old = self.counter & mask != 0;
                self.counter = (self.counter + 1) & 0x3FFF;
                instant_step = self.counter & mask != 0 && !old;
            }
        }
        let mut n: i32 = if divisor == 0 { 6 } else { divisor * 4 + 6 };
        if a & 1 != 0 {
            if divisor == 0 {
                n += if was_background { -1 } else { 1 };
            } else if a & 2 != 0 {
                n += if divisor == 1 && !active { 1 } else { -3 };
            } else {
                n -= 1;
                if divisor == 1 && active {
                    n -= 4;
                }
            }
        } else if divisor != 0 {
            if a & 2 != 0 {
                n -= 2;
            } else if divisor > 1 || (active && self.polynomial & 0xF0 == 0) {
                n -= 4;
            }
        }
        if divisor > 1 {
            if !counter_active && a & 3 == 0 {
                n += 4;
            }
        } else if was_background && !active && a & 3 == 0 {
            if divisor == 0 {
                if was_started_dac_off {
                    n += 28;
                }
            } else {
                n -= 4;
            }
        }
        if div_1_glitch {
            n -= 4;
        }
        self.countdown = n.max(1) as u32;
        self.lfsr = if divisor == 0 && active && a & 3 == 3 {
            0x55
        } else {
            0
        };
        self.latch = false;
        self.did_step = a & 3 == 2;
        self.envelope.trigger();
        self.on = self.dac();
        if instant_step {
            self.step_lfsr();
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
        let clock = self.clock;
        *self = Noise::new();
        self.clock = clock;
        self.length = length;
    }
}
