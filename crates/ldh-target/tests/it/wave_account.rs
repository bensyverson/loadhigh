//! The wave voice's idle account, its length stop, the heal and the idle
//! load (05-kernel-sequencer.md ▸ The module ▸ The sound step, Revision
//! 47; questions 455 (d), 477 (a), 487 (a), 488; spike S16). The step
//! keeps its own account of whether the wave voice is idle, counted in
//! published ticks: a note of length L is idle ceil((L + 1) · 15 / 64)
//! ticks after its strike (L = 1 counts as 256), a stopped note one tick
//! after its stop, and the voice starts idle. Expected writes are read off
//! 05 by hand (addresses from Pan Docs ▸ Audio Registers), not from a run.

use ldh_target::sound::{FRESH_SHAPE, Image, Latch, Mark, SoundStep};

const NR30: u16 = 0xFF1A;
const NR31: u16 = 0xFF1B;
const NR32: u16 = 0xFF1C;
const NR34: u16 = 0xFF1E;

/// An image whose wave note rings on (no length bit), its cells 0xC0 + i.
fn image() -> Image {
    let mut regs = [0u8; 18];
    regs[9..14].copy_from_slice(&[0x80, 0x00, 0x20, 0x0B, 0x06]);
    let mut cells = [0u8; 16];
    for (i, b) in cells.iter_mut().enumerate() {
        *b = 0xC0 + i as u8;
    }
    Image {
        regs,
        cells,
        master: 0x77,
        pan: 0xFF,
    }
}

/// The same image with a wave note of `length` 256ths of a second, as
/// `sound.wave` writes it: NR31 = 256 − length, the length bit in NR34.
fn with_length(length: u16) -> Image {
    let mut i = image();
    i.regs[10] = (256 - length) as u8;
    i.regs[13] |= 0x40;
    i
}

fn wave(mark: Mark, fresh: u8) -> Latch {
    Latch {
        marks: [Mark::Idle, Mark::Idle, mark, Mark::Idle],
        fresh,
    }
}

fn quiet() -> Latch {
    wave(Mark::Idle, 0)
}

/// The 16 cells' writes to wave RAM.
fn cells(img: &Image) -> Vec<(u16, u8)> {
    (0u16..)
        .zip(img.cells)
        .map(|(i, c)| (0xFF30 + i, c))
        .collect()
}

/// The wave strike's own five writes.
fn voice(img: &Image) -> Vec<(u16, u8)> {
    let r = &img.regs[9..14];
    vec![
        (0xFF1A, r[0]),
        (0xFF1B, r[1]),
        (0xFF1C, r[2]),
        (0xFF1D, r[3]),
        (0xFF1E, r[4] | 0x80),
    ]
}

/// Whether a strike with a new shape, made `ticks` published ticks after
/// `setup`, finds the voice idle: it loads with no DAC switch exactly then.
fn idle_after(setup: &[(Latch, Image)], ticks: usize) -> bool {
    let mut s = SoundStep::default();
    for (l, img) in setup {
        s.publish(*l, img);
    }
    for _ in 1..ticks {
        s.publish(quiet(), &image());
    }
    let w = s.publish(wave(Mark::Strike, FRESH_SHAPE), &image());
    match w.first() {
        Some(&(NR30, 0x00)) => false,
        Some(&(0xFF30, _)) => true,
        _ => panic!("not a load: {w:x?}"),
    }
}

mod stop {
    use super::*;

    /// Question 477 (a): volume 0, then NR31 $FF and NR34 the image's
    /// byte with the length bit set and no start bit.
    #[test]
    fn the_wave_stop_writes_volume_0_then_a_length_of_one() {
        let img = image();
        let w = SoundStep::default().publish(wave(Mark::Stop, 0), &img);
        assert_eq!(w, [(NR32, 0x00), (NR31, 0xFF), (NR34, 0x46)]);
    }

    /// A note that had a length keeps the bit; no start bit either way.
    #[test]
    fn a_stop_over_a_length_keeps_the_period_high_bits_and_the_length_bit() {
        let img = with_length(40);
        let w = SoundStep::default().publish(wave(Mark::Stop, 0), &img);
        assert_eq!(w, [(NR32, 0x00), (NR31, 0xFF), (NR34, 0x46)]);
    }
}

mod account {
    use super::*;

    #[test]
    fn the_voice_starts_idle_so_the_first_load_switches_nothing() {
        assert!(idle_after(&[], 1));
    }

    #[test]
    fn a_note_with_no_length_rings_until_stopped() {
        let strike = [(wave(Mark::Strike, 0), image())];
        assert!(!idle_after(&strike, 1));
        assert!(!idle_after(&strike, 300));
        let mut stopped = vec![(wave(Mark::Strike, 0), image())];
        stopped.extend((0..298).map(|_| (quiet(), image())));
        stopped.push((wave(Mark::Stop, 0), image()));
        assert!(idle_after(&stopped, 1));
    }

    /// S16 ▸ The idle load and the account: the length stop idled the
    /// voice within 3 ms at every phase measured, so by the next tick.
    #[test]
    fn a_stopped_note_is_idle_the_tick_after_its_stop() {
        let setup = [
            (wave(Mark::Strike, 0), image()),
            (wave(Mark::Stop, 0), image()),
        ];
        assert!(idle_after(&setup, 1));
    }

    /// ceil((L + 1) · 15 / 64) ticks: 4 → 2, 40 → 10, 63 → 15, 64 → 16,
    /// 200 → 48; and not one tick sooner.
    #[test]
    fn a_note_of_length_l_is_idle_ceil_l_plus_1_times_15_over_64_ticks_after_its_strike() {
        for (length, ticks) in [(4, 2), (40, 10), (63, 15), (64, 16), (200, 48), (255, 60)] {
            let strike = [(wave(Mark::Strike, 0), with_length(length))];
            assert!(
                !idle_after(&strike, ticks - 1),
                "L = {length}: active at {}",
                ticks - 1
            );
            assert!(idle_after(&strike, ticks), "L = {length}: idle at {ticks}");
        }
    }

    /// NR31 $00 with the length bit is 256/256 s; and a length of 1 can
    /// run 255/256 s on the DMG, when its strike enables the length while
    /// the divider's low bit is 1 (S16 ▸ The idle load and the account), so
    /// the account gives both 256: 61 ticks.
    #[test]
    fn lengths_of_256_and_of_1_count_as_256() {
        for length in [256, 1] {
            let strike = [(wave(Mark::Strike, 0), with_length(length))];
            assert!(!idle_after(&strike, 60), "L = {length}");
            assert!(idle_after(&strike, 61), "L = {length}");
        }
    }

    #[test]
    fn a_tune_leaves_the_account_alone() {
        let setup = [
            (wave(Mark::Strike, 0), with_length(4)),
            (wave(Mark::Tune, 0), with_length(4)),
        ];
        assert!(idle_after(&setup, 1));
        let ringing = [
            (wave(Mark::Strike, 0), image()),
            (wave(Mark::Stop, 0), image()),
            (wave(Mark::Tune, 0), image()),
        ];
        assert!(idle_after(&ringing, 1));
    }

    /// The load turns the DAC off, which idles the voice, so its strike
    /// is from idle; the note it starts is then active by its own length.
    #[test]
    fn a_load_s_strike_starts_the_account_again() {
        let setup = [(wave(Mark::Strike, FRESH_SHAPE), with_length(4))];
        assert!(!idle_after(&setup, 1));
        assert!(idle_after(&setup, 2));
    }
}

mod load {
    use super::*;

    /// Question 488: idle by the account, the 16 bytes go in with the DAC
    /// left on, then the voice's five bytes.
    #[test]
    fn a_shape_loaded_while_idle_writes_the_samples_and_no_dac_switch() {
        let img = image();
        let w = SoundStep::default().publish(wave(Mark::Strike, FRESH_SHAPE), &img);
        let mut want = cells(&img);
        want.extend(voice(&img));
        assert_eq!(w, want);
    }
}

mod heal {
    use super::*;

    /// A shape loaded (tick 0), a strike over the sounding note (tick 1,
    /// possibly damaged), and a stop (tick 2): the step after.
    fn damaged_then_stopped() -> SoundStep {
        let img = image();
        let mut s = SoundStep::default();
        s.publish(wave(Mark::Strike, FRESH_SHAPE), &img);
        s.publish(wave(Mark::Strike, 0), &img);
        s.publish(wave(Mark::Stop, 0), &img);
        s
    }

    /// Question 455 (d): at the first tick the voice is idle, the 16
    /// bytes again from the shape, with no NR30 write; once.
    #[test]
    fn the_first_idle_tick_after_a_strike_over_an_active_voice_rewrites_the_shape() {
        let img = image();
        let mut s = damaged_then_stopped();
        assert_eq!(s.publish(quiet(), &img), cells(&img));
        assert_eq!(s.publish(quiet(), &img), []);
    }

    /// The heal goes before a strike the same tick, which is then from idle.
    #[test]
    fn the_heal_goes_before_the_waves_strike_that_tick() {
        let img = image();
        let mut s = damaged_then_stopped();
        let mut want = cells(&img);
        want.extend(voice(&img));
        assert_eq!(s.publish(wave(Mark::Strike, 0), &img), want);
        // Struck from idle: nothing to heal at the next idle tick.
        s.publish(wave(Mark::Stop, 0), &img);
        assert_eq!(s.publish(quiet(), &img), []);
    }

    #[test]
    fn the_heal_waits_for_the_voice_to_be_idle() {
        let img = image();
        let mut s = SoundStep::default();
        s.publish(wave(Mark::Strike, FRESH_SHAPE), &img);
        s.publish(wave(Mark::Strike, 0), &with_length(40));
        for t in 1..10 {
            assert_eq!(s.publish(quiet(), &img), [], "tick {t} after the strike");
        }
        assert_eq!(
            s.publish(quiet(), &img),
            cells(&img),
            "tick 10: idle by length"
        );
    }

    /// The cells as they are at the heal, the shape last loaded.
    #[test]
    fn the_heal_writes_the_cells_as_they_are() {
        let mut img = image();
        let mut s = damaged_then_stopped();
        img.cells[3] = 0x5A;
        let w = s.publish(quiet(), &img);
        assert_eq!(w[3], (0xFF33, 0x5A));
        assert_eq!(w.len(), 16);
    }

    /// A new shape waiting is loaded whole by the next strike, so the heal
    /// is skipped; that strike, from idle, loads with no switch.
    #[test]
    fn no_heal_while_a_new_shape_waits() {
        let img = image();
        let mut s = damaged_then_stopped();
        assert_eq!(
            s.publish(wave(Mark::Stop, FRESH_SHAPE), &img),
            [(NR32, 0x00), (NR31, 0xFF), (NR34, 0x46)]
        );
        assert_eq!(s.publish(quiet(), &img), []);
        let mut want = cells(&img);
        want.extend(voice(&img));
        assert_eq!(s.publish(wave(Mark::Strike, 0), &img), want);
        s.publish(wave(Mark::Stop, 0), &img);
        assert_eq!(s.publish(quiet(), &img), [], "the load healed it");
    }

    /// The same strikes and stop heal with a shape loaded first, and not
    /// without one.
    #[test]
    fn no_heal_before_any_shape_was_loaded() {
        let img = image();
        let healed = |first: u8| {
            let mut s = SoundStep::default();
            s.publish(wave(Mark::Strike, first), &img);
            s.publish(wave(Mark::Strike, 0), &img);
            s.publish(wave(Mark::Stop, 0), &img);
            s.publish(quiet(), &img)
        };
        assert_eq!(healed(FRESH_SHAPE), cells(&img));
        assert_eq!(healed(0), []);
    }

    /// A strike after a stop is from idle, and one straight over the
    /// sounding note is not: only the second has anything to heal.
    #[test]
    fn a_strike_after_a_rest_marks_nothing() {
        let img = image();
        let healed = |rest: bool| {
            let mut s = SoundStep::default();
            s.publish(wave(Mark::Strike, FRESH_SHAPE), &img);
            if rest {
                s.publish(wave(Mark::Stop, 0), &img);
            } else {
                s.publish(quiet(), &img);
            }
            s.publish(wave(Mark::Strike, 0), &img);
            s.publish(wave(Mark::Stop, 0), &img);
            s.publish(quiet(), &img)
        };
        assert_eq!(healed(false), cells(&img));
        assert_eq!(healed(true), []);
    }

    /// The heal sits in the wave's place among the voices.
    #[test]
    fn the_heal_goes_in_the_waves_place_among_the_voices() {
        let img = image();
        let mut s = damaged_then_stopped();
        let w = s.publish(
            Latch {
                marks: [Mark::Stop, Mark::Idle, Mark::Idle, Mark::Stop],
                fresh: 0,
            },
            &img,
        );
        let mut want = vec![(0xFF12, 0x08), (0xFF14, 0x80)];
        want.extend(cells(&img));
        want.extend([(0xFF21, 0x08), (0xFF23, 0x80)]);
        assert_eq!(w, want);
    }
}
