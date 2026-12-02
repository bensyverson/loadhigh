//! Sound effects through the loop: each tick's published register writes
//! go to the APU model, and a host takes the PCM a step rendered. Expected
//! values come from a second interpreter run in lockstep whose record's
//! `sound` is fed to `ldh_apu` by hand, not from the loop under test.

use std::time::Duration;

use ldh_apu::{Apu, Config, ROM_INIT_WRITES};
use ldh_interp::{Art, Interp};
use ldh_player::{Live, MAX_CATCH_UP, MAX_SAMPLE_RATE, MIN_SAMPLE_RATE, Player};

const PERIOD: Duration = Duration::from_nanos(16_742_707);

/// A pulse strike on tick 2, a retune on 12, a stop on 20; quiet between.
const SOURCE: &str = "\
game G { target: dmg, edition: 1 }
use std.sound
var n: u8 = 0
scene S {
  voices all
  every frame {
    n +%= 1
    if n == 2 { sound.pulse(.two, sound.Tone(duty: .quarter, env: sound.Env(level: 12, way: .down, pace: 3)), sound.pitch(48)) }
    if n == 12 { sound.tune(.pulse2, sound.pitch(55)) }
    if n == 20 { sound.stop(.pulse2) }
  }
  loop { yield }
}
start S
";

fn files() -> Vec<ldh_syntax::Parse> {
    let parse = ldh_syntax::check("g.ldh", SOURCE);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    vec![parse]
}

fn live<'a>(checked: &'a ldh_check::Checked<'a>, rate: Option<u32>) -> Live<'a> {
    let live = Live::new(Player::new(Interp::new(checked).unwrap(), Art::default()));
    match rate {
        Some(rate) => live.with_audio(rate),
        None => live,
    }
}

/// What the page's decisions are, as the apu doc records them: the
/// sequencer phase measured for the ROM handoff and the best frame offset.
fn config(rate: u32) -> Config {
    Config {
        sample_rate: rate,
        sequencer_phase: 5_632,
        write_offset: 65_764,
    }
}

/// The PCM of `ticks` ticks of the program, an APU fed by hand.
fn by_hand(checked: &ldh_check::Checked<'_>, rate: u32, ticks: usize) -> Vec<Vec<i16>> {
    let mut interp = Interp::new(checked).unwrap();
    let mut apu = Apu::new(config(rate));
    (0..ticks)
        .map(|tick| {
            interp.tick(&[]).unwrap();
            let mut writes = if tick == 0 {
                ROM_INIT_WRITES.to_vec()
            } else {
                Vec::new()
            };
            writes.extend(interp.record().sound.unwrap_or_default());
            let mut out = Vec::new();
            apu.frame(&writes, &mut out);
            out
        })
        .collect()
}

#[test]
fn a_loops_pcm_equals_the_apu_fed_the_ticks_writes_by_hand() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut live = live(&checked, Some(44_100));
    let expected = by_hand(&checked, 44_100, 40);
    let mut loud = false;
    for (tick, want) in expected.iter().enumerate() {
        live.update(PERIOD).unwrap();
        assert_eq!(live.pcm(), want.as_slice(), "tick {tick}");
        loud |= want.iter().any(|s| *s != 0);
    }
    assert!(loud, "the program's strike is audible");
}

#[test]
fn a_catch_up_renders_every_tick_it_ran_and_an_idle_update_renders_none() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut live = live(&checked, Some(48_000));
    let expected = by_hand(&checked, 48_000, 3 + MAX_CATCH_UP as usize);
    live.update(PERIOD * 3).unwrap();
    assert_eq!(live.pcm(), expected[..3].concat().as_slice());
    assert!(live.update(Duration::ZERO).unwrap().is_none());
    assert!(live.pcm().is_empty(), "no tick, no samples");
    // A stall is bounded by the pacer, and the audio is bounded with it.
    live.update(Duration::from_secs(30)).unwrap();
    assert_eq!(
        live.pcm(),
        expected[3..].concat().as_slice(),
        "a late host's ticks all render"
    );
}

#[test]
fn a_loop_without_audio_renders_nothing() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut live = live(&checked, None);
    live.update(PERIOD * 3).unwrap();
    assert!(live.pcm().is_empty());
    assert!(!live.set_sound_rate(44_100), "there is no audio to retune");
}

#[test]
fn changing_the_rate_midway_gives_what_starting_at_that_rate_would_have() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut late = live(&checked, Some(48_000));
    for _ in 0..15 {
        late.update(PERIOD).unwrap();
    }
    assert!(late.set_sound_rate(44_100));
    let expected = by_hand(&checked, 44_100, 30);
    for (tick, want) in expected.iter().enumerate().skip(15) {
        late.update(PERIOD).unwrap();
        assert_eq!(late.pcm(), want.as_slice(), "tick {tick}");
    }
}

#[test]
fn a_rate_outside_the_sane_range_is_refused() {
    let files = files();
    let checked = ldh_check::check(&files);
    let mut live = live(&checked, Some(48_000));
    assert!(!live.set_sound_rate(MIN_SAMPLE_RATE - 1));
    assert!(!live.set_sound_rate(MAX_SAMPLE_RATE + 1));
    assert!(live.set_sound_rate(MIN_SAMPLE_RATE));
    assert!(live.set_sound_rate(MAX_SAMPLE_RATE));
}
