//! Review rv93's probes of commit 7e36dc48 (05 Revision 47): the wave
//! voice's length stop, idle account, heal and idle load, run against an
//! independent model of the DMG wave channel's length counter written
//! from Pan Docs ▸ Audio details ▸ Obscure behavior and SameBoy's NR34
//! handling as S16's finding quotes it (not from `SoundStep`). The model:
//! a frame sequencer stepping every 2,048 M-cycles, the length clocked on
//! even steps; NR31 sets the counter to 256 − v; NR34 turning the length
//! on while the next step will not clock it clocks it once at once (to 0
//! disables the voice unless the write starts it); a start with the
//! counter at 0 reloads it to 256, or 255 when the length is on and the
//! next step will not clock it; NR30 $00 disables the voice. A published
//! tick is 17,556 M-cycles and the step's writes land 0 to 1,258 M-cycles
//! (1.2 ms, 05 ▸ Timing and the oracle) into it.

use ldh_target::sound::{FRESH_SHAPE, Image, Latch, Mark, SoundStep};

const TICK: u64 = 17_556;
const JITTER: u64 = 1_258;
const STEP: u64 = 2_048;

#[derive(Clone, Debug)]
struct Hw {
    on: bool,
    dac: bool,
    len_en: bool,
    counter: u16,
    /// The frame sequencer's next step's time and index.
    next_at: u64,
    next_k: u64,
    /// A start over the active voice since the last whole rewrite.
    damaged: bool,
    loaded: bool,
    ram_writes_this_tick: usize,
}

impl Hw {
    fn new(phase: u64) -> Hw {
        // Power-on: the DAC on at volume 0, the voice idle (05 Revision 36).
        Hw {
            on: false,
            dac: true,
            len_en: false,
            counter: 0,
            next_at: phase,
            next_k: 0,
            damaged: false,
            loaded: false,
            ram_writes_this_tick: 0,
        }
    }

    fn advance(&mut self, t: u64) {
        while self.next_at <= t {
            if self.next_k.is_multiple_of(2) && self.len_en && self.counter > 0 {
                self.counter -= 1;
                if self.counter == 0 {
                    self.on = false;
                }
            }
            self.next_k += 1;
            self.next_at += STEP;
        }
    }

    /// Applies one write; returns a violation, if any.
    fn write(&mut self, a: u16, v: u8, struck_over: &mut bool) -> Option<String> {
        match a {
            0xFF1A => {
                self.dac = v & 0x80 != 0;
                if !self.dac {
                    self.on = false;
                }
            }
            0xFF1B => self.counter = 256 - u16::from(v),
            0xFF1E => {
                let start = v & 0x80 != 0;
                let en = v & 0x40 != 0;
                let next_clocks = self.next_k.is_multiple_of(2);
                if !self.len_en && en && !next_clocks && self.counter > 0 {
                    self.counter -= 1;
                    if self.counter == 0 && !start {
                        self.on = false;
                    }
                }
                self.len_en = en;
                if start {
                    if self.on {
                        *struck_over = true;
                    }
                    if self.dac {
                        self.on = true;
                    }
                    if self.counter == 0 {
                        self.counter = if self.len_en && !next_clocks {
                            255
                        } else {
                            256
                        };
                    }
                }
            }
            0xFF30..=0xFF3F => {
                if self.on {
                    return Some(format!(
                        "wave RAM {a:04X} written while the voice is active"
                    ));
                }
                self.ram_writes_this_tick += 1;
            }
            _ => {}
        }
        None
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn wave_latch(mark: Mark, fresh: u8) -> Latch {
    Latch {
        marks: [Mark::Idle, Mark::Idle, mark, Mark::Idle],
        fresh,
    }
}

/// The image as std.sound's `wave` leaves it for a note of `length`.
fn struck(img: &mut Image, length: u8, low: u8) {
    img.regs[9] = 0x80;
    img.regs[10] = 0u8.wrapping_sub(length);
    img.regs[11] = 0x40;
    img.regs[12] = low;
    img.regs[13] = 0x06 | if length == 0 { 0 } else { 0x40 };
}

/// Whether the step's account says idle at the tick about to publish: a
/// clone given a strike with a fresh shape loads with no DAC switch.
fn account_idle(s: &SoundStep, img: &Image) -> bool {
    let mut c = s.clone();
    let w = c.publish(wave_latch(Mark::Strike, FRESH_SHAPE), img);
    w.first() != Some(&(0xFF1A, 0x00))
}

#[derive(Default, Debug)]
struct Tally {
    ticks: u64,
    late_idle: u64,
    late_switch: u64,
    heals: u64,
    damage: u64,
}

/// Runs one random sequence; panics on a violation.
fn run(seed: u64, ticks: u64, lengths: &[u8], tally: &mut Tally) {
    let mut r = Rng(seed);
    let mut hw = Hw::new(r.below(4096));
    let mut s = SoundStep::default();
    let mut img = Image {
        regs: [0; 18],
        cells: [0x5A; 16],
        master: 0x77,
        pan: 0xFF,
    };
    let mut log: Vec<String> = Vec::new();
    let mut shape_waits = false;
    let total = ticks + 80;
    for n in 0..total {
        let t = n * TICK + r.below(JITTER + 1);
        hw.advance(t);
        let idle = account_idle(&s, &img);
        if idle && hw.on {
            panic!(
                "seed {seed} tick {n}: the account says idle, the voice is active (counter {}, len {})\n{}",
                hw.counter,
                hw.len_en,
                log.join("\n")
            );
        }
        if !idle && !hw.on {
            tally.late_idle += 1;
        }
        let tail = n >= ticks;
        let (latch, what) = if tail {
            if n == ticks {
                std_stop(&mut img);
                (wave_latch(Mark::Stop, 0), "stop (tail)".to_string())
            } else {
                (wave_latch(Mark::Idle, 0), "quiet".to_string())
            }
        } else {
            match r.below(10) {
                0..=3 => (wave_latch(Mark::Idle, 0), "quiet".to_string()),
                4 | 5 => {
                    let l = lengths[r.below(lengths.len() as u64) as usize];
                    struck(&mut img, l, r.below(256) as u8);
                    (wave_latch(Mark::Strike, 0), format!("strike L={l}"))
                }
                6 => {
                    std_stop(&mut img);
                    (wave_latch(Mark::Stop, 0), "stop".to_string())
                }
                7 => {
                    img.regs[12] = r.below(256) as u8;
                    (wave_latch(Mark::Tune, 0), "tune".to_string())
                }
                8 => {
                    // sound.shape alone: marks the wave stop.
                    img.cells = [r.below(256) as u8; 16];
                    (wave_latch(Mark::Stop, FRESH_SHAPE), "shape".to_string())
                }
                _ => {
                    // the sequencer's load(w) then sound.wave in one tick.
                    img.cells = [r.below(256) as u8; 16];
                    let l = lengths[r.below(lengths.len() as u64) as usize];
                    struck(&mut img, l, r.below(256) as u8);
                    (
                        wave_latch(Mark::Strike, FRESH_SHAPE),
                        format!("shape+strike L={l}"),
                    )
                }
            }
        };
        if latch.fresh & FRESH_SHAPE != 0 {
            shape_waits = true;
        }
        if latch.marks[2] == Mark::Strike {
            shape_waits = false;
        }
        let w = s.publish(latch, &img);
        log.push(format!(
            "tick {n} at {t}: {what} idle={idle} hw_on={} -> {w:x?}",
            hw.on
        ));
        hw.ram_writes_this_tick = 0;
        let switched = w.first() == Some(&(0xFF1A, 0x00));
        if switched && !hw.on {
            tally.late_switch += 1;
        }
        let mut struck_over = false;
        for &(a, v) in &w {
            if let Some(e) = hw.write(a, v, &mut struck_over) {
                panic!("seed {seed} tick {n}: {e}\n{}", log.join("\n"));
            }
        }
        if hw.ram_writes_this_tick == 16 {
            hw.loaded = true;
            if hw.damaged {
                tally.heals += 1;
            }
            hw.damaged = false;
        } else {
            assert_eq!(
                hw.ram_writes_this_tick, 0,
                "seed {seed} tick {n}: a partial load"
            );
        }
        if struck_over && hw.loaded {
            hw.damaged = true;
            tally.damage += 1;
        }
        tally.ticks += 1;
    }
    assert!(
        !hw.damaged || shape_waits,
        "seed {seed}: the shape was struck over and never rewritten after the voice went idle\n{}",
        log.join("\n")
    );
}

fn std_stop(img: &mut Image) {
    img.regs[11] = 0;
}

/// The safety property over many random sequences: whenever the account
/// says idle the modeled voice is idle, no wave RAM write lands while the
/// voice is active, and a strike over the active voice is always healed
/// once it stops.
#[test]
#[ignore = "pre-release: about 1.6 s alone; a model sweep; rv93_short_notes_against_the_model keeps the model warm"]
fn prerelease_rv93_the_account_is_never_early_against_a_length_counter_model() {
    let mut tally = Tally::default();
    for seed in 0..3000 {
        run(
            seed,
            200,
            &[0, 1, 2, 3, 4, 40, 63, 64, 200, 255],
            &mut tally,
        );
    }
    eprintln!("{tally:?}");
}

/// Short notes only, which stress the account's margin.
#[test]
fn rv93_short_notes_against_the_model() {
    let mut tally = Tally::default();
    for seed in 10_000..14_000 {
        run(seed, 120, &[1, 2, 3, 4, 5], &mut tally);
    }
    eprintln!("{tally:?}");
}

/// The length-1 note struck when the hardware's length bit is already on
/// (after any stop, which leaves it on) ends within 1/256 s (S16: 3.64 ms),
/// but the account holds it active 61 ticks: a strike or a hat change in
/// that second is taken as over an active voice (a needless heal, or the
/// DAC switch's click). Errs late, the safe way; this pins how late.
#[test]
fn rv93_a_length_1_note_after_a_stop_is_counted_61_ticks() {
    let mut img = Image {
        regs: [0; 18],
        cells: [0x5A; 16],
        master: 0x77,
        pan: 0xFF,
    };
    let mut s = SoundStep::default();
    let mut hw = Hw::new(0);
    let mut so = false;
    for (a, v) in s.publish(wave_latch(Mark::Stop, 0), &img) {
        hw.write(a, v, &mut so);
    }
    struck(&mut img, 1, 0x40);
    for (a, v) in s.publish(wave_latch(Mark::Strike, 0), &img) {
        hw.write(a, v, &mut so);
    }
    hw.advance(2 * TICK);
    assert!(!hw.on, "the model: idle within the tick");
    let mut active = 0;
    for _ in 0..70 {
        if !account_idle(&s, &img) {
            active += 1;
        }
        s.publish(wave_latch(Mark::Idle, 0), &img);
    }
    assert_eq!(
        active, 60,
        "ticks after the strike the account still says active"
    );
}
