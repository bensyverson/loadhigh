//! Each channel's own writes, the mute mask and subpatterns, worked out from
//! hUGEDriver.asm (`process_chN`, `play_chN_note`, `update_ch3_waveform`,
//! `do_table`).

use ldh_music::{Driver, Write};

use crate::support::{Builder, Instrument, duty, note};

fn run(b: &Builder, mask: u8, ticks: usize) -> Vec<Vec<Write>> {
    let mut d = Driver::new(b.song());
    (0..ticks).map(|_| d.tick(mask).unwrap()).collect()
}

#[test]
fn a_masked_voice_gets_no_driver_writes_and_the_others_still_play() {
    let b = Builder::new().at(0, 0, note(0, 1)).at(1, 0, note(0, 1));
    let both = &run(&b, 0, 1)[0];
    assert_eq!(both.len(), 9, "five for pulse one, four for pulse two");
    let only_two = &run(&b, 0b01, 1)[0];
    assert_eq!(
        only_two,
        &[
            (0xFF16, 0x80),
            (0xFF17, 0xF0),
            (0xFF18, 0x2C),
            (0xFF19, 0x80)
        ]
    );
    let only_one = &run(&b, 0b10, 1)[0];
    assert_eq!(&both[..5], only_one.as_slice());
    assert!(run(&b, 0b11, 1)[0].is_empty());
}

#[test]
fn the_second_pulse_has_no_sweep_register() {
    let b = Builder::new().at(1, 0, note(1, 1));
    // NR21, NR22, then the period 156 = 0x9C with the trigger.
    assert_eq!(
        run(&b, 0, 1)[0],
        [
            (0xFF16, 0x80),
            (0xFF17, 0xF0),
            (0xFF18, 0x9C),
            (0xFF19, 0x80)
        ]
    );
}

#[test]
fn the_noise_channel_writes_its_envelope_length_polynomial_and_start() {
    let mut b = Builder::new().at(3, 0, note(36, 1));
    b.noise = vec![Instrument {
        bytes: [0xF0, 0, 0, 0x00, 0, 0],
        subpattern: None,
    }];
    // Note 36 is polynomial byte 0x57 (get_note_poly); the instrument's mask
    // has no length-enable bit, so the start register is just the trigger.
    assert_eq!(
        run(&b, 0, 1)[0],
        [
            (0xFF21, 0xF0),
            (0xFF20, 0x00),
            (0xFF22, 0x57),
            (0xFF23, 0x80)
        ]
    );
}

#[test]
fn a_seven_bit_noise_instrument_adds_the_step_width_to_the_polynomial() {
    let mut b = Builder::new().at(3, 0, note(36, 1));
    b.noise = vec![Instrument {
        bytes: [0xF0, 0, 0, 0x80 | 0x40 | 4, 0, 0],
        subpattern: None,
    }];
    // Bit 7 is the step width (adds 8 to NR43), bit 6 length enable (NR44 bit
    // 6), the low bits the length.
    assert_eq!(
        run(&b, 0, 1)[0],
        [
            (0xFF21, 0xF0),
            (0xFF20, 0x04),
            (0xFF22, 0x5F),
            (0xFF23, 0xC0)
        ]
    );
}

fn wave_song() -> Builder {
    let mut b = Builder::new().at(2, 0, note(0, 1));
    b.wave = vec![Instrument {
        bytes: [0x00, 0x20, 0, 0, 0, 0x80],
        subpattern: None,
    }];
    b.waves = vec![core::array::from_fn(|i| i as u8 + 1)];
    b
}

#[test]
fn the_wave_channel_loads_its_wave_with_its_panning_off_then_plays() {
    let w = &run(&wave_song(), 0, 1)[0];
    let mut want: Vec<Write> = vec![(0xFF1B, 0x00), (0xFF1C, 0x20)];
    // update_ch3_waveform: NR51 without the wave's two bits, the channel off,
    // the 16 bytes, the channel on, NR51 back.
    want.push((0xFF25, 0xBB));
    want.push((0xFF1A, 0x00));
    want.extend((0..16).map(|i| (0xFF30 + i, i as u8 + 1)));
    want.push((0xFF1A, 0x80));
    want.push((0xFF25, 0xFF));
    // play_ch3_note: killed and re-enabled around the trigger, panning off.
    want.extend([
        (0xFF25, 0xBB),
        (0xFF1A, 0x00),
        (0xFF1A, 0xFF),
        (0xFF1D, 0x2C),
        (0xFF1E, 0x80),
        (0xFF25, 0xFF),
    ]);
    assert_eq!(w, &want);
}

#[test]
fn the_wave_is_loaded_once_while_it_stays_the_same() {
    let mut b = wave_song().at(2, 1, note(1, 1));
    b.ticks_per_row = 1;
    let w = run(&b, 0, 2);
    assert!(w[0].iter().any(|(a, _)| *a == 0xFF30));
    assert!(w[1].iter().all(|(a, _)| *a != 0xFF30), "{:x?}", w[1]);
    assert_eq!(
        w[1],
        [
            (0xFF1B, 0x00),
            (0xFF1C, 0x20),
            (0xFF25, 0xBB),
            (0xFF1A, 0x00),
            (0xFF1A, 0xFF),
            (0xFF1D, 0x9C),
            (0xFF1E, 0x80),
            (0xFF25, 0xFF)
        ]
    );
}

#[test]
fn the_shadow_nr51_is_what_the_wave_channel_restores() {
    let mut d = Driver::new(wave_song().song());
    d.observe(0xFF25, 0xF3);
    let w = d.tick(0).unwrap();
    let nr51: Vec<u8> = w
        .iter()
        .filter(|(a, _)| *a == 0xFF25)
        .map(|(_, v)| *v)
        .collect();
    assert_eq!(nr51, [0xB3, 0xF3, 0xB3, 0xF3]);
}

#[test]
fn a_subpattern_runs_a_row_a_tick_and_a_jump_sends_it_back() {
    // Row 0 sets the period again (note offset 0, no trigger), row 1 jumps to
    // row 0: so tick 0 plays the note and runs row 0, tick 1 runs row 1, tick
    // 2 row 0 again.
    let mut b = Builder::new().at(0, 0, note(0, 1));
    let mut ins = duty();
    ins.subpattern = Some(0);
    b.duty = vec![ins];
    b.subpatterns = vec![vec![
        (0, note(36, 0)),
        (1, note(super::support::NO_NOTE, 1)),
    ]];
    let w = run(&b, 0, 5);
    let again = vec![(0xFF13, 0x2C), (0xFF14, 0x00)];
    assert_eq!(w[0].len(), 7);
    assert_eq!(&w[0][5..], again.as_slice());
    assert!(w[1].is_empty(), "{:x?}", w[1]);
    assert_eq!(w[2], again);
    assert!(w[3].is_empty());
    assert_eq!(w[4], again);
}

#[test]
fn a_volume_set_before_any_note_reads_the_boot_roms_envelope_registers() {
    // C00 on pulse one keeps NR12's low nibble, which the boot ROM leaves 3
    // (0xF3); on pulse two NR22 is 0. Neither has had a period yet.
    let b = Builder::new()
        .at(0, 0, crate::support::fx(0xC00))
        .at(1, 0, crate::support::fx(0xC0F));
    assert_eq!(
        run(&b, 0, 1)[0],
        [
            (0xFF12, 0x03),
            (0xFF13, 0x00),
            (0xFF14, 0x00),
            (0xFF17, 0xF0),
            (0xFF18, 0x00),
            (0xFF19, 0x00)
        ]
    );
}

#[test]
fn a_tone_portamento_that_would_slide_below_zero_lands_on_its_target() {
    // From note 1 (period 156) toward note 0 (44) by 255 a tick: the 16-bit
    // subtraction borrows out of the high byte, which lands exactly.
    let mut b = Builder::new().at(0, 0, note(1, 1)).at(
        0,
        1,
        crate::support::Cell {
            effect: 0x3FF,
            ..note(0, 0)
        },
    );
    b.ticks_per_row = 6;
    let w = run(&b, 0, 8);
    assert!(w[6].is_empty(), "tick 0 of the row only aims: {:x?}", w[6]);
    assert_eq!(w[7], [(0xFF13, 0x2C), (0xFF14, 0x00)]);
}
