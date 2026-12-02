//! Leaf eEuS9X: what a host that runs the song driver itself needs from the
//! interpreter each tick, which the trace's `music: {song, state}` cannot
//! show: the `music` statements that ran, in order (a `rewind`, a `music
//! NAME` of the current song, a stop and a play in one tick), with each
//! song's handle numbered as the ROM numbers it (declaration order among the
//! songs, from 1), and the voice mask at the tick's end (the scene's
//! `voices`, and pulse two while an inline tone sounds). Expected values are
//! worked by hand from 04 §7a ▸ Music and the ROM's `MusicPublish`
//! (ldh-gb music.rs), not from a run.

use ldh_interp::{Interp, MusicEvent};

use crate::support::{check, parse_clean};

const PULSE1: u8 = 1;
const PULSE2: u8 = 2;
const WAVE: u8 = 4;
const NOISE: u8 = 8;

/// A sound effect is declared before the songs: it takes no handle.
/// `t` holds `theme` by handle. Scene `A` owns pulse one and the noise,
/// scene `B` the wave; `n` 20 changes from one to the other.
const GAME: &str = "game G { target: dmg, edition: 1 }
use std.sound
sfx blip: tone C4 for 3
song tune
song theme
var n: u8 = 0
var t: song = theme
scene A {
  voices pulse1, noise
  every frame {
    n +%= 1
    if n == 2 { music tune }
    if n == 3 { music pause }
    if n == 4 { music tune }
    if n == 5 { music t }
    if n == 6 { music rewind }
    if n == 7 { music theme }
    if n == 8 { music pause }
    if n == 9 { music rewind }
    if n == 10 { music stop }
    if n == 11 { music rewind }
    if n == 12 { music pause }
    if n == 13 { music theme }
    if n == 14 {
      music stop
      music theme
    }
    if n == 15 { music tune }
    if n == 16 { play blip }
    if n == 20 { goto B }
  }
  loop { yield }
}
scene B {
  voices wave
  every frame { n +%= 1 }
  loop { yield }
}
start A
";

/// The events and mask after each tick.
fn ticks(source: &str, count: usize) -> Vec<(Vec<MusicEvent>, u8)> {
    let files = parse_clean("t.ldh", source);
    let checked = check(&files);
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    assert!(interp.music_events().is_empty(), "before any tick");
    (0..count)
        .map(|_| {
            interp.tick(&[]).unwrap();
            (interp.music_events().to_vec(), interp.voice_mask())
        })
        .collect()
}

use MusicEvent::{Pause, Play, Rewind, Stop};

#[test]
fn each_tick_reports_its_statements_in_order_with_rom_numbered_handles() {
    let got = ticks(GAME, 20);
    let events: Vec<Vec<MusicEvent>> = got.into_iter().map(|(e, _)| e).collect();
    // `n` is bumped first, so tick k runs the statements of `n == k + 1`.
    let want: Vec<Vec<MusicEvent>> = vec![
        vec![],              // n 1
        vec![Play(1)],       // music tune
        vec![Pause],         // pause
        vec![Play(1)],       // tune again while paused: a play, same song
        vec![Play(2)],       // music t: theme, handle 2 though the sfx is asset 0
        vec![Rewind],        // rewind
        vec![Play(2)],       // music theme: the same song as current
        vec![Pause],         // n 8
        vec![Rewind],        // rewind while paused
        vec![Stop],          // n 10
        vec![Rewind],        // rewind with no song: still a statement that ran
        vec![Pause],         // pause with no song
        vec![Play(2)],       // n 13
        vec![Stop, Play(2)], // stop then play in one tick, in that order
        vec![Play(1)],       // n 15
        vec![],              // n 16: play blip is not a music statement
        vec![],
        vec![],
        vec![],
        vec![],
    ];
    assert_eq!(events, want);
}

#[test]
fn the_events_are_the_last_ticks_alone() {
    let got = ticks(GAME, 3);
    assert_eq!(got[1].0, [Play(1)]);
    assert_eq!(got[2].0, [Pause], "tick 1's play is gone");
}

#[test]
fn the_mask_is_the_scenes_voices_and_changes_with_the_scene() {
    let masks: Vec<u8> = ticks(GAME, 22).into_iter().map(|(_, m)| m).collect();
    // Scene A until the tick that runs `goto B` (n 20, tick 19) changes it
    // in phase 5, so that tick's end already has B's mask.
    assert!(masks[..19].iter().all(|&m| m & !PULSE2 == PULSE1 | NOISE));
    assert_eq!(masks[19], WAVE, "the tick that changes scene ends in B");
    assert_eq!(masks[20], WAVE);
    assert_eq!(masks[21], WAVE);
}

#[test]
fn an_inline_tone_holds_pulse_two_while_it_sounds() {
    let masks: Vec<u8> = ticks(GAME, 19).into_iter().map(|(_, m)| m).collect();
    // `play blip` runs in tick 15 (n 16); the three-tick tone strikes as
    // that tick publishes (step 0), steps in ticks 16 and 17, and stops as
    // tick 18 publishes.
    let base = PULSE1 | NOISE;
    assert!(masks[..15].iter().all(|&m| m == base), "{masks:?}");
    assert_eq!(&masks[15..18], [base | PULSE2; 3], "{masks:?}");
    assert_eq!(masks[18], base, "the stop frees pulse two");
}

#[test]
fn a_scene_that_owns_every_voice_and_one_that_owns_none() {
    let all = GAME.replace("voices pulse1, noise", "voices all");
    assert_eq!(ticks(&all, 1)[0].1, PULSE1 | PULSE2 | WAVE | NOISE);
    let none = GAME.replace("  voices pulse1, noise\n", "");
    assert_eq!(ticks(&none, 1)[0].1, 0);
}

#[test]
fn a_handle_holding_no_song_runs_no_statement() {
    let src = "game G { target: dmg, edition: 1 }
song tune
var t: song
var n: u8 = 0
scene S {
  every frame {
    n +%= 1
    music t
    if n == 2 { music tune }
  }
  loop { yield }
}
start S
";
    let got = ticks(src, 3);
    let events: Vec<_> = got.into_iter().map(|(e, _)| e).collect();
    assert_eq!(events, [vec![], vec![Play(1)], vec![]]);
}
