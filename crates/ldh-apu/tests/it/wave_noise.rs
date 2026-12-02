//! The wave channel and its RAM, and the noise channel's LFSR.

use std::collections::BTreeSet;

use ldh_apu::Channel;

use crate::support::*;

/// Wave RAM holding 0, 1, 2 ... 15 and then 0 ... 15 again.
fn load_ramp(apu: &mut ldh_apu::Apu) {
    for i in 0..16u16 {
        let hi = ((i * 2) % 16) as u8;
        let lo = ((i * 2 + 1) % 16) as u8;
        apu.write(WAVE_RAM + i, hi << 4 | lo);
    }
}

fn play_wave(apu: &mut ldh_apu::Apu, nr32: u8) {
    apu.write(NR30, 0x80);
    apu.write(NR32, nr32);
    apu.write(NR33, 0xFF);
    apu.write(NR34, 0x87); // period 2047: a sample every 2 cycles
}

#[test]
fn the_wave_plays_its_ram_at_the_chosen_volume() {
    for (nr32, top) in [(0x20, 15), (0x40, 7), (0x60, 3), (0x00, 0)] {
        let mut apu = fresh();
        load_ramp(&mut apu);
        play_wave(&mut apu, nr32);
        let seen = levels(&mut apu, Channel::Wave, 200);
        assert_eq!(seen.last(), Some(&top), "NR32 {nr32:#x}: {seen:?}");
    }
}

#[test]
fn the_full_volume_ramp_visits_every_level() {
    let mut apu = fresh();
    load_ramp(&mut apu);
    play_wave(&mut apu, 0x20);
    let seen = levels(&mut apu, Channel::Wave, 200);
    assert_eq!(seen, (0..16).collect::<BTreeSet<u8>>());
}

#[test]
fn wave_ram_written_while_the_channel_is_off_is_what_plays() {
    let mut apu = fresh();
    for i in 0..16 {
        apu.write(WAVE_RAM + i, 0x77);
    }
    play_wave(&mut apu, 0x20);
    run(&mut apu, 200); // the first sample step comes after the strike's delay
    let seen = levels(&mut apu, Channel::Wave, 200);
    assert_eq!(seen, BTreeSet::from([7]));
}

#[test]
fn wave_ram_survives_the_apu_powering_off() {
    let mut apu = fresh();
    for i in 0..16 {
        apu.write(WAVE_RAM + i, 0x99);
    }
    apu.write(NR52, 0x00);
    apu.write(NR52, 0x80);
    play_wave(&mut apu, 0x20);
    run(&mut apu, 200);
    let seen = levels(&mut apu, Channel::Wave, 200);
    assert_eq!(seen, BTreeSet::from([9]));
}

#[test]
fn the_wave_dac_follows_nr30_bit_7() {
    let mut apu = fresh();
    apu.write(NR30, 0x80);
    assert!(state(&apu, Channel::Wave).dac);
    apu.write(NR34, 0x80);
    assert!(on(&apu, Channel::Wave));
    apu.write(NR30, 0x00);
    assert!(!on(&apu, Channel::Wave), "DAC off ends the note");
}

#[test]
fn the_wave_period_is_a_sample_every_two_cycles_per_step_of_2048_minus_f() {
    let mut apu = fresh();
    load_ramp(&mut apu);
    apu.write(NR30, 0x80);
    apu.write(NR32, 0x20);
    apu.write(NR33, 0x00);
    apu.write(NR34, 0x84); // period 1024: 2048 cycles a sample
    run(&mut apu, 4096 + 100);
    let a = state(&apu, Channel::Wave).level;
    run(&mut apu, 2048);
    let b = state(&apu, Channel::Wave).level;
    run(&mut apu, 2048);
    let c = state(&apu, Channel::Wave).level;
    // The ramp climbs by one per sample, wrapping the 32-sample table.
    assert_eq!((b + 16 - a) % 16, 1);
    assert_eq!((c + 16 - b) % 16, 1);
}

fn noise_seq(width7: bool, beats: u32) -> Vec<u8> {
    let mut apu = fresh();
    apu.write(NR42, 0xF0);
    apu.write(NR43, if width7 { 0x08 } else { 0x00 }); // shift 0, divisor 0: 8 cycles a beat
    apu.write(NR44, 0x80);
    run(&mut apu, 200); // past the strike's delay
    let mut seq = Vec::new();
    for _ in 0..beats {
        run(&mut apu, 8);
        seq.push(apu.channel(Channel::Noise).level);
    }
    seq
}

#[test]
fn a_noise_strike_is_silent_for_its_first_fifteen_beats() {
    // Beats of 8 cycles: the register starts at zero, which is silence,
    // until the 15th clock shifts a one down to bit 0. A strike waits up to
    // 12 cycles for the divider's alignment, the counter's first edge comes
    // 12 later, and the output sees the register 116 cycles late.
    let mut apu = fresh();
    apu.write(NR42, 0xF0);
    apu.write(NR43, 0x00);
    apu.write(NR44, 0x80);
    let mut first = None;
    for t in 0..600 {
        run(&mut apu, 1);
        if first.is_none() && apu.channel(Channel::Noise).level != 0 {
            first = Some(t);
        }
    }
    let first = first.expect("it sounds");
    assert!(
        (14 * 8..=14 * 8 + 160).contains(&first),
        "sounds at cycle {first}"
    );
}

#[test]
fn the_short_noise_repeats_every_127_beats() {
    let seq = noise_seq(true, 127 * 2 + 40);
    for i in 40..40 + 127 {
        assert_eq!(seq[i], seq[i + 127], "beat {i}");
    }
    assert!(seq.iter().any(|&l| l != 0));
    assert!((40..40 + 127).any(|i| seq[i] != seq[i + 1]), "not constant");
}

#[test]
fn the_long_noise_does_not_repeat_within_127_beats() {
    let seq = noise_seq(false, 127 * 2 + 60);
    assert!((40..40 + 127).any(|i| seq[i] != seq[i + 127]));
}

#[test]
fn a_larger_shift_is_a_slower_noise() {
    let beats = |nr43: u8| {
        let mut apu = fresh();
        apu.write(NR42, 0xF0);
        apu.write(NR43, nr43);
        apu.write(NR44, 0x80);
        let mut last = 0;
        let mut edges = 0;
        for _ in 0..20_000 {
            run(&mut apu, 1);
            let l = apu.channel(Channel::Noise).level;
            edges += u32::from(l != last);
            last = l;
        }
        edges
    };
    assert!(beats(0x00) > beats(0x30) * 4);
}
