//! `do_effect` and the `fx_*` routines.
//!
//! The ROM enters an effect one byte past its start when a subpattern runs
//! it (`inc hl` in `do_effect`), which skips the first instruction. For most
//! effects that is the tick-0 test (`ret nz` / `ret z`), so in a subpattern
//! they act on every tick; `skip` below is that. For `3xy` and `7xy` the
//! first instruction is a two-byte `jr`, so a subpattern runs garbage: that
//! is [`Fault::SubpatternEffect`].

use crate::driver::{
    COUNTER, Driver, Fault, HIGHMASK, NEXT_ORDER, NOTE, PERIOD, ROW_BREAK, TARGET, TICKS_PER_ROW,
};
use crate::hardware::{NR50, NR51};

const NR12: u16 = 0xFF12;
const NR32: u16 = 0xFF1C;
const NR43: u16 = 0xFF22;

/// `do_effect`'s arguments.
#[derive(Clone, Copy)]
struct Fx {
    /// The voice the cell is on.
    ch: usize,
    /// The effect's parameter.
    c: u8,
    /// `[tick]`, which `do_effect` leaves in A.
    tick: u8,
    /// Whether a subpattern entered the effect (see the module docs).
    skip: bool,
}

impl Fx {
    /// The tick-0 test every effect starts with: it returns early unless
    /// this is tick 0, or the entry skipped it.
    fn on_tick_zero(self) -> bool {
        self.skip || self.tick == 0
    }

    /// As [`Fx::on_tick_zero`], for the effects that start with `ret z`
    /// (they act on later ticks).
    fn on_later_ticks(self) -> bool {
        self.skip || self.tick != 0
    }
}

impl Driver {
    /// `do_effect`: the effect `b & 0x0F` with parameter `c` on voice `ch`.
    /// Returns whether it asked that the cell's note not be played
    /// (`ret_dont_play_note`, from a tone portamento or a note delay on tick
    /// 0).
    pub(crate) fn do_effect(
        &mut self,
        ch: usize,
        b: u8,
        c: u8,
        from_table: bool,
    ) -> Result<bool, Fault> {
        let effect = b & 0x0F;
        if effect | c == 0 {
            return Ok(false);
        }
        let fx = Fx {
            ch,
            c,
            tick: self.w[crate::driver::TICK],
            skip: from_table,
        };
        match effect {
            0x0 => self.fx_arpeggio(fx)?,
            0x1 if fx.on_later_ticks() => self.fx_porta(fx, true)?,
            0x2 if fx.on_later_ticks() => self.fx_porta(fx, false)?,
            0x3 | 0x7 if fx.skip => {
                return Err(Fault::SubpatternEffect {
                    channel: ch,
                    effect,
                });
            }
            0x3 => return self.fx_toneporta(fx),
            0x4 if fx.on_later_ticks() => self.fx_vibrato(fx)?,
            0x5 if fx.on_tick_zero() => self.hw.write(NR50, c),
            // The routine is `ret`: the song has no code (Song::from_blob).
            0x6 => {}
            0x7 => return Ok(self.fx_note_delay(fx)),
            0x8 if fx.on_tick_zero() => self.hw.write(NR51, c),
            0x9 if fx.on_tick_zero() => self.fx_set_duty(fx),
            0xA if fx.on_tick_zero() => self.fx_vol_slide(fx),
            0xB if fx.on_tick_zero() => {
                // `or [hl]` with A as it was: 0 on tick 0, the tick else.
                let a = if fx.skip { fx.tick } else { 0 };
                if a | self.w[ROW_BREAK] == 0 {
                    self.w[ROW_BREAK] = 1;
                }
                self.w[NEXT_ORDER] = c;
            }
            0xC if fx.on_tick_zero() => self.fx_set_volume(fx),
            0xD if fx.on_tick_zero() => self.w[ROW_BREAK] = c,
            0xE => self.fx_note_cut(fx),
            0xF if fx.on_tick_zero() => self.w[TICKS_PER_ROW] = c,
            _ => {}
        }
        Ok(false)
    }

    /// `0xy`: the note, then the note `x` semitones up, then `y`, a tick each.
    fn fx_arpeggio(&mut self, fx: Fx) -> Result<(), Fault> {
        let d = self.w[Self::channel(fx.ch) + NOTE];
        let mut a = self.w[COUNTER].wrapping_sub(1);
        while a >= 3 {
            a -= 3;
        }
        let note = match a {
            0 => (fx.c & 0x0F).wrapping_add(d),
            1 => (fx.c.rotate_left(4) & 0x0F).wrapping_add(d),
            _ => d,
        };
        let period = self.note_period(fx.ch, note)?;
        self.update_channel_freq(fx.ch, period, 0);
        Ok(())
    }

    /// `1xy` and `2xy`: the period up or down by `y` a tick.
    fn fx_porta(&mut self, fx: Fx, up: bool) -> Result<(), Fault> {
        let period = self.w16(Self::channel(fx.ch) + PERIOD);
        let c = u16::from(fx.c);
        let period = if up {
            period.wrapping_add(c)
        } else {
            period.wrapping_sub(c)
        };
        self.update_channel_freq(fx.ch, period, 0);
        Ok(())
    }

    /// `3xy`: on tick 0 aim at the cell's note without playing it; later,
    /// slide the period toward the target by `y`, landing exactly on it.
    fn fx_toneporta(&mut self, fx: Fx) -> Result<bool, Fault> {
        let base = Self::channel(fx.ch);
        if fx.tick == 0 {
            let note = self.w[base + NOTE];
            let target = self.note_period(fx.ch, note)?;
            self.set_w16(base + TARGET, target);
            return Ok(true);
        }
        let current = self.w16(base + PERIOD);
        let target = self.w16(base + TARGET);
        let c = u16::from(fx.c);
        let (hi_t, lo_t) = ((target >> 8) as u8, target as u8);
        let (hi_c, lo_c) = ((current >> 8) as u8, current as u8);
        // `cp` against the high byte, then the low byte.
        let below = hi_t < hi_c || (hi_t == hi_c && lo_t < lo_c);
        let same = target == current;
        let mut de = current;
        if same {
            // Both bytes are the same: no portamento.
        } else if !below {
            // Slide up; land on the target when it would pass it.
            de = current.wrapping_add(c);
            let (hi_n, lo_n) = ((de >> 8) as u8, de as u8);
            if hi_t < hi_n || (hi_t == hi_n && lo_t < lo_n) {
                de = target;
            }
        } else {
            // Slide down. `sub_from_r16` borrows into the high byte.
            let lo = lo_c.wrapping_sub(fx.c);
            let borrow = if lo_c < fx.c { 0xFF } else { 0 };
            let hi = hi_c.wrapping_add(borrow);
            de = (u16::from(hi) << 8) | u16::from(lo);
            if hi & 0x80 != 0 || hi < hi_t || (hi == hi_t && lo < lo_t) {
                de = target;
            }
        }
        self.set_w16(base + PERIOD, de);
        // The write carries the high mask as it stands, start bit included,
        // which the write then clears.
        let h = self.w[base + HIGHMASK];
        self.w[base + HIGHMASK] = h & 0x7F;
        self.update_channel_freq(fx.ch, de, h);
        Ok(false)
    }

    /// `4xy`: every so often (`x`) the period `y` higher, else as the note.
    fn fx_vibrato(&mut self, fx: Fx) -> Result<(), Fault> {
        let note = self.w[Self::channel(fx.ch) + NOTE];
        let every = fx.c >> 4;
        let period = self.note_period(fx.ch, note)?;
        let period = if self.w[COUNTER] & every == 0 {
            period.wrapping_add(u16::from(fx.c & 0x0F))
        } else {
            period
        };
        self.update_channel_freq(fx.ch, period, 0);
        Ok(())
    }

    /// `7xy`: nothing on tick 0 (and the cell's note is not played), then the
    /// note on tick `y`.
    fn fx_note_delay(&mut self, fx: Fx) -> bool {
        if fx.tick == 0 {
            return true;
        }
        if fx.tick == fx.c {
            self.play_note(fx.ch);
        }
        false
    }

    /// `9xy`: the duty (`NRx1`; the noise channel's step width; the wave
    /// channel's wave, played again).
    fn fx_set_duty(&mut self, fx: Fx) {
        if self.muted(fx.ch) {
            return;
        }
        match fx.ch {
            0 => self.hw.write(0xFF11, fx.c),
            1 => self.hw.write(0xFF16, fx.c),
            3 => {
                let poly = (self.hw.read(NR43) & !0x08) | fx.c;
                self.hw.write(NR43, poly);
            }
            _ => {
                self.update_ch3_waveform(fx.c);
                self.play_note(2);
            }
        }
    }

    /// `Axy`: the voice's volume down `y` then up `x`, retriggered.
    fn fx_vol_slide(&mut self, fx: Fx) {
        if self.muted(fx.ch) {
            return;
        }
        let env = NR12 + 5 * fx.ch as u16;
        let down = fx.c & 0x0F;
        let up = fx.c >> 4;
        // The wave channel's "envelope" register is its level, `NR32`, which
        // the same arithmetic treats as an envelope.
        let volume = self.hw.read(env) >> 4;
        let volume = volume.saturating_sub(down).wrapping_add(up);
        let volume = if volume >= 0x10 { 0x0F } else { volume };
        self.hw.write(env, volume << 4);
        let start = self.hw.read(env + 2) | 0x80;
        self.hw.write(env + 2, start);
        self.play_note(fx.ch);
    }

    /// `Cxy`: the voice's volume.
    fn fx_set_volume(&mut self, fx: Fx) {
        if self.muted(fx.ch) {
            return;
        }
        let c = fx.c.rotate_left(4);
        match fx.ch {
            0 | 1 => {
                let env = NR12 + 5 * fx.ch as u16;
                let envelope = (self.hw.read(env) & 0x0F) | c;
                self.hw.write(env, envelope);
                self.play_note(fx.ch);
            }
            2 => {
                // Quantized from the finer scale down to the wave channel's four.
                let level = if c >= 10 << 4 {
                    0b0010_0000
                } else if c >= 5 << 4 {
                    0b0100_0000
                } else if c == 0 {
                    0
                } else {
                    0b0110_0000
                };
                self.hw.write(NR32, level);
            }
            _ => {
                self.hw.write(0xFF21, c);
                self.play_note(3);
            }
        }
    }

    /// `Exy`: cut the note on tick `y`. A subpattern's entry skips the
    /// comparison with `y` and tests tick 0 instead.
    fn fx_note_cut(&mut self, fx: Fx) {
        let now = if fx.skip {
            fx.tick == 0
        } else {
            fx.tick == fx.c
        };
        if now && !self.muted(fx.ch) {
            self.note_cut(fx.ch);
        }
    }
}
