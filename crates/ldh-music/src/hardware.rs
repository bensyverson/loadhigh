//! The sound registers as the driver sees them: every write it makes is
//! logged in order, and the registers it reads back (`ldh a, [rAUD1ENV]`)
//! answer as the DMG does, with the unreadable bits set.

use crate::Write;

/// Master volume and panning, the registers sound effects and the driver's
/// `5xy` and `8xy` share.
pub const NR50: u16 = 0xFF24;
pub const NR51: u16 = 0xFF25;

/// What a LoadHigh ROM that uses sound writes in its init, before its first
/// tick (NR50 master volume 7 on both sides, NR51 every channel on both
/// sides), over the boot ROM's registers, which the driver's shadow starts
/// from. A ROM with no sound init keeps the boot ROM's NR51, 0xF3.
pub const ROM_INIT_WRITES: [Write; 2] = [(NR50, 0x77), (NR51, 0xFF)];

const FIRST: u16 = 0xFF10;
const LAST: u16 = 0xFF3F;

/// The bits of each register NR10..NR52 and wave RAM that read as 1 whatever
/// was written (Pan Docs ▸ Audio registers), from 0xFF10.
const READ_MASK: [u8; (LAST - FIRST + 1) as usize] = {
    let mut m = [0xFF; (LAST - FIRST + 1) as usize];
    m[0x00] = 0x80; // NR10
    m[0x01] = 0x3F; // NR11
    m[0x02] = 0x00; // NR12
    m[0x04] = 0xBF; // NR14
    m[0x06] = 0x3F; // NR21
    m[0x07] = 0x00; // NR22
    m[0x09] = 0xBF; // NR24
    m[0x0A] = 0x7F; // NR30
    m[0x0C] = 0x9F; // NR32
    m[0x0E] = 0xBF; // NR34
    m[0x11] = 0x00; // NR42
    m[0x12] = 0x00; // NR43
    m[0x13] = 0xBF; // NR44
    m[0x14] = 0x00; // NR50
    m[0x15] = 0x00; // NR51
    m[0x16] = 0x70; // NR52
    m
};

/// The registers as the DMG boot ROM leaves them (Pan Docs ▸ Power-up
/// sequence), from 0xFF10: a song's first `Cxy` or `Axy` reads an envelope
/// register before the driver has written it.
const BOOT: [u8; 0x17] = [
    0x80, 0xBF, 0xF3, 0xFF, 0xBF, // NR10 to NR14
    0xFF, 0x3F, 0x00, 0xFF, 0xBF, // NR15 (none), NR21 to NR24
    0x7F, 0xFF, 0x9F, 0xFF, 0xBF, // NR30 to NR34
    0xFF, 0xFF, 0x00, 0x00, 0xBF, // NR40 (none), NR41 to NR44
    0x77, 0xF3, 0xF1, // NR50 to NR52
];

/// The registers' shadow and the log of the driver's writes.
#[derive(Clone, Debug)]
pub(crate) struct Hardware {
    regs: [u8; (LAST - FIRST + 1) as usize],
    log: Vec<Write>,
}

impl Hardware {
    pub(crate) fn new() -> Hardware {
        let mut hw = Hardware {
            regs: [0; (LAST - FIRST + 1) as usize],
            log: Vec::new(),
        };
        hw.regs[..BOOT.len()].copy_from_slice(&BOOT);
        for (address, value) in ROM_INIT_WRITES {
            hw.set(address, value);
        }
        hw
    }

    fn index(address: u16) -> usize {
        usize::from(address.clamp(FIRST, LAST) - FIRST)
    }

    /// A write someone else made: the shadow follows, the log does not.
    pub(crate) fn set(&mut self, address: u16, value: u8) {
        if (FIRST..=LAST).contains(&address) {
            self.regs[Self::index(address)] = value;
        }
    }

    /// The driver's write: shadowed and logged.
    pub(crate) fn write(&mut self, address: u16, value: u8) {
        self.set(address, value);
        self.log.push((address, value));
    }

    /// What `ldh a, [address]` reads.
    pub(crate) fn read(&self, address: u16) -> u8 {
        let i = Self::index(address);
        self.regs[i] | READ_MASK[i]
    }

    /// The writes logged since the last call.
    pub(crate) fn take_log(&mut self) -> Vec<Write> {
        core::mem::take(&mut self.log)
    }
}
