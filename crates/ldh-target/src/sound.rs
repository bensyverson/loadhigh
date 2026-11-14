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

/// The wave voice's on/off register (NR30) and its sample RAM.
const NR30: u16 = 0xFF1A;
const WAVE_RAM: u16 = 0xFF30;
/// NR50, the master volume, and NR51, the pan.
const NR50: u16 = 0xFF24;
const NR51: u16 = 0xFF25;
/// A strike's start bit, kept out of the image so a tune cannot restart.
const START: u8 = 0x80;
/// The envelope a stop writes: level 0, way up, which keeps the DAC on.
const SILENT_ENV: u8 = 0x08;

/// The hardware layer's sound state between publications: whether a
/// shape published without a wave strike waits for the next one (open
/// question 466 (b)).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SoundStep {
    shape_waiting: bool,
}

impl SoundStep {
    /// The step's register writes for one published tick, in order, as
    /// (address, value): each marked voice in voice order, then the mix
    /// if it changed.
    pub fn publish(&mut self, latch: Latch, image: &Image) -> Vec<(u16, u8)> {
        self.shape_waiting |= latch.fresh & FRESH_SHAPE != 0;
        let mut out = Vec::new();
        for (v, (&(first, len, reg), mark)) in VOICES.iter().zip(latch.marks).enumerate() {
            let bytes = &image.regs[first..first + len];
            let at = |i: usize| (reg + i as u16, bytes[i]);
            match (mark, v) {
                (Mark::Idle, _) | (Mark::Tune, 3) => {}
                (Mark::Strike, _) => {
                    if v == 2 && std::mem::take(&mut self.shape_waiting) {
                        out.push((NR30, 0));
                        out.extend((0u16..).zip(image.cells).map(|(i, c)| (WAVE_RAM + i, c)));
                        out.push((NR30, START));
                    }
                    out.extend((0..len - 1).map(at));
                    out.push((reg + len as u16 - 1, bytes[len - 1] | START));
                }
                // The sweep or the volume first, then the period's two
                // bytes, without the start bit.
                (Mark::Tune, 0) => out.extend([at(0), at(3), at(4)]),
                (Mark::Tune, 1) => out.extend([at(2), at(3)]),
                (Mark::Tune, _) => out.extend([at(2), at(3), at(4)]),
                // The wave's volume to 0; a stop never turns a DAC off.
                (Mark::Stop, 2) => out.push((reg + 2, 0)),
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
