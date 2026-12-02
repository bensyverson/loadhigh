//! Volume envelopes (step 7, every 64 Hz), the DAC and what ends a note.

use ldh_apu::Channel;

use crate::support::*;

/// Step 7 runs at 7 * 8,192 + 8,192 * 8 n from a fresh model... counted from
/// power-on at phase 0: step k runs at (k + 1) * 8,192.
const FIRST_ENV: u32 = 8 * STEP;

fn volume(apu: &ldh_apu::Apu, c: Channel) -> u8 {
    state(apu, c).volume
}

#[test]
fn a_strike_loads_the_envelopes_start_volume() {
    let mut apu = fresh();
    apu.write(NR12, 0xA0);
    apu.write(NR14, 0x80);
    assert_eq!(volume(&apu, Channel::Pulse1), 10);
    assert!(on(&apu, Channel::Pulse1));
}

#[test]
fn a_falling_envelope_steps_down_every_pace_times_64th_second() {
    let mut apu = fresh();
    apu.write(NR12, 0xF1); // 15, down, pace 1
    apu.write(NR14, 0x80);
    run(&mut apu, FIRST_ENV - 1);
    assert_eq!(volume(&apu, Channel::Pulse1), 15);
    run(&mut apu, 1);
    assert_eq!(volume(&apu, Channel::Pulse1), 14);
    run(&mut apu, 8 * STEP);
    assert_eq!(volume(&apu, Channel::Pulse1), 13);
}

#[test]
fn pace_three_steps_every_third_envelope_clock() {
    let mut apu = fresh();
    apu.write(NR22, 0xF3);
    apu.write(NR24, 0x80);
    run(&mut apu, FIRST_ENV + 2 * 8 * STEP - 1);
    assert_eq!(volume(&apu, Channel::Pulse2), 15);
    run(&mut apu, 1);
    assert_eq!(volume(&apu, Channel::Pulse2), 14);
}

#[test]
fn pace_zero_holds_the_volume() {
    let mut apu = fresh();
    apu.write(NR12, 0xF0);
    apu.write(NR14, 0x80);
    run(&mut apu, 40 * STEP);
    assert_eq!(volume(&apu, Channel::Pulse1), 15);
}

#[test]
fn a_rising_envelope_stops_at_15_and_a_falling_one_at_0_still_on() {
    let mut apu = fresh();
    apu.write(NR12, 0xE9); // 14, up, pace 1
    apu.write(NR14, 0x80);
    apu.write(NR22, 0x11); // 1, down, pace 1
    apu.write(NR24, 0x80);
    run(&mut apu, 10 * FIRST_ENV);
    assert_eq!(volume(&apu, Channel::Pulse1), 15);
    assert_eq!(volume(&apu, Channel::Pulse2), 0);
    assert!(on(&apu, Channel::Pulse2), "volume 0 is silent, not ended");
}

#[test]
fn noise_has_the_same_envelope() {
    let mut apu = fresh();
    apu.write(NR42, 0x81);
    apu.write(NR44, 0x80);
    run(&mut apu, FIRST_ENV);
    assert_eq!(volume(&apu, Channel::Noise), 7);
}

#[test]
fn a_strike_with_the_dac_off_does_not_start_the_note() {
    let mut apu = fresh();
    apu.write(NR12, 0x07); // start volume 0 and not rising: DAC off
    apu.write(NR14, 0x80);
    assert!(!on(&apu, Channel::Pulse1));
    assert!(!state(&apu, Channel::Pulse1).dac);
    apu.write(NR12, 0x80);
    apu.write(NR14, 0x80);
    assert!(
        on(&apu, Channel::Pulse1),
        "with the DAC on the same strike sounds"
    );
}

#[test]
fn switching_the_dac_off_ends_the_note() {
    let mut apu = fresh();
    apu.write(NR12, 0xF0);
    apu.write(NR14, 0x80);
    assert!(on(&apu, Channel::Pulse1));
    apu.write(NR12, 0x00);
    assert!(!on(&apu, Channel::Pulse1));
    // Switching it back on does not restart the note.
    apu.write(NR12, 0xF0);
    assert!(!on(&apu, Channel::Pulse1));
}

#[test]
fn a_rising_start_volume_of_zero_keeps_the_dac_on() {
    let mut apu = fresh();
    apu.write(NR12, 0x08);
    assert!(state(&apu, Channel::Pulse1).dac);
}

#[test]
fn rewriting_nrx2_over_a_sounding_note_adds_one_when_its_period_was_zero() {
    // The "zombie" write: period 0 and still updating adds 1.
    let mut apu = fresh();
    apu.write(NR12, 0x50);
    apu.write(NR14, 0x80);
    apu.write(NR12, 0x50);
    assert_eq!(volume(&apu, Channel::Pulse1), 6);
}

#[test]
fn rewriting_nrx2_in_subtract_mode_with_a_period_adds_two() {
    let mut apu = fresh();
    apu.write(NR12, 0x51);
    apu.write(NR14, 0x80);
    apu.write(NR12, 0x51);
    assert_eq!(volume(&apu, Channel::Pulse1), 7);
}

#[test]
fn flipping_the_direction_over_a_sounding_note_makes_it_16_minus_the_volume() {
    let mut apu = fresh();
    apu.write(NR12, 0x51); // 5, down, pace 1
    apu.write(NR14, 0x80);
    apu.write(NR12, 0x59); // flip to up, same pace
    // Period was not 0, mode was subtract: +2 = 7, then the flip: 16 - 7.
    assert_eq!(volume(&apu, Channel::Pulse1), 9);
}
