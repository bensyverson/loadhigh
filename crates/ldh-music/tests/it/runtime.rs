//! The `music` statements' half (`crates/ldh-gb/src/music.rs`): what a frame
//! writes for play, pause, rewind and stop, worked out from the ROM's
//! runtime (`MusicPublish`, `MusicStart`, `MusicTake`, `MusicTick`,
//! `MusicSilence`). The frozen scenarios hold the same against a live ROM.

use ldh_music::{Runtime, State, Write, silence};

use crate::support::{Builder, note};

/// Every voice's silence: the envelope to 8 and a restart, the wave's level
/// to 0.
const SILENT: [Write; 7] = [
    (0xFF12, 0x08),
    (0xFF14, 0x80),
    (0xFF17, 0x08),
    (0xFF19, 0x80),
    (0xFF1C, 0x00),
    (0xFF21, 0x08),
    (0xFF23, 0x80),
];

/// Pulse one's first note on the song `songs()` builds.
const FIRST_NOTE: [Write; 5] = [
    (0xFF10, 0x08),
    (0xFF11, 0x80),
    (0xFF12, 0xF0),
    (0xFF13, 0x2C),
    (0xFF14, 0x80),
];

fn songs() -> Vec<ldh_music::Song> {
    let b = Builder::new().at(0, 0, note(0, 1));
    vec![b.song(), b.song()]
}

/// A tick that ran `statements`, then its frame.
fn tick(rt: &mut Runtime, mask: u8, statements: impl FnOnce(&mut Runtime)) -> Vec<Write> {
    statements(rt);
    rt.end_tick(mask);
    rt.frame().unwrap()
}

#[test]
fn nothing_is_written_before_a_song_plays() {
    let mut rt = Runtime::new(songs());
    assert!(tick(&mut rt, 0, |_| {}).is_empty());
    assert_eq!(rt.current(), (0, State::Stopped));
}

#[test]
fn play_starts_the_song_in_the_frame_of_the_tick_that_ran_it() {
    let mut rt = Runtime::new(songs());
    assert_eq!(tick(&mut rt, 0, |rt| rt.play(1)), FIRST_NOTE);
    assert_eq!(rt.current(), (1, State::Playing));
}

#[test]
fn stop_silences_every_voice_the_scene_leaves_to_the_song() {
    let mut rt = Runtime::new(songs());
    tick(&mut rt, 0, |rt| rt.play(1));
    assert_eq!(tick(&mut rt, 0, Runtime::stop), SILENT);
    assert!(tick(&mut rt, 0, |_| {}).is_empty(), "and then nothing");
    assert_eq!(rt.current(), (0, State::Stopped));
}

#[test]
fn a_voice_the_scene_owns_is_not_silenced() {
    // Pulse two and the wave (bits 1 and 2) are the scene's.
    let mut rt = Runtime::new(songs());
    tick(&mut rt, 0b0110, |rt| rt.play(1));
    let w = tick(&mut rt, 0b0110, Runtime::stop);
    assert_eq!(
        w,
        [
            (0xFF12, 0x08),
            (0xFF14, 0x80),
            (0xFF21, 0x08),
            (0xFF23, 0x80)
        ]
    );
    assert_eq!(silence(0b0110), w);
}

#[test]
fn replacing_a_song_silences_the_old_one_then_starts_the_new() {
    let mut rt = Runtime::new(songs());
    tick(&mut rt, 0, |rt| rt.play(1));
    let w = tick(&mut rt, 0, |rt| rt.play(2));
    assert_eq!(&w[..7], SILENT);
    assert_eq!(&w[7..], FIRST_NOTE);
}

#[test]
fn playing_the_current_song_again_continues_it() {
    let mut rt = Runtime::new(songs());
    tick(&mut rt, 0, |rt| rt.play(1));
    // The next row starts after six ticks; playing it again changes nothing.
    for _ in 1..5 {
        assert!(tick(&mut rt, 0, |rt| rt.play(1)).is_empty());
    }
}

#[test]
fn rewind_restarts_the_current_song_with_a_silence_first() {
    let mut rt = Runtime::new(songs());
    tick(&mut rt, 0, |rt| rt.play(1));
    tick(&mut rt, 0, |_| {});
    let w = tick(&mut rt, 0, Runtime::rewind);
    assert_eq!(&w[..7], SILENT);
    assert_eq!(&w[7..], FIRST_NOTE);
}

#[test]
fn a_rewind_then_a_play_of_the_same_song_in_one_tick_still_restarts() {
    let mut rt = Runtime::new(songs());
    tick(&mut rt, 0, |rt| rt.play(1));
    tick(&mut rt, 0, |_| {});
    let w = tick(&mut rt, 0, |rt| {
        rt.rewind();
        rt.play(1);
    });
    assert_eq!(&w[..7], SILENT);
    assert_eq!(&w[7..], FIRST_NOTE);
}

#[test]
fn a_stop_then_a_play_in_one_tick_restarts_the_song_the_trace_cannot_show() {
    let mut rt = Runtime::new(songs());
    tick(&mut rt, 0, |rt| rt.play(1));
    tick(&mut rt, 0, |_| {});
    let w = tick(&mut rt, 0, |rt| {
        rt.stop();
        rt.play(1);
    });
    assert_eq!(&w[..7], SILENT);
    assert_eq!(&w[7..], FIRST_NOTE);
    assert_eq!(rt.current(), (1, State::Playing));
}

#[test]
fn pause_writes_nothing_and_play_picks_up_where_it_stopped() {
    let mut rt = Runtime::new(songs());
    tick(&mut rt, 0, |rt| rt.play(1));
    tick(&mut rt, 0, |_| {});
    for _ in 0..10 {
        assert!(tick(&mut rt, 0, |rt| rt.pause()).is_empty());
    }
    assert_eq!(rt.current(), (1, State::Paused));
    // Two ticks played so far; four more finish the row, and the next row
    // has no note, so the song stays quiet but does not restart.
    assert!(tick(&mut rt, 0, |rt| rt.play(1)).is_empty());
    assert_eq!(rt.current(), (1, State::Playing));
}

#[test]
fn statements_with_no_song_do_nothing() {
    let mut rt = Runtime::new(songs());
    assert!(
        tick(&mut rt, 0, |rt| {
            rt.pause();
            rt.rewind();
            rt.stop();
        })
        .is_empty()
    );
    assert_eq!(rt.current(), (0, State::Stopped));
    // A zero handle, or one the runtime does not hold, plays nothing.
    assert!(
        tick(&mut rt, 0, |rt| {
            rt.play(0);
            rt.play(9);
        })
        .is_empty()
    );
    assert_eq!(rt.current(), (0, State::Stopped));
}

#[test]
fn what_the_program_wrote_before_the_song_started_is_what_the_driver_reads_back() {
    // The wave channel restores NR51 as it found it: the program's pan.
    let mut b = Builder::new().at(2, 0, note(0, 1));
    b.wave = vec![crate::support::Instrument {
        bytes: [0, 0x20, 0, 0, 0, 0x80],
        subpattern: None,
    }];
    b.waves = vec![[0; 16]];
    let mut rt = Runtime::new(vec![b.song()]);
    rt.observe(0xFF25, 0x5A);
    let w = tick(&mut rt, 0, |rt| rt.play(1));
    let nr51: Vec<u8> = w
        .iter()
        .filter(|(a, _)| *a == 0xFF25)
        .map(|(_, v)| *v)
        .collect();
    assert_eq!(nr51, [0x1A, 0x5A, 0x1A, 0x5A]);
}
