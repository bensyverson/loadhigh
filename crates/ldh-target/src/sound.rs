//! The `dmg` sound step's model (05-kernel-sequencer.md ▸ The module ▸ The
//! sound step): the register writes the hardware layer's one sound
//! routine makes when a tick publishes, from the marks it was handed and
//! std.sound's image. The ROM's routine and this model must agree, since
//! the interpreter's trace carries what [`SoundStep::publish`] returns
//! (06 ▸ Trace format ▸ Sound in the trace) and the oracle compares it
//! with gbcli's audio log. Where 05 leaves the list open, the reading is
//! open question 466's.

/// A voice's mark, std.sound's `Pending`, in its declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Idle,
    Tune,
    Strike,
    Stop,
}

impl Mark {
    /// The mark of `Pending`'s member index `i`.
    pub const fn from_index(i: u8) -> Option<Mark> {
        match i {
            0 => Some(Mark::Idle),
            1 => Some(Mark::Tune),
            2 => Some(Mark::Strike),
            3 => Some(Mark::Stop),
            _ => None,
        }
    }
}

/// std.sound's `FRESH_SHAPE`: new wave samples are in `cells`.
pub const FRESH_SHAPE: u8 = 1;
/// std.sound's `FRESH_MIX`: the master volume or the pan changed.
pub const FRESH_MIX: u8 = 2;

/// What a published tick hands the hardware layer: each voice's mark,
/// pulse one, pulse two, the wave and the noise, and std.sound's `fresh`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Latch {
    pub marks: [Mark; 4],
    pub fresh: u8,
}

/// std.sound's image as the step reads it: `image`, `cells`,
/// `mix_master` and `mix_pan`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Image {
    pub regs: [u8; 18],
    pub cells: [u8; 16],
    pub master: u8,
    pub pan: u8,
}

/// Where each voice's run of `Image::regs` starts, and the register its
/// first byte goes to: pulse one NR10, pulse two NR21, the wave NR30, the
/// noise NR41 [R: Pan Docs ▸ Audio Registers].
const VOICES: [(usize, usize, u16); 4] = [
    (0, 5, 0xFF10),
    (5, 4, 0xFF16),
    (9, 5, 0xFF1A),
    (14, 4, 0xFF20),
];

/// The wave voice's on/off register (NR30), its length (NR31) and its
/// sample RAM.
const NR30: u16 = 0xFF1A;
const NR31: u16 = 0xFF1B;
const WAVE_RAM: u16 = 0xFF30;
/// The wave's bytes in `Image::regs`: its length, and its period high
/// byte with the length-on bit.
const WAVE_LENGTH: usize = 10;
const WAVE_HIGH: usize = 13;
const LENGTH_ON: u8 = 0x40;
/// NR50, the master volume, and NR51, the pan.
const NR50: u16 = 0xFF24;
const NR51: u16 = 0xFF25;
/// A strike's start bit, kept out of the image so a tune cannot restart.
const START: u8 = 0x80;
/// The envelope a stop writes: level 0, way up, which keeps the DAC on.
const SILENT_ENV: u8 = 0x08;

/// The hardware layer's sound state between publications: whether a
/// shape published without a wave strike waits for the next one (open
/// question 466 (b)), and the wave voice's idle account (05 ▸ The sound
/// step, Revision 47), which the ROM's step keeps the same way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SoundStep {
    shape_waiting: bool,
    wave: Wave,
    /// A wave strike over the active voice may have changed its RAM since
    /// the last load (the DMG's fault; question 455 (d)).
    damaged: bool,
    /// A shape has been loaded since power-on, so there is one to heal.
    loaded: bool,
}

/// The wave voice by the step's own account, counted in published ticks
/// and never read from NR52: idle, sounding with no length, or idle after
/// this many more publications.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Wave {
    /// The voice starts idle: power-on turns its DAC on without a strike.
    #[default]
    Idle,
    Rings,
    For(u16),
}

impl Wave {
    /// The account for a note struck with the wave's image bytes: a length
    /// of L 256ths of a second is idle ceil((L + 1) × 15 / 64) ticks on,
    /// since a tick (1/59.73 s) is longer than 64/15 of the length clock's
    /// 1/256 s and the first clock comes within one 256th. L = 1 counts
    /// as 256: a strike that turns the length on while the APU divider's
    /// low bit is 1 clocks it to 0 at once, and the start then reloads it
    /// to 255 [V SameBoy apu.c ▸ NR34; spike S16 part 5].
    fn struck(regs: &[u8; 18]) -> Wave {
        if regs[WAVE_HIGH] & LENGTH_ON == 0 {
            return Wave::Rings;
        }
        let l = match 256 - u16::from(regs[WAVE_LENGTH]) {
            1 => 256,
            l => l,
        };
        Wave::For(((l + 1) * 15).div_ceil(64))
    }

    /// One published tick has passed.
    fn tick(self) -> Wave {
        match self {
            Wave::For(n) if n <= 1 => Wave::Idle,
            Wave::For(n) => Wave::For(n - 1),
            w => w,
        }
    }
}

impl SoundStep {
    /// The step's register writes for one published tick, in order, as
    /// (address, value): each marked voice in voice order, a due heal of
    /// the wave's samples in the wave's place, then the mix if it changed.
    pub fn publish(&mut self, latch: Latch, image: &Image) -> Vec<(u16, u8)> {
        self.shape_waiting |= latch.fresh & FRESH_SHAPE != 0;
        self.wave = self.wave.tick();
        let samples = (0u16..).zip(image.cells).map(|(i, c)| (WAVE_RAM + i, c));
        let mut out = Vec::new();
        for (v, (&(first, len, reg), mark)) in VOICES.iter().zip(latch.marks).enumerate() {
            let bytes = &image.regs[first..first + len];
            let at = |i: usize| (reg + i as u16, bytes[i]);
            // The heal: idle, the 16 bytes land with the DAC left on and
            // make no sound; a waiting shape's load rewrites them anyway.
            let idle = self.wave == Wave::Idle;
            if v == 2 && idle && self.damaged && self.loaded && !self.shape_waiting {
                out.extend(samples.clone());
                self.damaged = false;
            }
            match (mark, v) {
                (Mark::Idle, _) | (Mark::Tune, 3) => {}
                (Mark::Strike, _) => {
                    if v == 2 {
                        if std::mem::take(&mut self.shape_waiting) {
                            // Active, the DAC goes off first, which idles it.
                            if !idle {
                                out.push((NR30, 0));
                            }
                            out.extend(samples.clone());
                            if !idle {
                                out.push((NR30, START));
                            }
                            self.loaded = true;
                            self.damaged = false;
                        } else if !idle {
                            self.damaged = true;
                        }
                        self.wave = Wave::struck(&image.regs);
                    }
                    out.extend((0..len - 1).map(at));
                    out.push((reg + len as u16 - 1, bytes[len - 1] | START));
                }
                // The sweep or the volume first, then the period's two
                // bytes, without the start bit.
                (Mark::Tune, 0) => out.extend([at(0), at(3), at(4)]),
                (Mark::Tune, 1) => out.extend([at(2), at(3)]),
                (Mark::Tune, _) => out.extend([at(2), at(3), at(4)]),
                // The wave's volume to 0, then a length of 1/256 s, which
                // idles the voice within the tick (question 477 (a)); no
                // start bit, and a stop never turns a DAC off.
                (Mark::Stop, 2) => {
                    out.extend([(reg + 2, 0), (NR31, 0xFF), (reg + 4, bytes[4] | LENGTH_ON)]);
                    if !idle {
                        self.wave = Wave::For(1);
                    }
                }
                // Restarted silent: the envelope, then the start bit alone.
                (Mark::Stop, _) => {
                    let env = if v == 0 { 2 } else { 1 };
                    out.push((reg + env, SILENT_ENV));
                    out.push((reg + len as u16 - 1, START));
                }
            }
        }
        if latch.fresh & FRESH_MIX != 0 {
            out.extend([(NR50, image.master), (NR51, image.pan)]);
        }
        out
    }
}
