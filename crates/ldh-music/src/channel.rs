//! What the driver does to one voice's registers: `update_channel_freq`,
//! `play_note` (the four `play_chN_note`), the wave channel's RAM reload and
//! `note_cut`.

use crate::driver::{CURRENT_WAVE, Driver, HIGHMASK, PERIOD, STEP_WIDTH, WAVES};
use crate::hardware::NR51;
use crate::notes::poly;

const NR30: u16 = 0xFF1A;
const WAVE_RAM: u16 = 0xFF30;

/// NR51 with the wave channel's two bits cleared, which the driver holds
/// while it touches the wave channel (`and %10111011`).
const WITHOUT_WAVE: u8 = 0b1011_1011;

/// Each voice's `NRx3`, the register `NRx4` follows.
const LOW: [u16; 3] = [0xFF13, 0xFF18, 0xFF1D];

impl Driver {
    /// `update_channel_freq`: stores `de` as the period and writes it with
    /// `h` over the start bit, unless the voice is muted. The noise channel
    /// takes a note index in `e` and writes its polynomial byte instead; it
    /// never stores a period, and `h` is its `NR44`.
    pub(crate) fn update_channel_freq(&mut self, ch: usize, de: u16, h: u8) {
        if self.muted(ch) {
            return;
        }
        if ch == 3 {
            let poly = poly(de as u8) | self.w[Self::channel(3) + STEP_WIDTH];
            self.hw.write(0xFF22, poly);
            self.hw.write(0xFF23, h);
            return;
        }
        self.set_w16(Self::channel(ch) + PERIOD, de);
        self.hw.write(LOW[ch], de as u8);
        self.hw.write(LOW[ch] + 1, (de >> 8) as u8 | h);
    }

    /// `play_note`, to `play_ch1_note` and its three siblings: the voice's
    /// stored period and high mask, written to start the note.
    pub(crate) fn play_note(&mut self, ch: usize) {
        if self.muted(ch) {
            return;
        }
        let base = Self::channel(ch);
        let highmask = self.w[base + HIGHMASK];
        match ch {
            0 | 1 => {
                let period = self.w16(base + PERIOD);
                self.hw.write(LOW[ch], period as u8);
                self.hw.write(LOW[ch] + 1, highmask | (period >> 8) as u8);
            }
            2 => {
                // Triggering the wave channel while it reads a byte corrupts
                // wave RAM, so it is killed and re-enabled around the write,
                // with its panning off.
                let term = self.hw.read(NR51);
                self.hw.write(NR51, term & WITHOUT_WAVE);
                self.hw.write(NR30, 0x00);
                self.hw.write(NR30, 0xFF);
                let period = self.w16(base + PERIOD);
                self.hw.write(LOW[2], period as u8);
                self.hw.write(LOW[2] + 1, highmask | (period >> 8) as u8);
                self.hw.write(NR51, term);
            }
            _ => {
                self.hw.write(0xFF22, self.w[base + PERIOD]);
                self.hw.write(0xFF23, highmask);
            }
        }
    }

    /// `update_ch3_waveform`: wave `id` becomes the loaded wave, and its 16
    /// bytes go to wave RAM with the channel off and panned away.
    pub(crate) fn update_ch3_waveform(&mut self, id: u8) {
        self.w[CURRENT_WAVE] = id;
        // `swap a` of the id, added to the waves pointer.
        let at = self.w16(WAVES).wrapping_add(u16::from(id.rotate_left(4)));
        let term = self.hw.read(NR51);
        self.hw.write(NR51, term & WITHOUT_WAVE);
        self.hw.write(NR30, 0x00);
        for ofs in 0..16 {
            let byte = self.song.byte(at.wrapping_add(ofs));
            self.hw.write(WAVE_RAM + ofs, byte);
        }
        self.hw.write(NR30, 0x80);
        self.hw.write(NR51, term);
    }

    /// `note_cut`: the voice's envelope (the wave's level) to 0 and, but for
    /// the wave channel, a retrigger so the silence takes.
    pub(crate) fn note_cut(&mut self, ch: usize) {
        let env = 0xFF12 + 5 * ch as u16;
        self.hw.write(env, 0);
        if ch != 2 {
            self.hw.write(env + 2, 0xFF);
        }
    }
}
