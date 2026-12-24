//! The pulse channels' duty waveform and pulse one's frequency sweep.

use std::collections::BTreeSet;

use ldh_apu::Channel;

use crate::support::*;

fn strike_p1(apu: &mut ldh_apu::Apu, nr10: u8, freq: u16) {
    apu.write(NR10, nr10);
    apu.write(NR12, 0xF0);
    apu.write(NR13, (freq & 0xFF) as u8);
    apu.write(NR14, 0x80 | (freq >> 8) as u8);
}

#[test]
fn a_pulse_alternates_between_zero_and_its_volume() {
    let mut apu = fresh();
    apu.write(NR12, 0xA0);
    apu.write(NR11, 0x80); // 50%
    apu.write(NR13, 0xFF);
    apu.write(NR14, 0x87); // period 2047: one duty step every 4 cycles
    let seen = levels(&mut apu, Channel::Pulse1, 200);
    assert_eq!(seen, BTreeSet::from([0, 10]));
}

#[test]
fn the_duty_decides_how_long_it_is_high() {
    // At period 2047 a duty step is 4 cycles; a duty cycle is 8 steps = 32.
    let high = |duty: u8| {
        let mut apu = fresh();
        apu.write(NR22, 0xF0);
        apu.write(NR21, duty << 6);
        apu.write(NR23, 0xFF);
        apu.write(NR24, 0x87);
        run(&mut apu, 200); // past the strike's delay to the first step
        let mut n = 0;
        for _ in 0..320 {
            run(&mut apu, 1);
            n += u32::from(apu.channel(Channel::Pulse2).level != 0);
        }
        n
    };
    // 10 duty cycles of 32 cycles each.
    assert_eq!(high(0), 40);
    assert_eq!(high(1), 80);
    assert_eq!(high(2), 160);
    assert_eq!(high(3), 240);
}

#[test]
fn a_lower_period_register_is_a_slower_wave() {
    let transitions = |freq: u16| {
        let mut apu = fresh();
        apu.write(NR22, 0xF0);
        apu.write(NR21, 0x80);
        apu.write(NR23, (freq & 0xFF) as u8);
        apu.write(NR24, 0x80 | (freq >> 8) as u8);
        let mut last = 0;
        let mut edges = 0;
        for _ in 0..40_000 {
            run(&mut apu, 1);
            let l = apu.channel(Channel::Pulse2).level;
            edges += u32::from(l != last);
            last = l;
        }
        edges
    };
    // 40,000 cycles at 4 * (2048 - f) a step, 16 steps an octave of edges.
    let fast = transitions(2000);
    let slow = transitions(1000);
    assert!(fast > slow * 8, "{fast} edges at 2000, {slow} at 1000");
}

#[test]
fn an_upward_sweep_that_overflows_ends_the_note() {
    let mut apu = fresh();
    strike_p1(&mut apu, 0x11, 0x400); // pace 1, up, shift 1: 1024 -> 1536 -> 2304
    run(&mut apu, 3 * STEP - 1);
    assert!(on(&apu, Channel::Pulse1));
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x400);
    run(&mut apu, 1); // step 2 is the first sweep clock
    assert!(
        !on(&apu, Channel::Pulse1),
        "the second calculation overflows"
    );
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x600);
}

#[test]
fn nr14_after_a_sweep_recombines_with_the_last_written_nr13() {
    let mut apu = fresh();
    strike_p1(&mut apu, 0x12, 0x60B); // pace 1, up, shift 2: 0x60B -> 0x78D -> overflow
    run(&mut apu, 3 * STEP);
    assert!(!on(&apu, Channel::Pulse1));
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x78D);
    // Writing NR14 without NR13 recombines with the last written NR13 (0x0B).
    apu.write(NR14, 0x80);
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x00B);
}

#[test]
fn sweep_stays_disabled_after_overflow_until_retriggered() {
    let mut apu = fresh();
    strike_p1(&mut apu, 0x11, 0x400); // 0x400 -> 0x600 -> overflow
    run(&mut apu, 3 * STEP);
    assert!(!on(&apu, Channel::Pulse1));
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x600);
    // Switching direction to down without retriggering does not resume sweeping.
    apu.write(NR10, 0x19);
    run(&mut apu, 12 * STEP);
    assert!(!on(&apu, Channel::Pulse1));
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x600);
}

#[test]
fn a_downward_sweep_lowers_the_period_each_clock() {
    let mut apu = fresh();
    strike_p1(&mut apu, 0x19, 0x400); // pace 1, down, shift 1
    run(&mut apu, 3 * STEP);
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x200);
    run(&mut apu, 4 * STEP); // step 6
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x100);
    assert!(on(&apu, Channel::Pulse1));
}

#[test]
fn the_sweep_pace_counts_sweep_clocks() {
    let mut apu = fresh();
    strike_p1(&mut apu, 0x39, 0x400); // pace 3
    run(&mut apu, 3 * STEP); // clock 1 (step 2)
    run(&mut apu, 4 * STEP); // clock 2 (step 6)
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x400);
    run(&mut apu, 4 * STEP); // clock 3 (step 2 again)
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x200);
}

#[test]
fn a_shift_of_zero_changes_nothing() {
    let mut apu = fresh();
    strike_p1(&mut apu, 0x10, 0x100);
    run(&mut apu, 20 * STEP);
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x100);
    assert!(on(&apu, Channel::Pulse1));
}

#[test]
fn a_shift_of_zero_still_checks_for_overflow() {
    // The calculation runs (period + period) though its result is not kept.
    let mut apu = fresh();
    strike_p1(&mut apu, 0x10, 0x400);
    assert!(on(&apu, Channel::Pulse1), "no check at the trigger");
    run(&mut apu, 3 * STEP);
    assert!(!on(&apu, Channel::Pulse1));
    assert_eq!(state(&apu, Channel::Pulse1).frequency, 0x400);
}

#[test]
fn a_trigger_whose_first_sweep_calculation_overflows_never_sounds() {
    let mut apu = fresh();
    strike_p1(&mut apu, 0x11, 0x7FF);
    assert!(!on(&apu, Channel::Pulse1));
    strike_p1(&mut apu, 0x11, 0x3FF); // 1023 + 511 fits
    assert!(on(&apu, Channel::Pulse1));
}

#[test]
fn clearing_negate_after_a_downward_calculation_ends_the_note() {
    let mut apu = fresh();
    strike_p1(&mut apu, 0x19, 0x400);
    run(&mut apu, 3 * STEP); // a negate calculation has run
    assert!(on(&apu, Channel::Pulse1));
    apu.write(NR10, 0x11); // negate cleared
    assert!(!on(&apu, Channel::Pulse1));
}

#[test]
fn pulse_two_has_no_sweep() {
    let mut apu = fresh();
    apu.write(NR22, 0xF0);
    apu.write(NR23, 0x00);
    apu.write(NR24, 0x84);
    run(&mut apu, 20 * STEP);
    assert_eq!(state(&apu, Channel::Pulse2).frequency, 0x400);
}
