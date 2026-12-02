//! Length counters: clocked on sequencer steps 0, 2, 4 and 6, with the DMG's
//! extra clock when length is enabled in the first half of a length period.

use ldh_apu::Channel;

use crate::support::*;

/// A pulse one note, DAC on, length register `len` (counter 64 - len).
fn strike(apu: &mut ldh_apu::Apu, len: u8, nr14: u8) {
    apu.write(NR12, 0xF0);
    apu.write(NR11, len);
    apu.write(NR13, 0xFF);
    apu.write(NR14, nr14);
}

#[test]
fn a_note_with_length_one_ends_on_the_first_length_clock() {
    let mut apu = fresh();
    strike(&mut apu, 63, 0xC7);
    assert!(on(&apu, Channel::Pulse1));
    run(&mut apu, STEP - 1);
    assert!(on(&apu, Channel::Pulse1), "step 0 is one cycle away");
    run(&mut apu, 1);
    assert!(!on(&apu, Channel::Pulse1), "step 0 clocks length");
}

#[test]
fn length_is_not_clocked_on_odd_steps() {
    let mut apu = fresh();
    strike(&mut apu, 62, 0xC7); // counter 2
    run(&mut apu, STEP); // step 0: counter 1
    run(&mut apu, STEP); // step 1: no clock
    assert!(on(&apu, Channel::Pulse1));
    run(&mut apu, STEP); // step 2: counter 0
    assert!(!on(&apu, Channel::Pulse1));
}

#[test]
fn without_the_length_enable_the_note_rings_on() {
    let mut apu = fresh();
    strike(&mut apu, 63, 0x87);
    run(&mut apu, 20 * STEP);
    assert!(on(&apu, Channel::Pulse1));
}

#[test]
fn a_length_register_of_zero_is_a_full_64_clocks() {
    let mut apu = fresh();
    strike(&mut apu, 0, 0xC7);
    // Length clocks at steps 0, 2, 4, 6: the 64th is at 8,192 + 63 * 16,384.
    let last = STEP + 63 * 2 * STEP;
    run(&mut apu, last - 1);
    assert!(on(&apu, Channel::Pulse1));
    run(&mut apu, 1);
    assert!(!on(&apu, Channel::Pulse1));
}

#[test]
fn enabling_length_before_an_odd_step_clocks_it_at_once() {
    // Phase 8,192 puts the next step at 1, which does not clock length: the
    // DMG clocks it on the write that enables length.
    let mut apu = fresh_at(0);
    run(&mut apu, STEP); // step 0 has run; the next is 1
    strike(&mut apu, 63, 0x87); // counter 1, no length enable
    assert!(on(&apu, Channel::Pulse1));
    apu.write(NR14, 0x47); // enable, no trigger
    assert!(!on(&apu, Channel::Pulse1), "the extra clock ended it");
}

#[test]
fn enabling_length_before_an_even_step_does_not() {
    let mut apu = fresh();
    strike(&mut apu, 63, 0x87);
    apu.write(NR14, 0x47);
    assert!(on(&apu, Channel::Pulse1), "step 0 is next: no extra clock");
    run(&mut apu, STEP);
    assert!(!on(&apu, Channel::Pulse1));
}

#[test]
fn a_trigger_on_an_empty_counter_with_length_on_before_an_odd_step_gets_63() {
    let mut apu = fresh();
    run(&mut apu, STEP); // next step 1
    strike(&mut apu, 0, 0xC7);
    // The counter reloads to 64, then the extra clock makes 63: the 63rd
    // clock is step 126, which runs 126 steps after this one.
    run(&mut apu, 126 * STEP - 1);
    assert!(on(&apu, Channel::Pulse1));
    run(&mut apu, 1);
    assert!(!on(&apu, Channel::Pulse1));
}

#[test]
fn the_length_half_of_nrx1_is_writable_while_the_apu_is_off_on_a_dmg() {
    let mut apu = fresh();
    apu.write(NR52, 0x00);
    apu.write(NR11, 63); // counter 1, taken although off
    apu.write(NR52, 0x80);
    apu.write(NR12, 0xF0);
    apu.write(NR14, 0xC7); // trigger, length on: the counter is still 1
    assert!(on(&apu, Channel::Pulse1));
    run(&mut apu, STEP);
    assert!(!on(&apu, Channel::Pulse1));
}

#[test]
fn the_other_channels_have_lengths_too() {
    let mut apu = fresh();
    apu.write(NR22, 0xF0);
    apu.write(NR21, 63);
    apu.write(NR24, 0xC7);
    apu.write(NR42, 0xF0);
    apu.write(NR41, 63);
    apu.write(NR44, 0xC0);
    apu.write(NR30, 0x80);
    apu.write(NR31, 255); // wave counter 256 - 255 = 1
    apu.write(NR34, 0xC7);
    for c in [Channel::Pulse2, Channel::Wave, Channel::Noise] {
        assert!(on(&apu, c), "{c:?}");
    }
    run(&mut apu, STEP);
    for c in [Channel::Pulse2, Channel::Wave, Channel::Noise] {
        assert!(!on(&apu, c), "{c:?}");
    }
}

#[test]
fn the_wave_length_counts_256() {
    let mut apu = fresh();
    apu.write(NR30, 0x80);
    apu.write(NR31, 0);
    apu.write(NR34, 0xC7);
    let last = STEP + 255 * 2 * STEP;
    run(&mut apu, last - 1);
    assert!(on(&apu, Channel::Wave));
    run(&mut apu, 1);
    assert!(!on(&apu, Channel::Wave));
}
