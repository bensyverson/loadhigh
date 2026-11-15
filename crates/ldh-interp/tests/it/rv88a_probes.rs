//! Review rv88a's probes of commit 3c072bba (the sound service on the
//! interpreter, and a text outside the tile map).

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

/// A program that never names `sound.stop` still reaches std.sound: its
/// pulse call on a voice the scene does not own must stop the run.
#[test]
fn rv88a_ownership_holds_in_a_program_that_never_calls_stop() {
    let e = records(
        "scene Room {\n  voices pulse2\n  sound.pulse(.one, sound.Tone(), sound.pitch(36))\n  wait 5\n}\nstart Room\n",
        3,
    )
    .expect_err("pulse one is not Room's");
    assert_eq!(
        e.debug_check(),
        Some(&DebugCheck::VoiceNotOwned {
            scene: "Room".into(),
            voice: Voice::Pulse1,
            call: "pulse",
        })
    );
}

/// The same program's strike is published in tick 0 when it owns the voice.
#[test]
fn rv88a_a_strike_publishes_in_a_program_that_never_calls_stop() {
    let r = records(
        "scene Room {\n  voices pulse2\n  sound.pulse(.two, sound.Tone(), sound.pitch(48))\n  wait 5\n}\nstart Room\n",
        2,
    )
    .unwrap();
    assert_eq!(
        r[0].sound,
        Some(vec![
            (0xFF16, 0x80),
            (0xFF17, 0xF0),
            (0xFF18, 0x06),
            (0xFF19, 0x87)
        ])
    );
}

/// A shape published, then a tick in which the wave is stopped (no
/// strike), then a strike: the shape still waits and loads at the strike.
/// Since 05 Revision 47 each stop is the length stop (question 477 (a)),
/// and the voice is idle by the step's account, so the load has no DAC
/// switch (question 488): this read one write a stop, and NR30 $00, the
/// samples and NR30 $80 at the strike, 18 + 5 writes.
#[test]
fn rv88a_a_waiting_shape_survives_a_stop_tick() {
    let body = "let FLAT: u8[32] = [5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5]
scene Room {
  voices wave
  sound.shape(FLAT)
  wait 1
  sound.stop(.wave)
  wait 1
  sound.wave(.full, sound.pitch(24))
  wait 5
}
start Room
";
    let r = records(body, 3).unwrap();
    let stop = vec![(0xFF1C, 0x00), (0xFF1B, 0xFF), (0xFF1E, 0x40)];
    assert_eq!(r[0].sound, Some(stop.clone()));
    assert_eq!(r[1].sound, Some(stop));
    let w = r[2].sound.clone().unwrap();
    assert_eq!(w[0], (0xFF30, 0x55));
    assert_eq!(w[15], (0xFF3F, 0x55));
    assert_eq!(w[16], (0xFF1A, 0x80));
    assert_eq!(w.len(), 16 + 5);
}

/// A goto to the same scene without `seamless` stops what it owns; with
/// `seamless` it stops nothing (both own every voice it owns).
#[test]
fn rv88a_a_goto_to_the_scene_running() {
    let plain = records(
        "scene A {\n  voices noise\n  wait 1\n  goto A\n}\nstart A\n",
        2,
    )
    .unwrap();
    assert_eq!(plain[1].sound, Some(vec![(0xFF21, 0x08), (0xFF23, 0x80)]));
    let seamless = records(
        "scene A {\n  voices noise\n  wait 1\n  goto A seamless\n}\nstart A\n",
        2,
    )
    .unwrap();
    assert_eq!(seamless[1].sound, None);
}

/// A `finally` of the old scene runs at the goto with the old scene still
/// current, so its stop of its own voice is not an ownership failure.
#[test]
fn rv88a_a_finally_stop_at_a_goto_is_the_old_scenes() {
    let r = records(
        "scene A {\n  voices pulse1\n  race {\n    wait 1\n    goto B\n  } with {\n    wait 9\n  } finally {\n    sound.stop(.pulse1)\n  }\n}\nscene B {\n  voices wave\n  wait 5\n}\nstart A\n",
        3,
    );
    assert!(r.is_ok(), "{r:?}");
}

/// The same `finally` on a voice neither scene owns names the old scene,
/// which shows the `finally` runs, before the new scene starts.
#[test]
fn rv88a_a_finally_at_a_goto_is_checked_against_the_old_scene() {
    let e = records(
        "scene A {\n  voices pulse1\n  race {\n    wait 1\n    goto B\n  } with {\n    wait 9\n  } finally {\n    sound.stop(.noise)\n  }\n}\nscene B {\n  voices wave\n  wait 5\n}\nstart A\n",
        3,
    )
    .expect_err("noise is neither scene's");
    assert_eq!(
        e.debug_check(),
        Some(&DebugCheck::VoiceNotOwned {
            scene: "A".into(),
            voice: Voice::Noise,
            call: "stop",
        })
    );
}

/// A text ending exactly on the map's last cell, and one wrapping from
/// column 31 on a row past the screen, run. A fixed-layer text on row 31
/// ran too until leaf o3jjsG: a scene with no fixed layer declares no rows,
/// so it is D-FIXED-ROW-UNDECLARED (text_outside.rs).
#[test]
fn rv88a_text_at_the_last_cell_and_rows_18_to_31() {
    let src = "game G { target: dmg, edition: 1 }\nscene Room {\n  text \"A\" at (31, 31)\n  text \"ABC\" at (31, 18)\n  wait 3\n}\nstart Room\n";
    let files = parse_clean("t.ldh", src);
    assert!(run(&files, &input(2, &[])).is_ok());
}
