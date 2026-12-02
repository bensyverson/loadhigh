//! The sound service on the interpreter (leaf wTXM7d; 04 §7a; 05-kernel-
//! sequencer.md ▸ The module): a scene's `voices`, std.sound run as the
//! LoadHigh it is, and each tick's `sound` writes, the sound step's model
//! (ldh_target::sound) applied to the marks the tick publishes. Expected
//! values are worked by hand from std/sound.ldh's arithmetic and 05's
//! write list (the periods from its `PERIODS` table), not from a run.

use ldh_interp::{DebugCheck, RunError};
use ldh_ir::TraceRecord;
use ldh_ir::ast::Voice;

use crate::support::{input, parse_clean, run};

const GAME: &str = "game G { target: dmg, edition: 1 }\nuse std.sound\n";

fn records(body: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let src = format!("{GAME}{body}");
    let files = parse_clean("t.ldh", &src);
    run(&files, &input(ticks, &[]))
}

/// Each tick's `sound` writes.
fn writes(body: &str, ticks: u32) -> Vec<Option<Vec<(u16, u8)>>> {
    records(body, ticks)
        .unwrap()
        .into_iter()
        .map(|r| r.sound)
        .collect()
}

/// Strikes every voice in tick 0, tunes each in tick 1 and stops each in
/// tick 2. Pulse one C4: period PERIODS[24] = 1547 ($60B), duty half, env
/// $F3; pulse two C5: PERIODS[36] = 1798 ($706); the wave C3 an octave
/// below a pulse's, PERIODS[24]; the noise rate 40: poly $37.
const EACH_VOICE: &str = "scene Room {
  voices all
  sound.pulse(.one, sound.Tone(env: sound.Env(level: 15, way: .down, pace: 3)), sound.pitch(36))
  sound.pulse(.two, sound.Tone(), sound.pitch(48))
  sound.wave(.full, sound.pitch(24))
  sound.noise(.long, sound.Env(level: 12, way: .down, pace: 2), 40)
  wait 1
  sound.tune(.pulse1, sound.pitch(38))
  sound.tune(.pulse2, sound.pitch(50))
  sound.tune(.wave, sound.pitch(26))
  sound.tune(.noise, sound.pitch(26))
  wait 1
  sound.stop(.pulse1)
  sound.stop(.pulse2)
  sound.stop(.wave)
  sound.stop(.noise)
  wait 5
}
start Room
";

#[test]
fn a_program_strikes_tunes_and_stops_each_voice_tick_by_tick() {
    let w = writes(EACH_VOICE, 4);
    // Tick 0: the scene start's stops are overridden by the strikes (the
    // last strike or stop on a voice wins, 04 §7a).
    let strikes = vec![
        (0xFF10, 0x00),
        (0xFF11, 0x80),
        (0xFF12, 0xF3),
        (0xFF13, 0x0B),
        (0xFF14, 0x86),
        (0xFF16, 0x80),
        (0xFF17, 0xF0),
        (0xFF18, 0x06),
        (0xFF19, 0x87),
        (0xFF1A, 0x80),
        (0xFF1B, 0x00),
        (0xFF1C, 0x20),
        (0xFF1D, 0x0B),
        (0xFF1E, 0x86),
        (0xFF20, 0x00),
        (0xFF21, 0xC2),
        (0xFF22, 0x37),
        (0xFF23, 0x80),
    ];
    // Tick 1: pulse one D4, PERIODS[26] = 1602 ($642), its sweep first;
    // pulse two D5, PERIODS[38] = 1825 ($721); the wave D3, its volume
    // first; the noise has no pitch, so no mark.
    let tunes = vec![
        (0xFF10, 0x00),
        (0xFF13, 0x42),
        (0xFF14, 0x06),
        (0xFF18, 0x21),
        (0xFF19, 0x07),
        (0xFF1C, 0x20),
        (0xFF1D, 0x42),
        (0xFF1E, 0x06),
    ];
    // The wave's stop is the length stop (05 Revision 47, question 477
    // (a)): its volume to 0, NR31 $FF, then NR34 the image's $06 with the
    // length bit and no start bit. This read the volume write alone.
    let stops = vec![
        (0xFF12, 0x08),
        (0xFF14, 0x80),
        (0xFF17, 0x08),
        (0xFF19, 0x80),
        (0xFF1C, 0x00),
        (0xFF1B, 0xFF),
        (0xFF1E, 0x46),
        (0xFF21, 0x08),
        (0xFF23, 0x80),
    ];
    assert_eq!(w, [Some(strikes), Some(tunes), Some(stops), None]);
}

/// Publication moves the marks and `fresh` to the hardware layer's latch
/// and clears them in the image (05 ▸ The module): `sound.fresh` is traced as a
/// var (an array, `pending`, is not traced by this run, whose shape asks
/// for no arrays), and a tick after one that
/// wrote writes nothing again.
#[test]
fn a_tick_that_publishes_clears_the_marks_and_fresh() {
    let body = "scene Room {\n  voices all\n  wait 1\n  sound.master(1, 2)\n  sound.stop(.pulse2)\n  wait 5\n}\nstart Room\n";
    let r = records(body, 3).unwrap();
    let fresh: Vec<_> = r
        .iter()
        .map(|rec| rec.vars.get("sound.fresh").copied())
        .collect();
    assert_eq!(fresh, [Some(0); 3]);
    assert_eq!(
        r[1].sound,
        Some(vec![
            (0xFF17, 0x08),
            (0xFF19, 0x80),
            (0xFF24, 0x12),
            (0xFF25, 0xFF)
        ])
    );
    assert_eq!(r[2].sound, None);
}

#[test]
fn a_scene_start_stops_every_voice_the_scene_owns() {
    let w = writes(
        "scene Room {\n  voices pulse2, noise\n  wait 5\n}\nstart Room\n",
        2,
    );
    assert_eq!(
        w,
        [
            Some(vec![
                (0xFF17, 0x08),
                (0xFF19, 0x80),
                (0xFF21, 0x08),
                (0xFF23, 0x80)
            ]),
            None
        ]
    );
}

/// A `goto` stops what the new scene owns and what the old one owned and
/// the new one does not, in the `goto`'s tick, where phase 5 starts the
/// new scene (04 §7a ▸ At a scene's start). The wave's stop is the length
/// stop since 05 Revision 47 (question 477 (a)), NR34 the image's $00
/// with the length bit; this read the volume write alone.
#[test]
fn a_goto_stops_the_old_scenes_voices_and_the_new_ones() {
    let w = writes(
        "scene A {\n  voices pulse1\n  wait 1\n  goto B\n}\nscene B {\n  voices wave\n  wait 5\n}\nstart A\n",
        3,
    );
    assert_eq!(
        w,
        [
            Some(vec![(0xFF12, 0x08), (0xFF14, 0x80)]),
            Some(vec![
                (0xFF12, 0x08),
                (0xFF14, 0x80),
                (0xFF1C, 0x00),
                (0xFF1B, 0xFF),
                (0xFF1E, 0x40)
            ]),
            None
        ]
    );
}

#[test]
fn a_seamless_goto_leaves_a_voice_both_scenes_own_sounding() {
    let w = writes(
        "scene A {\n  voices pulse1, noise\n  wait 1\n  goto B seamless\n}\nscene B {\n  voices noise\n  wait 5\n}\nstart A\n",
        3,
    );
    assert_eq!(w[1], Some(vec![(0xFF12, 0x08), (0xFF14, 0x80)]));
}

/// 05: a wave strike loads a waiting shape; a shape published alone waits
/// for the next strike (question 466 (b)). Since 05 Revision 47 the stop
/// is the length stop (question 477 (a)), and the voice, idle since power-
/// on by the step's account, takes the samples with its DAC left on
/// (question 488): this read NR30 $00 before the samples and $80 after.
/// The second strike is over the sounding note, so the shape is marked
/// possibly damaged, but nothing heals while the note rings.
#[test]
fn a_shape_loads_at_the_waves_next_strike() {
    let body = "let RAMP: u8[32] = [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15]
scene Room {
  voices wave
  sound.shape(RAMP)
  wait 1
  sound.wave(.half, sound.pitch(24))
  wait 1
  sound.wave(.half, sound.pitch(24))
  wait 5
}
start Room
";
    let w = writes(body, 4);
    assert_eq!(
        w[0],
        Some(vec![(0xFF1C, 0x00), (0xFF1B, 0xFF), (0xFF1E, 0x40)])
    );
    let voice = [
        (0xFF1A, 0x80),
        (0xFF1B, 0x00),
        (0xFF1C, 0x40),
        (0xFF1D, 0x0B),
        (0xFF1E, 0x86),
    ];
    let mut load: Vec<_> = (0..16u16).map(|i| (0xFF30 + i, (i as u8) * 0x11)).collect();
    load.extend(voice);
    assert_eq!(w[1], Some(load));
    assert_eq!(w[2], Some(voice.to_vec()));
    assert_eq!(w[3], None);
}

/// 05 Revision 47 (question 455 (d)): a wave strike over the sounding note
/// marks the shape possibly damaged, and at the first tick the voice is
/// idle by the step's account, one after the stop, the step writes the 16
/// samples again with no NR30 write, before the strike that tick.
#[test]
fn a_shape_struck_over_heals_at_the_first_idle_tick() {
    let body = "let RAMP: u8[32] = [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15]
scene Room {
  voices wave
  sound.shape(RAMP)
  sound.wave(.half, sound.pitch(24))
  wait 1
  sound.wave(.half, sound.pitch(24))
  wait 1
  sound.stop(.wave)
  wait 1
  sound.wave(.half, sound.pitch(24))
  wait 5
}
start Room
";
    let w = writes(body, 5);
    let voice = [
        (0xFF1A, 0x80),
        (0xFF1B, 0x00),
        (0xFF1C, 0x40),
        (0xFF1D, 0x0B),
        (0xFF1E, 0x86),
    ];
    let samples: Vec<_> = (0..16u16).map(|i| (0xFF30 + i, (i as u8) * 0x11)).collect();
    let mut heal = samples.clone();
    heal.extend(voice);
    assert_eq!(w[1], Some(voice.to_vec()), "struck over the sounding note");
    assert_eq!(
        w[2],
        Some(vec![(0xFF1C, 0x00), (0xFF1B, 0xFF), (0xFF1E, 0x46)])
    );
    assert_eq!(w[3], Some(heal), "healed, then struck from idle");
    assert_eq!(w[4], None);
}

/// A player wants only the last tick's writes, not a whole record per tick:
/// `Interp::sound_writes` is the record's `sound` field, empty where the
/// record has none.
#[test]
fn the_last_ticks_writes_are_readable_without_building_a_record() {
    let src = format!("{GAME}{EACH_VOICE}");
    let files = parse_clean("t.ldh", &src);
    let checked = crate::support::check(&files);
    let mut interp = ldh_interp::Interp::new(&checked).unwrap();
    assert!(interp.sound_writes().is_empty(), "before any tick");
    let mut seen = 0;
    for _ in 0..8 {
        interp.tick(&[]).unwrap();
        let expected = interp.record().sound.unwrap_or_default();
        assert_eq!(interp.sound_writes(), expected.as_slice());
        seen += usize::from(!expected.is_empty());
    }
    assert!(seen >= 3, "the program writes on at least three ticks");
}

/// Whether the program reaches std.sound is a fact of the program: the ROM
/// writes the mix at start-up only then, and a song driver reads that mix
/// back (project/2026-12-01-music-port.md).
#[test]
fn a_program_says_whether_it_uses_std_sound() {
    let with = parse_clean(
        "t.ldh",
        &format!("{GAME}scene Room {{\n  loop {{ yield }}\n}}\nstart Room\n"),
    );
    let checked = crate::support::check(&with);
    assert!(ldh_interp::Interp::new(&checked).unwrap().has_sound());

    let without = parse_clean(
        "t.ldh",
        "game G { target: dmg, edition: 1 }\nscene Room {\n  loop { yield }\n}\nstart Room\n",
    );
    let checked = crate::support::check(&without);
    assert!(!ldh_interp::Interp::new(&checked).unwrap().has_sound());
}

#[test]
fn a_mix_change_writes_the_master_volume_and_the_pan() {
    let w = writes(
        "scene Room {\n  voices all\n  wait 1\n  sound.master(7, 3)\n  sound.pan(.wave, .left)\n  wait 5\n}\nstart Room\n",
        2,
    );
    // Pan: wave (bit 2) left only, bits 6 set and 2 clear in $FF.
    assert_eq!(w[1], Some(vec![(0xFF24, 0x73), (0xFF25, 0xFB)]));
}

mod ownership {
    use super::*;

    fn stop(body: &str) -> RunError {
        records(body, 3).expect_err("a call on a voice the scene does not own")
    }

    #[test]
    fn a_call_on_a_voice_the_scene_does_not_own_stops_the_run() {
        let e = stop(
            "scene Room {\n  voices pulse1\n  sound.pulse(.two, sound.Tone(), sound.pitch(36))\n  wait 5\n}\nstart Room\n",
        );
        assert_eq!(
            e,
            RunError::Debug {
                tick: 0,
                check: DebugCheck::VoiceNotOwned {
                    scene: "Room".into(),
                    voice: Voice::Pulse2,
                    call: "pulse",
                },
            }
        );
        assert_eq!(
            e.to_string(),
            "a debug check fired in tick 0: scene Room does not own pulse2, which sound.pulse plays"
        );
        assert_eq!(
            e.debug_check().map(DebugCheck::name),
            Some("voice_not_owned")
        );
    }

    /// 04 §7a: `sweep` and `glide` act on pulse one, `shape` and `volume`
    /// on the wave, and `tune`, `stop` and `pan` on the voice they name.
    #[test]
    fn each_call_acts_on_its_voice() {
        let cases = [
            ("sound.sweep(sound.Sweep())", Voice::Pulse1, "sweep"),
            (
                "sound.glide(sound.Tone(), sound.pitch(36), sound.Sweep(pace: 1, shift: 2), 4)",
                Voice::Pulse1,
                "glide",
            ),
            ("sound.wave(.full, sound.pitch(24))", Voice::Wave, "wave"),
            ("sound.volume(.half)", Voice::Wave, "volume"),
            (
                "sound.noise(.short, sound.Env(), 40)",
                Voice::Noise,
                "noise",
            ),
            ("sound.tune(.wave, sound.pitch(30))", Voice::Wave, "tune"),
            ("sound.stop(.noise)", Voice::Noise, "stop"),
            ("sound.pan(.pulse1, .left)", Voice::Pulse1, "pan"),
        ];
        for (call, voice, name) in cases {
            let e = stop(&format!(
                "scene Room {{\n  voices pulse2\n  {call}\n  wait 5\n}}\nstart Room\n"
            ));
            assert_eq!(
                e.debug_check(),
                Some(&DebugCheck::VoiceNotOwned {
                    scene: "Room".into(),
                    voice,
                    call: name,
                }),
                "{call}"
            );
        }
    }

    #[test]
    fn master_acts_on_no_voice_and_never_stops() {
        let w = writes(
            "scene Title {\n  sound.master(5, 5)\n  wait 1\n  goto Room\n}\nscene Room {\n  voices all\n  wait 5\n}\nstart Title\n",
            1,
        );
        assert_eq!(w, [Some(vec![(0xFF24, 0x55), (0xFF25, 0xFF)])]);
    }

    #[test]
    fn a_scene_with_no_voices_owns_none() {
        let e = stop(
            "scene Title {\n  sound.stop(.wave)\n  wait 1\n}\nscene Room {\n  voices all\n  wait 5\n}\nstart Title\n",
        );
        assert_eq!(
            e.debug_check(),
            Some(&DebugCheck::VoiceNotOwned {
                scene: "Title".into(),
                voice: Voice::Wave,
                call: "stop",
            })
        );
    }
}
