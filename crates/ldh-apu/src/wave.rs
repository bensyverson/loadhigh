//! The wave channel and its 16 bytes of RAM.

use crate::length::Length;

/// T-cycles a wave trigger adds to the period before its first sample step:
/// SameBoy's 3 APU cycles (6 T), and the 64 T by which its channel edges
/// reach the output later than that arithmetic gives (see pulse.rs).
const TRIGGER_DELAY: u32 = 70;

/// The wave RAM a DMG holds right after its boot ROM.
const POST_BOOT_RAM: [u8; 16] = [
    0x84, 0x40, 0x43, 0xAA, 0x2D, 0x78, 0x92, 0x3C, 0x60, 0x59, 0x59, 0xB0, 0x34, 0xB8, 0x2E, 0xDA,
];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Wave {
    pub(crate) ram: [u8; 16],
    dac: bool,
    /// NR32 bits 5-6.
    volume_code: u8,
    frequency: u16,
    position: u8,
    sample: u8,
    timer: u32,
    pub(crate) length: Length,
    pub(crate) on: bool,
}

impl Wave {
    pub(crate) fn new() -> Wave {
        Wave {
            ram: POST_BOOT_RAM,
            dac: false,
            volume_code: 0,
            frequency: 0,
            position: 0,
            sample: 0,
            timer: 0,
            length: Length::new(256),
            on: false,
        }
    }

    pub(crate) fn frequency(&self) -> u16 {
        self.frequency
    }

    pub(crate) fn dac(&self) -> bool {
        self.dac
    }

    fn shift(&self) -> u8 {
        match self.volume_code {
            0 => 4,
            n => n - 1,
        }
    }

    /// The channel's output level as a mask of the 4-bit sample: 15, 7, 3 or 0.
    pub(crate) fn volume(&self) -> u8 {
        0x0F >> self.shift()
    }

    pub(crate) fn level(&self) -> u8 {
        if self.on {
            self.sample >> self.shift()
        } else {
            0
        }
    }

    pub(crate) fn tick(&mut self) {
        if self.timer > 0 {
            self.timer -= 1;
        }
        if self.timer == 0 {
            self.timer = (2048 - u32::from(self.frequency)) * 2;
            self.position = (self.position + 1) & 31;
            let byte = self.ram[usize::from(self.position / 2)];
            self.sample = if self.position & 1 == 0 {
                byte >> 4
            } else {
                byte & 0xF
            };
        }
    }

    /// A write to wave RAM. While the channel plays the DMG lets only the
    /// byte being read be reached, and only on the cycle it is read; the model
    /// drops those writes.
    pub(crate) fn write_ram(&mut self, index: u8, value: u8) {
        if !self.on {
            self.ram[usize::from(index)] = value;
        }
    }

    pub(crate) fn write(&mut self, reg: u8, value: u8, next_step_odd: bool) {
        match reg {
            0 => {
                self.dac = value & 0x80 != 0;
                if !self.dac {
                    self.on = false;
                }
            }
            1 => self.length.load(value),
            2 => self.volume_code = value >> 5 & 3,
            3 => self.frequency = self.frequency & 0x700 | u16::from(value),
            _ => {
                self.frequency = self.frequency & 0xFF | u16::from(value & 7) << 8;
                if self.length.set_enabled(value & 0x40 != 0, next_step_odd) {
                    self.on = false;
                }
                if value & 0x80 != 0 {
                    self.length.trigger(next_step_odd);
                    self.timer = (2048 - u32::from(self.frequency)) * 2 + TRIGGER_DELAY;
                    self.position = 0;
                    self.on = self.dac;
                }
            }
        }
    }

    pub(crate) fn clock_length(&mut self) {
        if self.length.clock() {
            self.on = false;
        }
    }

    /// Power off: registers clear and the note ends; RAM and the length
    /// counter stay.
    pub(crate) fn power_off(&mut self) {
        let ram = self.ram;
        let mut length = self.length;
        length.power_off();
        *self = Wave::new();
        self.ram = ram;
        self.length = length;
    }
}
