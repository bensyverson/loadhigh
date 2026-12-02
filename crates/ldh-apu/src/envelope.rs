//! The volume envelope of the pulse and noise channels (step 7).

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Envelope {
    /// NRx2 as written.
    register: u8,
    pub(crate) volume: u8,
    timer: u8,
    /// Still stepping: cleared when a step reaches 0 or 15.
    active: bool,
}

impl Envelope {
    /// Whether NRx2 powers the channel's DAC.
    pub(crate) fn dac(&self) -> bool {
        self.register & 0xF8 != 0
    }

    fn period(&self) -> u8 {
        self.register & 7
    }

    fn up(&self) -> bool {
        self.register & 8 != 0
    }

    /// An NRx2 write. While `sounding`, the DMG's "zombie" write adjusts the
    /// volume (Pan Docs ▸ Obscure behavior): +1 when the old period was 0 and
    /// the envelope was still stepping, else +2 when it was subtracting; then
    /// 16 minus the volume if the direction flipped.
    pub(crate) fn write(&mut self, value: u8, sounding: bool) {
        if sounding {
            if self.period() == 0 && self.active {
                self.volume += 1;
            } else if !self.up() {
                self.volume += 2;
            }
            if self.up() != (value & 8 != 0) {
                self.volume = 16u8.wrapping_sub(self.volume);
            }
            self.volume &= 0xF;
        }
        self.register = value;
    }

    pub(crate) fn trigger(&mut self) {
        self.volume = self.register >> 4;
        self.timer = if self.period() == 0 { 8 } else { self.period() };
        self.active = true;
    }

    /// Step 7: one envelope clock.
    pub(crate) fn clock(&mut self) {
        if !self.active || self.period() == 0 {
            return;
        }
        self.timer -= 1;
        if self.timer > 0 {
            return;
        }
        self.timer = self.period();
        if self.up() && self.volume < 15 {
            self.volume += 1;
        } else if !self.up() && self.volume > 0 {
            self.volume -= 1;
        } else {
            self.active = false;
        }
    }
}
