//! Sound for a host: each tick's published register writes go through the
//! APU model one video frame at a time, so the audio is on the tick clock
//! and cannot drift from it.

use ldh_apu::{Apu, Config, ROM_INIT_WRITES};

/// The lowest and highest rate a host may ask for, in samples a second.
pub const MIN_SAMPLE_RATE: u32 = 8_000;
pub const MAX_SAMPLE_RATE: u32 = 192_000;

/// The rate a player renders at until its host says otherwise.
pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;

/// How far into a sequencer step the model starts: the value measured
/// against SameBoy for the boot handoff a LoadHigh ROM starts from
/// (project/2026-12-01-apu-model.md ▸ What it follows SameBoy on).
const SEQUENCER_PHASE: u32 = 5_632;

/// The T-cycle of a frame at which a tick's writes land: the ROM's sound
/// step runs in vblank, and 65,864 is the offset with the lowest worst-case
/// error against the ROM's audio (same doc ▸ Two facts a host needs).
const WRITE_OFFSET: u32 = 65_864;

fn config(sample_rate: u32) -> Config {
    Config {
        sample_rate,
        sequencer_phase: SEQUENCER_PHASE,
        write_offset: WRITE_OFFSET,
    }
}

/// An APU model fed a tick at a time, and the PCM the last step produced.
pub struct Audio {
    sample_rate: u32,
    apu: Apu,
    /// Whether tick 0 carries the writes a ROM's own start-up makes (the mix
    /// std.sound's image starts), which only a program that uses std.sound has.
    rom_init: bool,
    /// The ticks run, and the writes of those that made any: enough to
    /// replay the run into a model at another rate.
    ticks: u32,
    log: Vec<(u32, Vec<(u16, u8)>)>,
    /// Interleaved left and right samples since the last [`Audio::clear`].
    pcm: Vec<i16>,
}

impl Audio {
    /// A model at `sample_rate` (clamped to the sane range) before any tick.
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.clamp(MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        Audio {
            sample_rate,
            apu: Apu::new(config(sample_rate)),
            rom_init: true,
            ticks: 0,
            log: Vec::new(),
            pcm: Vec::new(),
        }
    }

    /// Without the ROM's start-up writes, for a program that never reaches
    /// std.sound: its ROM writes no mix, so the APU keeps the handoff's.
    /// Call it before the first tick.
    pub fn without_rom_init(mut self) -> Self {
        self.rom_init = false;
        self
    }

    /// One tick ran and published `writes`: renders its frame of audio and
    /// appends it to [`Audio::pcm`]. The first tick also carries the writes
    /// a ROM's own init makes, which the interpreter does not publish.
    pub fn tick(&mut self, writes: &[(u16, u8)]) {
        if !writes.is_empty() {
            self.log.push((self.ticks, writes.to_vec()));
        }
        frame(
            &mut self.apu,
            self.rom_init && self.ticks == 0,
            writes,
            &mut self.pcm,
        );
        self.ticks += 1;
    }

    /// The samples rendered since the last [`Audio::clear`].
    pub fn pcm(&self) -> &[i16] {
        &self.pcm
    }

    /// Forgets the samples taken so far; the model keeps playing.
    pub fn clear(&mut self) {
        self.pcm.clear();
    }

    /// Renders from now on at `sample_rate`, with the model in the state a
    /// run at that rate from the start would be in now: the run so far is
    /// replayed into a fresh model and its samples dropped. Refuses a rate
    /// outside [`MIN_SAMPLE_RATE`]..=[`MAX_SAMPLE_RATE`].
    pub fn set_sample_rate(&mut self, sample_rate: u32) -> bool {
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return false;
        }
        let mut apu = Apu::new(config(sample_rate));
        let mut scratch = Vec::new();
        let mut logged = self.log.iter().peekable();
        for tick in 0..self.ticks {
            let writes = match logged.next_if(|(at, _)| *at == tick) {
                Some((_, writes)) => writes.as_slice(),
                None => &[],
            };
            scratch.clear();
            frame(&mut apu, self.rom_init && tick == 0, writes, &mut scratch);
        }
        self.sample_rate = sample_rate;
        self.apu = apu;
        true
    }

    /// The rate it renders at.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }
}

/// One frame of `apu`, with the ROM's init writes ahead of `writes` when
/// `init`.
fn frame(apu: &mut Apu, init: bool, writes: &[(u16, u8)], out: &mut Vec<i16>) {
    if init {
        let all: Vec<(u16, u8)> = ROM_INIT_WRITES.iter().chain(writes).copied().collect();
        apu.frame(&all, out);
    } else {
        apu.frame(writes, out);
    }
}
