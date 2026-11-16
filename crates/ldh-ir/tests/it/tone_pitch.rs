//! `Tone::pitch_at`: an inline tone's pitch per step, the one definition
//! the interpreter and the lowering share (04 §7a ▸ An inline tone).

use ldh_ir::ast::Tone;

fn tone(from: u8, to: u8, ticks: u8) -> Tone {
    Tone { from, to, ticks }
}

fn pitches(t: Tone) -> Vec<u16> {
    (0..t.ticks).map(|k| t.pitch_at(k)).collect()
}

#[test]
fn a_held_tone_keeps_its_note_at_every_step() {
    assert_eq!(pitches(tone(64, 64, 4)), vec![64 << 8; 4]);
}

#[test]
fn a_rising_slide_reaches_the_end_note_on_its_last_step() {
    assert_eq!(pitches(tone(12, 24, 4)), vec![3072, 4096, 5120, 6144]);
}

#[test]
fn a_falling_slide_reaches_the_end_note_on_its_last_step() {
    assert_eq!(pitches(tone(24, 12, 4)), vec![6144, 5120, 4096, 3072]);
}

#[test]
fn a_step_between_whole_256ths_truncates_toward_the_start_note() {
    assert_eq!(pitches(tone(12, 13, 4)), vec![3072, 3157, 3242, 3328]);
    assert_eq!(pitches(tone(13, 12, 4)), vec![3328, 3243, 3158, 3072]);
}

#[test]
fn a_one_tick_tone_sounds_its_start_note() {
    assert_eq!(pitches(tone(12, 24, 1)), vec![3072]);
}

#[test]
fn a_two_tick_tone_sounds_its_start_then_its_end_note() {
    assert_eq!(pitches(tone(12, 24, 2)), vec![3072, 6144]);
    assert_eq!(pitches(tone(24, 12, 2)), vec![6144, 3072]);
}
