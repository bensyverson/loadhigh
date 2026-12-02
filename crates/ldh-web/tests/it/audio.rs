//! Sound through the page's vocabulary: the PCM a `Game` hands over after an
//! update equals `ldh_apu` fed, by hand, the register writes the
//! interpreter's trace publishes for the same program (the `sound` field of
//! `ldh_interp::trace`, a path that shares nothing with the player loop).

#![allow(unsafe_code)]

use ldh_apu::{Apu, Config, ROM_INIT_WRITES};
use ldh_interp::trace;
use ldh_ir::Input;
use ldh_web::Game;
use ldh_web::exports::*;

use crate::support::single;

const FRAME_MS: f64 = 16.742_708;

/// The fixture program of the APU's own tests: pulse strikes, a tune, a
/// sweep, a stop, a master change.
const PULSE: &str = include_str!("../../../../fixtures/apu/pulse.ldh");

/// Ticks enough to hold the strikes at n = 2, 12, 14 and 28.
const TICKS: usize = 45;

/// The PCM of each of `TICKS` ticks, an APU fed the trace's writes by hand
/// with the decisions the apu doc records (sequencer phase 5,632, write
/// offset 65,864, the ROM's init writes ahead of the first tick's).
fn by_hand(rate: u32) -> Vec<Vec<i16>> {
    let parse = ldh_syntax::check("pulse.ldh", PULSE);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    let checked = ldh_check::check(&files);
    let input = Input {
        ticks: TICKS as u32,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let records = trace(&checked, &input).expect("the interpreter runs it");
    let mut apu = Apu::new(Config {
        sample_rate: rate,
        sequencer_phase: 5_632,
        write_offset: 65_764,
    });
    records
        .iter()
        .enumerate()
        .map(|(tick, record)| {
            let mut writes = if tick == 0 {
                ROM_INIT_WRITES.to_vec()
            } else {
                Vec::new()
            };
            writes.extend(record.sound.clone().unwrap_or_default());
            let mut out = Vec::new();
            apu.frame(&writes, &mut out);
            out
        })
        .collect()
}

fn game() -> Game {
    let g = Game::open(&single("pulse.ldh", PULSE));
    assert!(g.running(), "{}{}", g.diagnostics(), g.error());
    g
}

#[test]
fn a_games_pcm_is_the_apu_fed_the_same_writes_by_hand() {
    let expected = by_hand(48_000);
    let mut g = game();
    let mut loud = 0;
    for (tick, want) in expected.iter().enumerate() {
        assert!(g.update_ms(FRAME_MS));
        assert_eq!(g.pcm(), want.as_slice(), "tick {tick}");
        loud += usize::from(want.iter().any(|s| *s != 0));
    }
    assert!(loud > 10, "the strikes are audible, not silence");
}

#[test]
fn the_page_sets_its_own_rate_before_the_first_tick() {
    let expected = by_hand(44_100);
    let mut g = game();
    assert!(g.set_sound_rate(44_100));
    for (tick, want) in expected.iter().enumerate() {
        assert!(g.update_ms(FRAME_MS));
        assert_eq!(g.pcm(), want.as_slice(), "tick {tick}");
    }
    assert!(!g.set_sound_rate(1), "a rate no device has is refused");
}

#[test]
fn a_game_that_is_not_running_has_no_sound_and_takes_no_rate() {
    let mut g = Game::open(&single("bad.ldh", "scene main {\n  nope()\n}\n"));
    assert!(g.pcm().is_empty());
    assert!(!g.set_sound_rate(44_100));
    assert!(!g.update_ms(FRAME_MS));
    assert!(g.pcm().is_empty());
}

#[test]
fn an_update_with_no_tick_due_leaves_no_samples() {
    let mut g = game();
    assert!(g.update_ms(FRAME_MS));
    assert!(!g.pcm().is_empty());
    assert!(!g.update_ms(0.0));
    assert!(g.pcm().is_empty());
}

#[test]
fn the_exports_hand_the_same_samples_over_as_a_pointer_and_a_length() {
    let expected = by_hand(44_100);
    let src = single("pulse.ldh", PULSE);
    let files = ldh_files_new();
    let (path, data) = (b"pulse.ldh", src.get("pulse.ldh").unwrap());
    let (p, d) = (ldh_alloc(path.len()), ldh_alloc(data.len()));
    unsafe {
        std::ptr::copy_nonoverlapping(path.as_ptr(), p, path.len());
        std::ptr::copy_nonoverlapping(data.as_ptr(), d, data.len());
        ldh_files_add(files, p, path.len(), d, data.len());
        ldh_free(p, path.len());
        ldh_free(d, data.len());
    }
    let game = unsafe { ldh_game_open(files) };
    unsafe { ldh_files_free(files) };
    assert_eq!(unsafe { ldh_game_set_sound_rate(game, 44_100) }, 1);
    assert_eq!(unsafe { ldh_game_set_sound_rate(game, 5) }, 0);
    for (tick, want) in expected.iter().enumerate() {
        assert_eq!(unsafe { ldh_game_update(game, FRAME_MS) }, 1);
        let got = unsafe {
            let len = ldh_game_pcm_len(game);
            std::slice::from_raw_parts(ldh_game_pcm_ptr(game), len)
        };
        assert_eq!(got, want.as_slice(), "tick {tick}");
    }
    unsafe { ldh_game_free(game) };
}
