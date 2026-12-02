//! `hUGE_init`, `hUGE_dosound`, `process_chN`, `process_effects` and
//! `tick_time`: the driver's state, which a flat copy of its 100 bytes of
//! WRAM keeps at the asm's own offsets, so each routine below reads like the
//! asm it ports and the channel-struct arithmetic (`ptr_to_channel_member`)
//! is the asm's.

use core::fmt;

use crate::Write;
use crate::hardware::Hardware;
use crate::notes::{LAST_NOTE, poly};
use crate::song::Song;

// The "Playback variables" section, offset by offset.
pub(crate) const ORDER_CNT: usize = 0;
pub(crate) const ORDER1: usize = 1;
pub(crate) const DUTY_INSTRUMENTS: usize = 9;
pub(crate) const WAVE_INSTRUMENTS: usize = 11;
pub(crate) const NOISE_INSTRUMENTS: usize = 13;
pub(crate) const WAVES: usize = 17;
const END_DESCRIPTOR: usize = 19;
pub(crate) const PATTERN1: usize = 19;
pub(crate) const TICKS_PER_ROW: usize = 27;
pub(crate) const CURRENT_WAVE: usize = 28;
const START_ZERO: usize = 29;
pub(crate) const MUTE: usize = 29;
pub(crate) const COUNTER: usize = 30;
pub(crate) const TICK: usize = 31;
pub(crate) const ROW_BREAK: usize = 32;
pub(crate) const NEXT_ORDER: usize = 33;
pub(crate) const ROW: usize = 34;
pub(crate) const CURRENT_ORDER: usize = 35;
pub(crate) const CHANNELS: usize = 36;
/// The driver's WRAM, `order_cnt` to `end_zero`.
pub const WRAM_BYTES: usize = 100;

// A channel's struct: 16 bytes each. Channels 1 to 3 share a layout; the
// noise channel's `step_width` pushes the rest one byte on.
pub(crate) const PERIOD: usize = 0;
pub(crate) const TARGET: usize = 2;
pub(crate) const NOTE: usize = 4;
pub(crate) const HIGHMASK: usize = 5;
pub(crate) const STEP_WIDTH: usize = 6;

/// `hUGE_NO_WAVE`: no wave is loaded, so the next wave note loads one.
const NO_WAVE: u8 = 100;

/// What the ROM's driver does with no defined result, found while ticking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// `3xy` or `7xy` in a subpattern: the ROM's `do_effect` skips the first
    /// byte of a two-byte `jr`, and runs the displacement as code.
    SubpatternEffect { channel: usize, effect: u8 },
    /// A note whose period lies past the 72-entry table, where the ROM reads
    /// the bytes after the driver, which depend on the build.
    NoteOutOfTable { channel: usize, note: u8 },
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::SubpatternEffect { channel, effect } => write!(
                f,
                "channel {} runs effect {effect:X}xy from a subpattern, which hUGEDriver leaves undefined",
                channel + 1
            ),
            Fault::NoteOutOfTable { channel, note } => write!(
                f,
                "channel {} asks for note {note}, past the driver's 72-note table",
                channel + 1
            ),
        }
    }
}

impl std::error::Error for Fault {}

/// hUGEDriver, ticked once a frame.
#[derive(Clone, Debug)]
pub struct Driver {
    pub(crate) song: Song,
    pub(crate) w: [u8; WRAM_BYTES],
    pub(crate) hw: Hardware,
    /// The bytes that follow the note table in the ROM, if known.
    pub(crate) tail: Vec<u8>,
}

impl Driver {
    /// A driver that has run `hUGE_init` on `song`, its register shadow as a
    /// LoadHigh ROM's init leaves it ([`crate::ROM_INIT_WRITES`]).
    pub fn new(song: Song) -> Driver {
        let mut d = Driver {
            song,
            w: [0; WRAM_BYTES],
            hw: Hardware::new(),
            tail: Vec::new(),
        };
        d.init();
        d
    }

    /// `hUGE_init` again: the song from its start, the mute mask cleared.
    /// The registers are not touched (the driver's init writes none).
    pub fn restart(&mut self) {
        self.init();
    }

    /// `hUGE_init` on another song, the register shadow kept.
    pub fn load(&mut self, song: Song) {
        self.song = song;
        self.init();
    }

    /// The bytes that follow the 72-entry note table in the ROM being
    /// imitated (up to 112 of them, from byte 144 of the table), for a note
    /// whose period lies past it. A song that asks for one is otherwise a
    /// [`Fault::NoteOutOfTable`]: what the ROM reads there depends on its build.
    pub fn set_table_tail(&mut self, tail: &[u8]) {
        self.tail = tail.to_vec();
    }

    /// Tells the shadow that someone else wrote `value` to `address` (a
    /// sound effect, a scene's pan), since the driver reads some registers
    /// back.
    pub fn observe(&mut self, address: u16, value: u8) {
        self.hw.set(address, value);
    }

    /// One `hUGE_dosound` with the mute mask `mask` (bit `n` leaves voice
    /// `n + 1` alone, which the ROM's runtime writes before each tick): the
    /// writes it makes, in order.
    pub fn tick(&mut self, mask: u8) -> Result<Vec<Write>, Fault> {
        self.w[MUTE] = mask;
        let ran = self.dosound();
        let writes = self.hw.take_log();
        ran.map(|()| writes)
    }

    // --- the asm's WRAM ---------------------------------------------------

    pub(crate) fn w16(&self, at: usize) -> u16 {
        u16::from(self.w[at]) | (u16::from(self.w[at + 1]) << 8)
    }

    pub(crate) fn set_w16(&mut self, at: usize, value: u16) {
        self.w[at] = value as u8;
        self.w[at + 1] = (value >> 8) as u8;
    }

    /// The first byte of channel `ch`'s struct.
    pub(crate) fn channel(ch: usize) -> usize {
        CHANNELS + 16 * ch
    }

    /// Whether the mute mask leaves voice `ch` alone.
    pub(crate) fn muted(&self, ch: usize) -> bool {
        self.w[MUTE] >> ch & 1 != 0
    }

    /// Where channel `ch` keeps its subpattern pointer and row (the noise
    /// channel's are one byte later).
    pub(crate) fn table_at(ch: usize) -> usize {
        Self::channel(ch) + if ch == 3 { 9 } else { 8 }
    }

    pub(crate) fn table_row_at(ch: usize) -> usize {
        Self::table_at(ch) + 2
    }

    /// The row byte `hl + 3 * row`: `get_current_row`, whose offset is 8-bit.
    pub(crate) fn cell(&self, pattern: u16, row: u8) -> (u8, u8, u8) {
        let at = pattern.wrapping_add(u16::from(row.wrapping_mul(3)));
        (
            self.song.byte(at),
            self.song.byte(at.wrapping_add(1)),
            self.song.byte(at.wrapping_add(2)),
        )
    }

    // --- hUGE_init --------------------------------------------------------

    fn init(&mut self) {
        self.w[TICKS_PER_ROW] = self.song.byte(0);
        let order_cnt = self.song.word(1);
        self.w[ORDER_CNT] = self.song.byte(order_cnt);
        for i in 0..END_DESCRIPTOR - ORDER1 {
            self.w[ORDER1 + i] = self.song.byte(3 + i as u16);
        }
        for b in &mut self.w[START_ZERO..CHANNELS + 64] {
            *b = 0;
        }
        // Written after the clear above, so they survive it.
        self.w[Self::channel(0) + 7] = 0b1111_0000;
        self.w[Self::channel(1) + 7] = 0b1111_0000;
        self.w[CURRENT_WAVE] = NO_WAVE;
        self.load_patterns(0);
    }

    /// `load_patterns`: each channel's pattern pointer from entry `c` (in
    /// bytes, two to an order) of its order list.
    fn load_patterns(&mut self, c: u8) {
        for ch in 0..4 {
            let order = self.w16(ORDER1 + 2 * ch);
            let at = order.wrapping_add(u16::from(c));
            let pattern = self.song.word(at);
            self.set_w16(PATTERN1 + 2 * ch, pattern);
        }
    }

    // --- hUGE_dosound -----------------------------------------------------

    fn dosound(&mut self) -> Result<(), Fault> {
        if self.w[TICK] != 0 {
            self.process_effects()?;
        } else {
            for ch in 0..4 {
                self.process_channel(ch)?;
            }
        }
        self.tick_time();
        Ok(())
    }

    /// `process_ch1` to `process_ch4` on tick 0: read the row, load the
    /// instrument a note names, run the row's effect, play the note, then
    /// the instrument's subpattern.
    fn process_channel(&mut self, ch: usize) -> Result<(), Fault> {
        let pattern = self.w16(PATTERN1 + 2 * ch);
        let row = self.w[ROW];
        // `get_current_note` (noise reads its row directly, with no period).
        let (note, b, c) = self.cell(pattern, row);
        let valid = note < LAST_NOTE;
        if valid {
            self.w[Self::channel(ch) + NOTE] = note;
        }
        let mut period = 0;
        if valid && ch < 3 {
            period = self.note_period(ch, note)?;
        }
        if valid {
            if ch == 3 {
                // No toneporta check: it is not supported for the noise channel.
                self.w[Self::channel(3) + PERIOD] = poly(note);
            } else if b & 0x0F != 3 {
                // Toneporta keeps the channel's period.
                self.set_w16(Self::channel(ch) + PERIOD, period);
            }
            self.load_instrument(ch, b);
        }
        let dont_play = self.do_effect(ch, b, c, false)?;
        if valid && !dont_play {
            self.play_note(ch);
        }
        self.run_table(ch)
    }

    /// The instrument-loading half of a note: `setup_instrument_pointer`,
    /// then the copy of its registers, subpattern and high mask, unless the
    /// voice is muted (a muted voice keeps its high mask as it was).
    fn load_instrument(&mut self, ch: usize, b: u8) {
        let tables = [
            DUTY_INSTRUMENTS,
            DUTY_INSTRUMENTS,
            WAVE_INSTRUMENTS,
            NOISE_INSTRUMENTS,
        ];
        let table = self.w16(tables[ch]);
        let n = b >> 4;
        let highmask = self.w[Self::channel(ch) + HIGHMASK] & 0x7F;
        if n == 0 {
            self.w[Self::channel(ch) + HIGHMASK] = highmask;
            return;
        }
        if self.muted(ch) {
            return;
        }
        let at = table.wrapping_add(u16::from((n - 1) * 6));
        let ins: [u8; 6] = core::array::from_fn(|i| self.song.byte(at.wrapping_add(i as u16)));
        // The bytes a kind of instrument holds: its registers, then the
        // subpattern pointer and the high mask.
        let (table_ptr, mask) = match ch {
            0 => {
                self.hw.write(0xFF10, ins[0]);
                self.hw.write(0xFF11, ins[1]);
                self.hw.write(0xFF12, ins[2]);
                ((ins[3], ins[4]), ins[5])
            }
            1 => {
                self.hw.write(0xFF16, ins[1]);
                self.hw.write(0xFF17, ins[2]);
                ((ins[3], ins[4]), ins[5])
            }
            2 => {
                self.hw.write(0xFF1B, ins[0]);
                self.hw.write(0xFF1C, ins[1]);
                if ins[2] != self.w[CURRENT_WAVE] {
                    self.update_ch3_waveform(ins[2]);
                }
                ((ins[3], ins[4]), ins[5])
            }
            _ => {
                self.hw.write(0xFF21, ins[0]);
                ((ins[1], ins[2]), ins[3])
            }
        };
        let table_at = Self::table_at(ch);
        self.w[table_at] = table_ptr.0;
        self.w[table_at + 1] = table_ptr.1;
        self.w[table_at + 2] = 0;
        if ch == 3 {
            // The noise instrument's last byte holds the length (bits 0-5),
            // the length-enable bit (6) and the step width (7).
            self.hw.write(0xFF20, mask & 0b0011_1111);
            let step = (mask & 0x80).rotate_left(4);
            self.w[Self::channel(3) + STEP_WIDTH] = step;
            self.w[Self::channel(3) + PERIOD] |= step;
            self.w[Self::channel(3) + HIGHMASK] = (mask & 0x40) | 0x80;
        } else {
            self.w[Self::channel(ch) + HIGHMASK] = mask;
        }
    }

    /// `get_note_period` for `note` on channel `ch`.
    pub(crate) fn note_period(&self, ch: usize, note: u8) -> Result<u16, Fault> {
        crate::notes::period(note, &self.tail).ok_or(Fault::NoteOutOfTable { channel: ch, note })
    }

    /// `process_effects`: the effects of a row's later ticks, then each
    /// channel's subpattern.
    fn process_effects(&mut self) -> Result<(), Fault> {
        for ch in 0..4 {
            if !self.muted(ch) {
                let pattern = self.w16(PATTERN1 + 2 * ch);
                let (_, b, c) = self.cell(pattern, self.w[ROW]);
                if c != 0 {
                    self.do_effect(ch, b, c, false)?;
                }
            }
            self.run_table(ch)?;
        }
        Ok(())
    }

    /// The `call nz, do_table` that ends each channel's turn.
    fn run_table(&mut self, ch: usize) -> Result<(), Fault> {
        if self.w16(Self::table_at(ch)) != 0 {
            self.do_table(ch)?;
        }
        Ok(())
    }

    // --- tick_time --------------------------------------------------------

    /// `tick_time`: the counters, and on the last tick of a row the next
    /// row, the next order, a row break or a position jump.
    fn tick_time(&mut self) {
        self.w[COUNTER] = self.w[COUNTER].wrapping_add(1);
        self.w[TICK] = self.w[TICK].wrapping_add(1);
        if self.w[TICKS_PER_ROW].wrapping_sub(self.w[TICK]) != 0 {
            return;
        }
        self.w[TICK] = 0;
        let row_break = self.w[ROW_BREAK];
        let mut b = 0;
        let order;
        if row_break != 0 {
            // These are offset by one so a write can be told from none.
            b = row_break - 1;
            self.w[ROW_BREAK] = 0;
            let next = self.w[NEXT_ORDER];
            if next == 0 {
                order = self.next_order();
            } else {
                self.w[NEXT_ORDER] = 0;
                order = (next - 1).wrapping_mul(2);
            }
        } else {
            let row = self.w[ROW].wrapping_add(1);
            if row != 64 {
                self.w[ROW] = row;
                return;
            }
            order = self.next_order();
        }
        self.w[CURRENT_ORDER] = order;
        self.load_patterns(order);
        self.w[ROW] = b;
    }

    /// `.neworder`: the order after the current one, or the first.
    fn next_order(&self) -> u8 {
        let next = self.w[CURRENT_ORDER].wrapping_add(2);
        if next == self.w[ORDER_CNT] { 0 } else { next }
    }
}
