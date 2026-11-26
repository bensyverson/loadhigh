//! Leaf Sv57G6: a scene's `voices` on the ROM (04 §7a ▸ Who owns a voice;
//! patterns.md Errata 108 and 109), built, run through gbcli and compared
//! with the interpreter tick by tick, the sound step's register writes
//! included. A scene start stops the voices the new scene owns and the
//! ones the old scene owned; an inline tone's calls are dropped in a scene
//! that owns pulse two, its steps counting on; and the wave voice's
//! samples load with its strike after a `shape`, and heal once it idles
//! after a strike over it (ldh_target::sound::SoundStep).

use ldh_ir::{Input, TraceRecord};

use crate::rv114_probes::{must_agree, ticks};

/// The interpreter's records of `source` for `n` ticks with no input.
fn interpreted(source: &str, n: u32) -> Vec<TraceRecord> {
    let parse = ldh_syntax::check("voices.ldh", source);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let input = Input {
        ticks: n,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    ldh_interp::trace(&checked, &input).expect("the interpreter runs it")
}

/// Every register write the interpreter's sound step made, in order.
fn writes(source: &str, n: u32) -> Vec<(u16, u8)> {
    interpreted(source, n)
        .iter()
        .filter_map(|r| r.sound.clone())
        .flatten()
        .collect()
}

/// A tone played in a scene that owns pulse one sounds on pulse two; the
/// scene changes while it sounds, to one that owns pulse two, so its
/// later tunes and its stop are dropped there, and the new scene strikes
/// and tunes pulse two itself. Each start stops the voices that change
/// hands: pulse one at power-on, both pulses at each change.
const HANDS: &str = r"game Hands { target: dmg, edition: 1 }
use std.sound
sfx blip: tone E6 to A6 for 6
var n: u8 = 0
scene Free {
  voices pulse1
  every frame {
    n +%= 1
    if n == 2 { sound.pulse(.one, sound.Tone(), sound.pitch(36)) }
    if n == 4 { play blip }
    if n == 5 { goto Owner }
    if n == 30 { play blip }
  }
  loop { yield }
}
scene Owner {
  voices pulse2
  every frame {
    n +%= 1
    if n == 12 { sound.pulse(.two, sound.Tone(duty: .quarter), sound.pitch(40)) }
    if n == 14 { sound.tune(.pulse2, sound.pitch(41)) }
    if n == 20 { goto Free }
  }
  loop { yield }
}
start Free
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_voices_change_hands_and_an_owned_voice_drops_a_tone() {
    let all = writes(HANDS, 40);
    // Pulse two's strike from Owner (duty a quarter, NR21 $40), and the
    // tone's own strikes (half duty, $80) at ticks 4 and 30 only.
    let strikes: Vec<u8> = all
        .iter()
        .filter(|w| w.0 == 0xFF16)
        .map(|w| w.1 & 0xC0)
        .collect();
    assert_eq!(strikes, [0x80, 0x40, 0x80], "{all:x?}");
    must_agree("voices-hands", HANDS, &ticks(40));
}

/// The wave voice through every path of the step's account: a shape
/// loaded with a strike while the voice idles, a tune and a volume, a
/// strike over the sounding note (its samples now suspect), a stop that
/// idles it and the heal on the publication after, a note with a length
/// that idles by itself, and a shape loaded with a strike over a
/// sounding note (the DAC off and on around the samples): over a note
/// one publication short of idling by its length (tick 44), and over a
/// note with no length 67 ticks on, which idles never (tick 130); a short
/// note over a sounding one, idle and healed by the next publication,
/// then a load with no DAC off (ticks 60 to 63); and the noise and the
/// master volume beside it. The loads go through std.sound's own `shape`
/// given a constant table (a whole array as an argument, a `for` over a
/// range), and ticks 70 to 88 pan a voice and a side that change each
/// time through std.sound's `pan` (a shift by a computed count; leaf
/// pxkDP6).
const WAVES: &str = r"game Waves { target: dmg, edition: 1 }
use std.sound
let SAW: u8[32] = [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15]
let TRI: u8[32] = [0, 2, 4, 6, 8, 10, 12, 14, 15, 13, 11, 9, 7, 5, 3, 1, 0, 2, 4, 6, 8, 10, 12, 14, 15, 13, 11, 9, 7, 5, 3, 1]
var n: u8 = 0
var vo: sound.Voice = .pulse1
var to: sound.Pan = .left
scene W {
  voices all
  every frame {
    n +%= 1
    if n == 2 { sound.shape(SAW) }
    if n == 3 { sound.wave(.full, sound.pitch(36)) }
    if n == 5 { sound.tune(.wave, sound.pitch(38)) }
    if n == 6 { sound.volume(.half) }
    if n == 8 { sound.wave(.full, sound.pitch(40)) }
    if n == 10 { sound.stop(.wave) }
    if n == 13 { sound.wave(.quarter, sound.pitch(31), 3) }
    if n == 14 { sound.noise(.short, sound.Env(), 40) }
    if n == 20 { sound.wave(.full, sound.pitch(33)) }
    if n == 22 {
      sound.shape(TRI)
      sound.wave(.full, sound.pitch(35))
    }
    if n == 24 { sound.master(5, 3) }
    if n == 26 { sound.shape(SAW) }
    if n == 30 { sound.wave(.half, sound.pitch(30), 1) }
    if n == 34 { sound.stop(.noise) }
    if n == 40 { sound.wave(.full, sound.pitch(37), 20) }
    if n == 44 {
      sound.shape(TRI)
      sound.wave(.full, sound.pitch(38))
    }
    if n == 60 { sound.wave(.full, sound.pitch(39), 3) }
    if n == 63 {
      sound.shape(SAW)
      sound.wave(.full, sound.pitch(36))
    }
    if n >= 70 && n < 90 && n % 2 == 0 {
      sound.pan(vo, to)
      if vo == .pulse1 { vo = .pulse2 } else if vo == .pulse2 { vo = .wave } else if vo == .wave { vo = .noise } else { vo = .pulse1 }
      if to == .left { to = .off } else if to == .off { to = .both } else if to == .both { to = .right } else { to = .left }
    }
    if n == 130 {
      sound.shape(SAW)
      sound.wave(.full, sound.pitch(36))
    }
  }
  loop { yield }
}
start W
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_wave_voice_loads_and_heals_its_samples_as_the_interpreter_does() {
    let all = writes(WAVES, 132);
    let samples = all.iter().filter(|w| (0xFF30..0xFF40).contains(&w.0));
    // Loads with the strikes at ticks 3, 22, 30, 44, 63 and 130 (tick
    // 26's shape waits for 30's, so the voice idling at 27 heals nothing),
    // and the heals at tick 11, the publication after tick 10's stop, and
    // at 61, after 60's short note over a sounding one.
    assert_eq!(samples.count(), 16 * 8, "{all:x?}");
    // The DAC off around the loads over a sounding note: 22, 44 and 130.
    let off = all.iter().filter(|&&w| w == (0xFF1A, 0)).count();
    assert_eq!(off, 3, "{all:x?}");
    // Each of the ten pans publishes the mix.
    let pans = all.iter().filter(|w| w.0 == 0xFF25).count();
    assert!(pans >= 10, "{all:x?}");
    must_agree("voices-waves", WAVES, &ticks(132));
}

/// Scenes that own voices in a program that makes no std.sound call of
/// its own: the scene-start stops still sound, at power-on and at each
/// change, a restart of the same scene included.
const QUIET: &str = r"game Quiet { target: dmg, edition: 1 }
use std.sound
var n: u8 = 0
scene A {
  voices pulse1, noise
  every frame {
    n +%= 1
    if n == 3 { goto B }
    if n == 9 { goto A }
  }
  loop { yield }
}
scene B {
  voices wave
  every frame {
    n +%= 1
    if n == 6 { goto B }
    if n == 7 { goto A }
  }
  loop { yield }
}
start A
";

#[test]
fn the_scene_start_stops_sound_with_no_call_of_the_programs_own() {
    let stops = interpreted(QUIET, 14)
        .iter()
        .filter(|r| r.sound.is_some())
        .count();
    assert!(stops >= 4, "power-on and each scene start: {stops}");
    must_agree("voices-quiet", QUIET, &ticks(14));
}
