//! The sound step's model (05-kernel-sequencer.md ▸ The module ▸ The sound
//! step, Revision 36; leaf wTXM7d): the register writes the hardware
//! layer's step makes for a published tick's marks, from std.sound's
//! image. Every expected write is read off 05's list by hand, the
//! addresses from Pan Docs ▸ Audio Registers (NR10 $FF10 to NR52, wave RAM
//! $FF30); none was taken from a run of the model. Where 05 leaves the
//! list open, the reading built is open question 466's.

use ldh_target::sound::{FRESH_MIX, FRESH_SHAPE, Image, Latch, Mark, SoundStep};

/// An image whose every byte names its place: byte i holds 0x10 + i, the
/// wave's cells 0xC0 + i, so a write shows which byte it took.
fn image() -> Image {
    let mut regs = [0u8; 18];
    for (i, b) in regs.iter_mut().enumerate() {
        *b = 0x10 + i as u8;
    }
    let mut cells = [0u8; 16];
    for (i, b) in cells.iter_mut().enumerate() {
        *b = 0xC0 + i as u8;
    }
    Image {
        regs,
        cells,
        master: 0x53,
        pan: 0xA5,
    }
}

fn latch(marks: [Mark; 4], fresh: u8) -> Latch {
    Latch { marks, fresh }
}

fn one(voice: usize, mark: Mark) -> Latch {
    let mut marks = [Mark::Idle; 4];
    marks[voice] = mark;
    latch(marks, 0)
}

fn step(l: Latch) -> Vec<(u16, u8)> {
    SoundStep::default().publish(l, &image())
}

#[test]
fn an_idle_tick_writes_nothing() {
    assert_eq!(step(latch([Mark::Idle; 4], 0)), []);
}

mod strike {
    use super::*;

    #[test]
    fn pulse_one_writes_its_five_bytes_the_last_with_the_start_bit() {
        assert_eq!(
            step(one(0, Mark::Strike)),
            [
                (0xFF10, 0x10),
                (0xFF11, 0x11),
                (0xFF12, 0x12),
                (0xFF13, 0x13),
                (0xFF14, 0x94)
            ]
        );
    }

    #[test]
    fn pulse_two_writes_its_four_bytes() {
        assert_eq!(
            step(one(1, Mark::Strike)),
            [
                (0xFF16, 0x15),
                (0xFF17, 0x16),
                (0xFF18, 0x17),
                (0xFF19, 0x98)
            ]
        );
    }

    #[test]
    fn the_wave_writes_its_five_bytes_and_no_shape_when_none_waits() {
        assert_eq!(
            step(one(2, Mark::Strike)),
            [
                (0xFF1A, 0x19),
                (0xFF1B, 0x1A),
                (0xFF1C, 0x1B),
                (0xFF1D, 0x1C),
                (0xFF1E, 0x9D)
            ]
        );
    }

    /// 05: "only if a new shape is waiting: turn it off, load the 16
    /// `cells` bytes, turn it on; then write" (question 466 (a)). Since
    /// Revision 47 only while the voice is active by the step's account
    /// (question 488), so the voice is struck first: the image's wave
    /// note has no length bit ($1D), so it rings on.
    #[test]
    fn the_wave_loads_a_waiting_shape_off_and_on_first() {
        let mut s = SoundStep::default();
        s.publish(one(2, Mark::Strike), &image());
        let mut l = one(2, Mark::Strike);
        l.fresh = FRESH_SHAPE;
        let mut want = vec![(0xFF1A, 0x00)];
        want.extend((0..16).map(|i| (0xFF30 + i, 0xC0 + i as u8)));
        want.push((0xFF1A, 0x80));
        want.extend([
            (0xFF1A, 0x19),
            (0xFF1B, 0x1A),
            (0xFF1C, 0x1B),
            (0xFF1D, 0x1C),
            (0xFF1E, 0x9D),
        ]);
        assert_eq!(s.publish(l, &image()), want);
    }

    /// A shape published without a strike waits for the wave's next one
    /// (question 466 (b)). The stop is the length stop since Revision 47
    /// (question 477 (a)), and the strike finds the voice idle, so it loads
    /// with no DAC switch (question 488): this said 1 + 16 + 1 + 5 writes,
    /// NR30 $00 first.
    #[test]
    fn a_shape_published_without_a_strike_waits_for_the_next() {
        let mut s = SoundStep::default();
        let mut l = one(2, Mark::Stop);
        l.fresh = FRESH_SHAPE;
        assert_eq!(
            s.publish(l, &image()),
            [(0xFF1C, 0x00), (0xFF1B, 0xFF), (0xFF1E, 0x5D)]
        );
        let w = s.publish(one(2, Mark::Strike), &image());
        assert_eq!(w.len(), 16 + 5, "{w:x?}");
        assert_eq!(w[0], (0xFF30, 0xC0));
        // Loaded once: the strike after it finds none waiting.
        assert_eq!(s.publish(one(2, Mark::Strike), &image()).len(), 5);
    }

    #[test]
    fn the_noise_writes_its_four_bytes() {
        assert_eq!(
            step(one(3, Mark::Strike)),
            [
                (0xFF20, 0x1E),
                (0xFF21, 0x1F),
                (0xFF22, 0x20),
                (0xFF23, 0xA1)
            ]
        );
    }
}

mod tune {
    use super::*;

    #[test]
    fn pulse_one_writes_its_sweep_then_its_period() {
        assert_eq!(
            step(one(0, Mark::Tune)),
            [(0xFF10, 0x10), (0xFF13, 0x13), (0xFF14, 0x14)]
        );
    }

    #[test]
    fn pulse_two_writes_its_period() {
        assert_eq!(step(one(1, Mark::Tune)), [(0xFF18, 0x17), (0xFF19, 0x18)]);
    }

    #[test]
    fn the_wave_writes_its_volume_then_its_period() {
        assert_eq!(
            step(one(2, Mark::Tune)),
            [(0xFF1C, 0x1B), (0xFF1D, 0x1C), (0xFF1E, 0x1D)]
        );
    }

    #[test]
    fn the_noise_has_no_pitch_to_write() {
        assert_eq!(step(one(3, Mark::Tune)), []);
    }
}

mod stop {
    use super::*;

    /// "$08 to the envelope byte (level 0, way up) and then the start bit
    /// alone to the last byte".
    #[test]
    fn a_pulse_or_the_noise_restarts_silent_with_its_dac_on() {
        assert_eq!(step(one(0, Mark::Stop)), [(0xFF12, 0x08), (0xFF14, 0x80)]);
        assert_eq!(step(one(1, Mark::Stop)), [(0xFF17, 0x08), (0xFF19, 0x80)]);
        assert_eq!(step(one(3, Mark::Stop)), [(0xFF21, 0x08), (0xFF23, 0x80)]);
    }

    /// Revision 47 (question 477 (a)): the volume to 0, then the length
    /// stop, NR31 $FF and NR34 the image's byte ($1D) with the length bit,
    /// no start bit. This read the volume write alone.
    #[test]
    fn the_wave_zeroes_its_volume_then_writes_a_length_of_one() {
        assert_eq!(
            step(one(2, Mark::Stop)),
            [(0xFF1C, 0x00), (0xFF1B, 0xFF), (0xFF1E, 0x5D)]
        );
    }
}

#[test]
fn a_changed_mix_writes_the_master_volume_then_the_pan() {
    assert_eq!(
        step(latch([Mark::Idle; 4], FRESH_MIX)),
        [(0xFF24, 0x53), (0xFF25, 0xA5)]
    );
}

/// The wave's stop is three writes since Revision 47 (question 477 (a)).
#[test]
fn the_voices_go_in_order_and_the_mix_last() {
    let w = step(latch(
        [Mark::Stop, Mark::Stop, Mark::Stop, Mark::Stop],
        FRESH_MIX,
    ));
    assert_eq!(
        w,
        [
            (0xFF12, 0x08),
            (0xFF14, 0x80),
            (0xFF17, 0x08),
            (0xFF19, 0x80),
            (0xFF1C, 0x00),
            (0xFF1B, 0xFF),
            (0xFF1E, 0x5D),
            (0xFF21, 0x08),
            (0xFF23, 0x80),
            (0xFF24, 0x53),
            (0xFF25, 0xA5)
        ]
    );
}

#[test]
fn a_mark_reads_from_std_sounds_pending_index() {
    let marks: Vec<_> = (0..5).map(Mark::from_index).collect();
    assert_eq!(
        marks,
        [
            Some(Mark::Idle),
            Some(Mark::Tune),
            Some(Mark::Strike),
            Some(Mark::Stop),
            None
        ]
    );
}
