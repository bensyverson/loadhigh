//! `do_table`: one row of an instrument's subpattern, run once a tick for
//! the voice that note started.

use crate::driver::{Driver, Fault, HIGHMASK, NOTE};
use crate::notes::NO_NOTE;

impl Driver {
    /// Runs the voice's next subpattern row: its jump, its note (an offset
    /// from the voice's current note, so it bends or arpeggiates it) and its
    /// effect, which the ROM enters one byte past the effect's start, so it
    /// acts on every tick, not just tick 0.
    pub(crate) fn do_table(&mut self, ch: usize) -> Result<(), Fault> {
        let table = self.w16(Self::table_at(ch));
        let row_at = Self::table_row_at(ch);
        let row = self.w[row_at];
        self.w[row_at] = row.wrapping_add(1);
        let (note, b, c) = self.cell(table, row);

        // The jump: the high nibble of the second byte, and bit 7 of the
        // note as its fifth bit. A jump to row `n` is stored as `n + 1`.
        let mut note = note;
        let mut jump = b & 0xF0;
        if note & 0x80 != 0 {
            note &= 0x7F;
            jump |= 1;
        }
        let jump = jump.rotate_left(4);
        if jump != 0 {
            self.w[row_at] = jump - 1;
        }

        if note != NO_NOTE {
            // The row's note, from -36 to +35, added to the voice's.
            let base = Self::channel(ch);
            let a = note.wrapping_sub(36).wrapping_add(self.w[base + NOTE]);
            let h = self.w[base + HIGHMASK] & 0x7F;
            if ch == 3 {
                // The noise channel's frequency is its note index.
                self.update_channel_freq(3, u16::from(a), h);
            } else {
                let period = self.note_period(ch, a)?;
                self.update_channel_freq(ch, period, h);
            }
        }
        self.do_effect(ch, b, c, true)?;
        Ok(())
    }
}
