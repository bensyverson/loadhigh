//! A DMG sound model: APU register writes in, 16-bit stereo samples out.
//!
//! The interpreter's sound step publishes the register writes the ROM would
//! make each tick (`ldh_target::sound::SoundStep::publish`); [`Apu`] turns them
//! into audio a player can play. It models the four channels (two pulse, the
//! second without sweep; the wave channel and its RAM; noise), the frame
//! sequencer (length, sweep and envelope clocks), the DAC and NR50, NR51 and
//! NR52, in T-cycles (4,194,304 a second), so a write lands on the cycle it
//! was made. A host that has only a frame's writes uses [`Apu::frame`], which
//! lands them at one point of the frame ([`Config::write_offset`]).
//!
//! It is held to SameBoy, the oracle gbcli runs, by the differential test in
//! tests/it/ (project/2026-12-01-apu-model.md says how close, and which DMG
//! quirks it models and which it leaves out).
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability), so it builds for
//! `wasm32-unknown-unknown`.

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

/// T-cycles in one second of DMG time.
pub const CLOCK_HZ: u32 = 4_194_304;
/// T-cycles in one video frame (154 lines of 456).
pub const FRAME_CYCLES: u32 = 70_224;

/// The writes a LoadHigh ROM's own init makes before its first tick (NR50
/// master volume 7 on both sides, NR51 every channel on both sides). The
/// interpreter's sound step does not publish them, so a host sends them
/// before the first frame's writes.
pub const ROM_INIT_WRITES: [(u16, u8); 2] = [(0xFF24, 0x77), (0xFF25, 0xFF)];

/// The four sound channels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Pulse1,
    Pulse2,
    Wave,
    Noise,
}

/// What a channel is doing now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelState {
    /// The channel's status bit in NR52.
    pub on: bool,
    /// Whether its DAC is powered.
    pub dac: bool,
    /// The 4-bit sample it feeds its DAC now.
    pub level: u8,
    /// The envelope volume (pulse, noise), or the wave channel's level mask
    /// (15, 7, 3 or 0).
    pub volume: u8,
    /// The 11-bit period register (pulse and wave); 0 for noise.
    pub frequency: u16,
}

/// How an [`Apu`] renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// Output samples a second; each is the average of the T-cycles it spans.
    pub sample_rate: u32,
    /// How far into a sequencer step (8,192 T-cycles) the model starts.
    pub sequencer_phase: u32,
    /// The T-cycle of a frame at which [`Apu::frame`] applies its writes.
    pub write_offset: u32,
}

mod apu;
mod envelope;
mod length;
mod noise;
mod output;
mod pulse;
mod wave;

pub use apu::Apu;
