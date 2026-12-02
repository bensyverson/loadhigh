//! Songs through the page's vocabulary: a game with a song, opened from its
//! files with the songs converted in the browser's own code, plays it. The
//! PCM a `Game` hands over equals `ldh_apu` fed, by hand, the effects'
//! writes and then the song's, the song's from an `ldh_music::Runtime` that
//! a second interpreter run drives with its own events and mask.

#![allow(unsafe_code)]

use ldh_apu::{Apu, Config, ROM_INIT_WRITES};
use ldh_check::{CheckOptions, DirId, SourceFile, parse_game, source_files};
use ldh_interp::{Interp, MusicEvent};
use ldh_music::{Runtime, Song};
use ldh_web::Game;
use ldh_web::exports::*;

use crate::support::{example, read_folder, single};

const FRAME_MS: f64 = 16.742_708;
const RATE: u32 = 48_000;

/// The shmup's title plays `theme` from its first ticks, with no key.
const TICKS: usize = 100;

/// The PCM of each tick with the song, an APU fed by hand.
fn by_hand(game: &Game, ticks: usize) -> Vec<Vec<i16>> {
    let mut files = read_folder(&example("shmup"));
    let names = source_files(".", DirId(String::new()), &mut files).unwrap();
    let sources: Vec<SourceFile> = names
        .into_iter()
        .map(|name| {
            let text = String::from_utf8(files.get(&name).unwrap().to_vec()).unwrap();
            SourceFile { name, text }
        })
        .collect();
    let options = CheckOptions {
        target: None,
        deny_warnings: false,
    };
    let parsed = parse_game(&sources, &options).unwrap();
    let check = parsed.check();
    let checked = check.checked.expect("the shmup checks");
    let mut interp = Interp::new(&checked).unwrap();
    let sound_init = interp.has_sound();
    let mut runtime = Runtime::new(
        game.songs()
            .iter()
            .map(|s| Song::from_blob(&s.blob).unwrap())
            .collect(),
    );
    let mut apu = Apu::new(Config {
        sample_rate: RATE,
        sequencer_phase: 5_632,
        write_offset: 65_864,
    });
    (0..ticks)
        .map(|tick| {
            interp.tick(&[]).unwrap();
            for event in interp.music_events() {
                match *event {
                    MusicEvent::Play(s) => runtime.play(s),
                    MusicEvent::Pause => runtime.pause(),
                    MusicEvent::Rewind => runtime.rewind(),
                    MusicEvent::Stop => runtime.stop(),
                }
            }
            runtime.end_tick(interp.voice_mask());
            for &(a, v) in interp.sound_writes() {
                runtime.observe(a, v);
            }
            let mut writes = if tick == 0 && sound_init {
                ROM_INIT_WRITES.to_vec()
            } else {
                Vec::new()
            };
            writes.extend_from_slice(interp.sound_writes());
            writes.extend(runtime.frame().unwrap());
            let mut out = Vec::new();
            apu.frame(&writes, &mut out);
            out
        })
        .collect()
}

#[test]
fn a_games_song_is_audible_and_its_pcm_is_the_apu_fed_by_hand() {
    let mut game = Game::open(&read_folder(&example("shmup")));
    assert!(game.running(), "{}{}", game.diagnostics(), game.error());
    assert_eq!(game.songs().len(), 1);
    let expected = by_hand(&game, TICKS);
    let mut loud = 0;
    for (tick, want) in expected.iter().enumerate() {
        assert!(game.update_ms(FRAME_MS));
        assert_eq!(game.pcm(), want.as_slice(), "tick {tick}");
        loud += usize::from(want.iter().any(|s| *s != 0));
    }
    assert!(loud > 20, "the theme is audible: {loud} loud ticks");
    assert_eq!(game.music_error(), "");
}

#[test]
fn a_game_with_no_song_has_no_music_error() {
    let game = Game::open(&single(
        "g.ldh",
        "game G { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nstart S\n",
    ));
    assert!(game.running());
    assert_eq!(game.music_error(), "");
}

#[test]
fn the_music_error_is_readable_through_the_exports() {
    let game = Box::into_raw(Box::new(Game::open(&single(
        "g.ldh",
        "game G { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nstart S\n",
    ))));
    let len = unsafe { ldh_game_music_error_len(game) };
    assert_eq!(len, 0);
    assert!(!unsafe { ldh_game_music_error_ptr(game) }.is_null());
    unsafe { ldh_game_free(game) };
}
