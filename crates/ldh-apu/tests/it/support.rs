//! Shared helpers: a powered-on model at a known sequencer phase, and ways to
//! watch a channel cycle by cycle.

use std::collections::BTreeSet;

use ldh_apu::{Apu, Channel, ChannelState, Config};

pub const NR10: u16 = 0xFF10;
pub const NR11: u16 = 0xFF11;
pub const NR12: u16 = 0xFF12;
pub const NR13: u16 = 0xFF13;
pub const NR14: u16 = 0xFF14;
pub const NR21: u16 = 0xFF16;
pub const NR22: u16 = 0xFF17;
pub const NR23: u16 = 0xFF18;
pub const NR24: u16 = 0xFF19;
pub const NR30: u16 = 0xFF1A;
pub const NR31: u16 = 0xFF1B;
pub const NR32: u16 = 0xFF1C;
pub const NR33: u16 = 0xFF1D;
pub const NR34: u16 = 0xFF1E;
pub const NR41: u16 = 0xFF20;
pub const NR42: u16 = 0xFF21;
pub const NR43: u16 = 0xFF22;
pub const NR44: u16 = 0xFF23;
pub const NR50: u16 = 0xFF24;
pub const NR51: u16 = 0xFF25;
pub const NR52: u16 = 0xFF26;
pub const WAVE_RAM: u16 = 0xFF30;

pub const STEP: u32 = 8192;
/// T-cycles the sweep clock runs ahead of sequencer steps 2 and 6.
pub const SWEEP_LEAD: u32 = 1792;

pub fn config(sequencer_phase: u32) -> Config {
    Config {
        sample_rate: 32_768,
        sequencer_phase,
        write_offset: 0,
    }
}

/// An APU that was powered off and on at sequencer phase 0: every register
/// clear, the next sequencer step 0, due in 8,192 cycles.
pub fn fresh() -> Apu {
    fresh_at(0)
}

/// As [`fresh`], with the cycle counter `phase` into the sequencer's turn
/// (so the next step is `phase / 8192 + 1`) before the power cycle resets
/// the step to 0.
pub fn fresh_at(phase: u32) -> Apu {
    let mut apu = Apu::new(config(phase));
    apu.write(NR52, 0x00);
    apu.write(NR52, 0x80);
    apu
}

pub fn run(apu: &mut Apu, cycles: u32) {
    let mut sink = Vec::new();
    apu.run(cycles, &mut sink);
}

/// The 4-bit levels `channel` feeds its DAC over the next `cycles` cycles.
pub fn levels(apu: &mut Apu, channel: Channel, cycles: u32) -> BTreeSet<u8> {
    let mut seen = BTreeSet::new();
    for _ in 0..cycles {
        run(apu, 1);
        seen.insert(apu.channel(channel).level);
    }
    seen
}

pub fn state(apu: &Apu, channel: Channel) -> ChannelState {
    apu.channel(channel)
}

pub fn on(apu: &Apu, channel: Channel) -> bool {
    apu.channel(channel).on
}
