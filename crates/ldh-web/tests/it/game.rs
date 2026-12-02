use ldh_player::{KEY_MAP, SCREEN_HEIGHT, SCREEN_WIDTH};
use ldh_web::{Files, Game, key_code, key_from_code};

use crate::support::{example, read_folder, single};

/// One frame's period, a nanosecond over, in the page's unit (ms).
const FRAME_MS: f64 = 16.742_708;

#[test]
fn a_game_with_a_check_error_lists_diagnostics_and_does_not_start() {
    let mut g = Game::open(&single("bad.ldh", "scene main {\n  nope()\n}\n"));
    assert!(!g.running());
    assert!(
        g.diagnostics().contains("bad.ldh:2:"),
        "the diagnostic names its place: {}",
        g.diagnostics()
    );
    assert!(g.diagnostics().contains("error"), "{}", g.diagnostics());
    // A game that did not start takes input and time without effect.
    g.key(0, true);
    assert!(!g.update_ms(100.0));
    assert!(g.frame().is_empty());
}

#[test]
fn files_with_no_source_say_so_plainly() {
    let mut f = Files::new();
    f.add("assets/a.png", vec![0]);
    let g = Game::open(&f);
    assert!(!g.running());
    assert!(g.error().contains(".ldh"), "{}", g.error());
}

#[test]
fn a_source_that_is_not_utf8_is_named() {
    let mut f = Files::new();
    f.add("main.ldh", vec![0xff, 0xfe, 0x00]);
    let g = Game::open(&f);
    assert!(!g.running());
    assert!(g.error().contains("main.ldh"), "{}", g.error());
}

#[test]
fn pong_opens_from_memory_and_draws_a_non_blank_frame() {
    let mut g = Game::open(&read_folder(&example("pong")));
    assert!(g.running(), "{}{}", g.diagnostics(), g.error());
    assert!(g.frame().is_empty(), "no frame before the first update");
    assert!(g.update_ms(FRAME_MS));
    assert_eq!(g.frame().len(), SCREEN_WIDTH * SCREEN_HEIGHT * 4);
    assert_eq!(g.ticks(), 1);
    assert!(g.frame().chunks(4).any(|p| p[0] != 0xff), "a blank frame");
    assert!(g.frame().chunks(4).all(|p| p[3] == 0xff), "opaque");
}

#[test]
fn a_games_songs_are_converted_in_declaration_order_with_no_gbcli() {
    let g = Game::open(&read_folder(&example("shmup")));
    assert!(g.running(), "{}{}", g.diagnostics(), g.error());
    let songs = g.songs();
    assert_eq!(songs.len(), 1, "the shmup's one song");
    assert_eq!(songs[0].name, "theme");
    assert!(!songs[0].blob.is_empty(), "the blob the player reads");
    let rpg = Game::open(&read_folder(&example("rpg")));
    assert!(rpg.running(), "{}{}", rpg.diagnostics(), rpg.error());
    let names: Vec<_> = rpg.songs().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names.len(), 2);
    assert!(rpg.songs().iter().all(|s| !s.blob.is_empty()));
    // A game without songs has none.
    let pong = Game::open(&read_folder(&example("pong")));
    assert!(pong.songs().is_empty());
}

#[test]
fn a_song_without_its_file_stops_the_game_by_name() {
    let src =
        "game G { target: dmg, edition: 1 }\nsong tune\nscene S {\n  loop { yield }\n}\nstart S\n";
    let g = Game::open(&single("main.ldh", src));
    assert!(!g.running());
    assert!(g.error().contains("song tune"), "{}", g.error());
}

#[test]
fn an_update_shorter_than_a_frame_draws_nothing_new() {
    let mut g = Game::open(&read_folder(&example("pong")));
    assert!(!g.update_ms(1.0));
    assert_eq!(g.ticks(), 0);
}

#[test]
fn a_stall_owes_a_bounded_catch_up_and_one_frame() {
    let mut g = Game::open(&read_folder(&example("pong")));
    assert!(g.update_ms(60_000.0));
    assert_eq!(g.ticks(), ldh_player::MAX_CATCH_UP);
}

#[test]
fn a_bad_elapsed_time_is_no_time() {
    let mut g = Game::open(&read_folder(&example("pong")));
    assert!(!g.update_ms(f64::NAN));
    assert!(!g.update_ms(-5.0));
    assert!(!g.update_ms(f64::INFINITY));
    assert_eq!(g.ticks(), 0);
}

#[test]
fn key_codes_are_the_key_map_order() {
    for (i, (key, _)) in KEY_MAP.iter().enumerate() {
        assert_eq!(key_from_code(i as u32), Some(*key));
        assert_eq!(key_code(*key), i as u32);
    }
    assert_eq!(key_from_code(KEY_MAP.len() as u32), None);
}

#[test]
fn pong_moves_when_a_key_is_held() {
    let play = |down: bool| {
        let mut g = Game::open(&read_folder(&example("pong")));
        let enter = key_code(ldh_player::Key::Enter);
        let dn = key_code(ldh_player::Key::Down);
        for tick in 0..150u32 {
            match tick {
                5 => g.key(enter, true),
                6 => g.key(enter, false),
                100 if down => g.key(dn, true),
                _ => {}
            }
            assert!(g.update_ms(FRAME_MS), "tick {tick}");
        }
        g.frame().to_vec()
    };
    assert_ne!(play(true), play(false));
}

#[test]
fn an_unknown_key_code_is_ignored() {
    let mut g = Game::open(&read_folder(&example("pong")));
    g.key(99, true);
    assert!(g.update_ms(FRAME_MS));
}
