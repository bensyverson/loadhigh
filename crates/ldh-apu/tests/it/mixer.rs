//! NR50 to NR52 and the mix: the handoff state, power, panning, master
//! volume and the sample stream's shape. The output stage is band-limited and
//! delays what it plays by 32 samples, so levels are read once it has
//! settled.

use ldh_apu::{Apu, Channel, FRAME_CYCLES};

use crate::support::*;

/// One DAC step of a channel at master volume 1, in 16-bit output units.
const STEP_UNITS: i32 = 34;
/// Cycles that settle the filter: its 64-sample width and the DAC's ramp.
const SETTLE: u32 = 128 * 100;

fn samples(apu: &mut Apu, cycles: u32) -> Vec<i16> {
    let mut out = Vec::new();
    apu.run(cycles, &mut out);
    out
}

/// The left and right levels once everything written so far has settled.
fn settled(apu: &mut Apu) -> (i32, i32) {
    let out = samples(apu, SETTLE);
    let n = out.len();
    (i32::from(out[n - 2]), i32::from(out[n - 1]))
}

#[test]
fn a_model_starts_in_the_boot_handoff_state_with_pulse_one_on_but_silent() {
    let mut apu = Apu::new(config(0));
    assert!(on(&apu, Channel::Pulse1), "NR52 reads $F1 at the handoff");
    assert!(state(&apu, Channel::Pulse1).dac);
    assert!(!state(&apu, Channel::Pulse2).dac);
    assert_eq!(settled(&mut apu), (0, 0), "NR50 and NR51 are clear");
    apu.write(NR50, 0x77);
    apu.write(NR51, 0xF3);
    // Master volume 8, pulse one's DAC at digital 0 (+15 steps), the other DACs off.
    assert_eq!(
        settled(&mut apu),
        (15 * 8 * STEP_UNITS, 15 * 8 * STEP_UNITS)
    );
}

#[test]
fn a_dac_on_at_digital_zero_is_full_scale_on_the_side_it_is_panned_to() {
    let mut apu = fresh();
    apu.write(NR50, 0x77);
    apu.write(NR22, 0x08); // DAC on, silent
    apu.write(NR51, 0x20); // pulse two, left
    assert_eq!(settled(&mut apu), (15 * 8 * STEP_UNITS, 0));
}

#[test]
fn panning_picks_the_side_for_each_channel() {
    let mut apu = fresh();
    apu.write(NR50, 0x77);
    apu.write(NR12, 0x08);
    apu.write(NR22, 0x08);
    let one = 15 * 8 * STEP_UNITS;
    apu.write(NR51, 0x12); // pulse one right, pulse two left
    assert_eq!(settled(&mut apu), (one, one));
    apu.write(NR51, 0x10);
    assert_eq!(settled(&mut apu), (one, 0));
    apu.write(NR51, 0x00);
    assert_eq!(settled(&mut apu), (0, 0));
}

#[test]
fn the_master_volume_scales_each_side_by_one_more_than_its_field() {
    let mut apu = fresh();
    apu.write(NR12, 0x08);
    apu.write(NR51, 0x11);
    apu.write(NR50, 0x32); // left 3 -> x4, right 2 -> x3
    assert_eq!(
        settled(&mut apu),
        (15 * 4 * STEP_UNITS, 15 * 3 * STEP_UNITS)
    );
}

#[test]
fn the_vin_bits_of_nr50_do_nothing() {
    let mut apu = fresh();
    apu.write(NR12, 0x08);
    apu.write(NR51, 0x11);
    apu.write(NR50, 0xFF);
    assert_eq!(settled(&mut apu).0, 15 * 8 * STEP_UNITS);
}

#[test]
fn a_sounding_note_plays_both_dac_extremes() {
    let mut apu = fresh();
    apu.write(NR50, 0x00); // x1 each side
    apu.write(NR51, 0x11);
    apu.write(NR12, 0xF0);
    apu.write(NR11, 0xC0); // 75%: six steps high
    apu.write(NR13, 0x00);
    apu.write(NR14, 0x86); // period 1536: a duty step is 2,048 cycles
    let out = samples(&mut apu, 128 * 600);
    let at = |v: i32| {
        out.iter()
            .step_by(2)
            .filter(|&&s| i32::from(s) == v)
            .count()
    };
    // The long plateau settles exactly; the short one is cut off by the
    // filter's 64-sample width but still reaches most of the way.
    assert!(at(-15 * STEP_UNITS) > 100, "digital 15 plateaus");
    let top = out.iter().step_by(2).map(|&s| i32::from(s)).max().unwrap();
    assert!(top > 15 * STEP_UNITS * 9 / 10, "digital 0 peaks at {top}");
}

#[test]
fn nr52_bit_7_off_silences_everything_and_clears_the_registers() {
    let mut apu = fresh();
    apu.write(NR50, 0x77);
    apu.write(NR51, 0xFF);
    apu.write(NR12, 0xF0);
    apu.write(NR14, 0x80);
    assert!(on(&apu, Channel::Pulse1));
    apu.write(NR52, 0x00);
    assert!(!on(&apu, Channel::Pulse1));
    assert!(!state(&apu, Channel::Pulse1).dac, "NR12 was cleared");
    assert_eq!(settled(&mut apu), (0, 0));
}

#[test]
fn writes_are_ignored_while_the_apu_is_off() {
    let mut apu = fresh();
    apu.write(NR52, 0x00);
    apu.write(NR12, 0xF0);
    apu.write(NR14, 0x80);
    apu.write(NR50, 0x77);
    apu.write(NR52, 0x80);
    assert!(!on(&apu, Channel::Pulse1));
    assert!(!state(&apu, Channel::Pulse1).dac);
    assert_eq!(settled(&mut apu), (0, 0));
}

#[test]
fn nr52_reports_power_and_the_channels_on() {
    let mut apu = fresh();
    assert_eq!(apu.nr52(), 0xF0);
    apu.write(NR22, 0xF0);
    apu.write(NR24, 0x80);
    assert_eq!(apu.nr52(), 0xF2);
    apu.write(NR52, 0x00);
    assert_eq!(apu.nr52(), 0x70);
}

#[test]
fn the_sample_count_follows_the_rate_with_no_drift() {
    for rate in [32_768, 44_100, 48_000] {
        let mut apu = Apu::new(ldh_apu::Config {
            sample_rate: rate,
            sequencer_phase: 0,
            write_offset: 0,
        });
        let mut out = Vec::new();
        for _ in 0..60 {
            apu.run(FRAME_CYCLES, &mut out);
        }
        let want = u64::from(FRAME_CYCLES) * 60 * u64::from(rate) / 4_194_304;
        assert_eq!(out.len() as u64 / 2, want, "rate {rate}");
    }
}

#[test]
fn a_frame_lands_its_writes_at_the_configured_cycle() {
    let make = || {
        Apu::new(ldh_apu::Config {
            sample_rate: 32_768,
            sequencer_phase: 100,
            write_offset: 5_000,
        })
    };
    let writes = [(NR50, 0x77), (NR51, 0xFF), (NR22, 0xF0), (NR24, 0x87)];
    let mut by_frame = make();
    let mut a = Vec::new();
    by_frame.frame(&writes, &mut a);
    by_frame.frame(&[], &mut a);
    let mut by_hand = make();
    let mut b = Vec::new();
    by_hand.run(5_000, &mut b);
    for (addr, v) in writes {
        by_hand.write(addr, v);
    }
    by_hand.run(FRAME_CYCLES - 5_000, &mut b);
    by_hand.run(FRAME_CYCLES, &mut b);
    assert_eq!(a, b);
    assert!(a.iter().any(|&s| s != 0));
}

#[test]
fn a_frame_with_no_writes_just_plays_on() {
    let mut apu = Apu::new(config(0));
    let mut out = Vec::new();
    apu.frame(&[], &mut out);
    assert_eq!(out.len() as u32 / 2, FRAME_CYCLES / 128);
}
