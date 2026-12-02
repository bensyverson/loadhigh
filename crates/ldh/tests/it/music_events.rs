//! Leaf eEuS9X: the interpreter's per-tick music events and voice mask
//! (`Interp::music_events`, `Interp::voice_mask`) are what `ldh_music::Runtime`
//! needs to write what the ROM writes. Each test runs a game on the
//! interpreter, feeds each tick's events and mask to a `Runtime` (and the
//! program's own sound-register writes to `observe`, as a player must), and
//! holds the writes the `Runtime` makes in each tick's frame to the ROM's
//! (the oracle's `$sound` writer over the driver and the silence, as
//! music_port.rs reads them), tick by tick. The games are the program that
//! plays the statements on two small songs through a scene change, and the
//! shmup and rpg examples under a key script, so the statements are the
//! program's own, not a script the test hands both sides. These need gbcli;
//! without it they say so and pass.
//!
//! Leaf vL2uEg holds the player's own loop to the same oracle: the writes a
//! `Player` (the one `Live` and the browser's `Game` run) makes for the song
//! in each tick are the ROM's, with its own wiring of the statements, mask,
//! effect writes and the program's sound-init fact.

use std::path::{Path, PathBuf};

use ldh_interp::Art;
use ldh_interp::{Interp, MusicEvent};
use ldh_ir::lir::SongArt;
use ldh_ir::{Button, Input, KeyChange, Layout};
use ldh_music::{Fault, Runtime, Song, Write};
use ldh_player::Player;

use crate::music_port::{
    assert_same, play_game, repo, rom_writes_input, statements, table_tail, tests_songs,
};
use crate::music_rom::{Rom, game, input};
use crate::rv102_probes::gbcli;

const NR51: u16 = 0xFF25;
/// NR51 as the DMG boot ROM leaves it.
const BOOT_NR51: u8 = 0xF3;

/// What a held set of buttons is at `tick`: the last key change at or before.
fn held(keys: &[KeyChange], tick: u32) -> Vec<Button> {
    keys.iter()
        .rev()
        .find(|k| k.tick <= tick)
        .map(|k| k.held.clone())
        .unwrap_or_default()
}

/// Each tick's writes, and each tick's events.
type Ported = (Vec<Vec<Write>>, Vec<Vec<MusicEvent>>);

/// The writes a `Runtime` over `blobs` makes while the interpreter runs the
/// game at `path` for `ticks` under `keys`, tick by tick, and the events
/// each tick reported.
fn port_writes(
    path: &str,
    blobs: &[Vec<u8>],
    keys: &[KeyChange],
    ticks: u32,
    tail: &[u8],
    sound_init: bool,
) -> Result<Ported, (u32, Fault)> {
    let g = ldh::game::load(path, None).unwrap();
    let checked = ldh::game::check(path, &g).unwrap();
    let mut interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    let songs = blobs
        .iter()
        .map(|b| Song::from_blob(b).expect("the blob is a song"))
        .collect();
    let mut rt = Runtime::new(songs);
    if !tail.is_empty() {
        rt.set_table_tail(tail);
    }
    if !sound_init {
        // A program that never reaches std.sound writes no NR50/NR51 init,
        // so the pan the driver reads back is the boot ROM's.
        rt.observe(NR51, BOOT_NR51);
    }
    let (mut writes, mut seen) = (Vec::new(), Vec::new());
    for tick in 0..ticks {
        interp.tick(&held(keys, tick)).unwrap();
        for event in interp.music_events() {
            match *event {
                MusicEvent::Play(song) => rt.play(song),
                MusicEvent::Pause => rt.pause(),
                MusicEvent::Rewind => rt.rewind(),
                MusicEvent::Stop => rt.stop(),
            }
        }
        seen.push(interp.music_events().to_vec());
        rt.end_tick(interp.voice_mask());
        // The VBlank's sound step writes the effects' registers before the
        // driver ticks (06 ▸ VBlank handler 5a, 6).
        for &(address, value) in interp.sound_writes() {
            rt.observe(address, value);
        }
        writes.push(rt.frame().map_err(|f| (tick, f))?);
    }
    Ok((writes, seen))
}

/// The song writes of each tick of the game at `path` run by a `Player`
/// with audio and `blobs` as its songs, under `keys`, and what it says
/// about its music at the end.
fn player_writes(
    path: &str,
    blobs: &[Vec<u8>],
    keys: &[KeyChange],
    ticks: u32,
) -> (Vec<Vec<Write>>, Option<String>) {
    let g = ldh::game::load(path, None).unwrap();
    let checked = ldh::game::check(path, &g).unwrap();
    let songs: Vec<SongArt> = blobs
        .iter()
        .enumerate()
        .map(|(i, blob)| SongArt {
            name: format!("song{i}"),
            asm: String::new(),
            blob: blob.clone(),
        })
        .collect();
    let interp = Interp::new(&checked).unwrap_or_else(|e| panic!("{e:?}"));
    let mut player = Player::new(interp, Art::default())
        .with_audio(48_000)
        .with_songs(&songs);
    let writes = (0..ticks)
        .map(|tick| {
            player.step(1, &held(keys, tick)).unwrap();
            player.song_writes().to_vec()
        })
        .collect();
    (writes, player.music_error().map(str::to_owned))
}

/// The port driven by the interpreter equals the ROM: a note past the table
/// reads the ROM's own bytes there, which the port refuses and is then given.
fn check(
    what: &str,
    path: &str,
    blobs: &[Vec<u8>],
    keys: &[KeyChange],
    rom: &[Vec<Write>],
    tail: &[u8],
    sound_init: bool,
) -> Vec<Vec<MusicEvent>> {
    let ticks = rom.len() as u32;
    let run = |tail: &[u8]| port_writes(path, blobs, keys, ticks, tail, sound_init);
    let on_port = run(&[]).or_else(|(tick, fault)| {
        eprintln!("{what}: tick {tick}: {fault}; given the ROM's bytes past the table");
        run(tail)
    });
    let (writes, seen) =
        on_port.unwrap_or_else(|(tick, fault)| panic!("{what}: tick {tick}: {fault}"));
    assert_same(what, &writes, rom);
    // The player's own wiring makes the same writes. A fault would have
    // stopped its song, so it is checked first.
    let (on_player, said) = player_writes(path, blobs, keys, ticks);
    assert_eq!(said, None, "{what}: the player's music");
    assert_same(&format!("{what}, in the player"), &on_player, rom);
    seen
}

/// The program that plays `tune` and `duet` through a scene change, the
/// statements in both scenes: scene `A` owns pulse two, `B` the wave and
/// noise, `C` none.
fn two_scenes() -> String {
    let mut s =
        String::from("game G { target: dmg, edition: 1 }\nuse std.sound\nsong tune\nsong duet\n");
    s.push_str("var n: u16 = 0\n");
    // The statements of music_port's `statements()`, spread over the scenes:
    // A runs program ticks 1 to 99, B 100 to 169, C the rest.
    let body = |lo: u32, hi: u32| {
        let mut b = String::from("    n +%= 1\n");
        for (at, stmt) in statements().iter().filter(|(at, _)| (lo..hi).contains(at)) {
            b.push_str(&format!(
                "    if n == {at} {{ {} }}\n",
                stmt.source(&["tune", "duet"])
            ));
        }
        b
    };
    s.push_str(&format!(
        "scene A {{\n  voices pulse2\n  every frame {{\n{}    if n == 99 {{ goto B }}\n  }}\n  loop {{ yield }}\n}}\n",
        body(0, 99)
    ));
    s.push_str(&format!(
        "scene B {{\n  voices wave, noise\n  every frame {{\n{}    if n == 169 {{ goto C }}\n  }}\n  loop {{ yield }}\n}}\n",
        body(99, 169)
    ));
    s.push_str(&format!(
        "scene C {{\n  every frame {{\n{}  }}\n  loop {{ yield }}\n}}\nstart A\n",
        body(169, 1000)
    ));
    s
}

/// The statements through a scene change, on the ROM and the interpreter.
fn statements_through_scenes(bin: &Path, test: &str, ticks: u32) {
    let tests = tests_songs();
    let songs: Vec<(&str, &Path)> = tests.iter().map(|(n, p)| (*n, p.as_path())).collect();
    let source = two_scenes();
    let played = play_game(bin, test, &songs, &source, Some(ticks)).expect("no timer");
    let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("music_rom")
        .join(test)
        .join("g.ldh");
    let seen = check(
        "statements through three scenes",
        &path.display().to_string(),
        &played.blobs,
        &[],
        &played.rom,
        &played.tail,
        true,
    );
    // The ticks that mattered happened: a stop and a play in one tick, a
    // rewind and a pause.
    let all: Vec<MusicEvent> = seen.iter().flatten().copied().collect();
    assert!(all.contains(&MusicEvent::Rewind) && all.contains(&MusicEvent::Pause));
    assert!(
        seen.iter()
            .any(|e| matches!(e[..], [MusicEvent::Stop, MusicEvent::Play(_)])),
        "a stop then a play in one tick"
    );
}

#[test]
fn the_statements_through_a_scene_change_write_what_the_rom_writes() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    statements_through_scenes(&bin, "events_scenes_smoke", 210);
}

/// `ldh build` of the example at `examples/NAME` into a folder of its own,
/// and the ROM's writes under `keys`.
fn example(
    bin: &Path,
    name: &str,
    keys: Vec<KeyChange>,
    ticks: u32,
) -> (PathBuf, Vec<Vec<Write>>, Rom) {
    let dir = game(&format!("events_{name}"), &[]);
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("build")
        .arg(repo().join("examples").join(name))
        .arg("--out")
        .arg(dir.join("g.gb"))
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rom = Rom {
        rom: dir.join("g.gb"),
        layout: Layout::from_json(&std::fs::read_to_string(dir.join("g.layout.json")).unwrap())
            .unwrap(),
        sym: std::fs::read_to_string(dir.join("g.sym")).unwrap(),
    };
    let on_rom = rom_writes_input(
        bin,
        &rom,
        &Input {
            keys,
            ..input(ticks)
        },
    );
    (dir, on_rom, rom)
}

/// The example's songs as `ldh build` converts them, in the ROM's order.
fn blobs(bin: &Path, name: &str) -> Vec<Vec<u8>> {
    let path = repo().join("examples").join(name).display().to_string();
    let g = ldh::game::load(&path, None).unwrap();
    let checked = ldh::game::check(&path, &g).unwrap();
    ldh::shot::songs_for(bin, &path, checked.runnable(), "the test")
        .unwrap()
        .into_iter()
        .map(|s| s.blob)
        .collect()
}

fn press(tick: u32, held: &[Button]) -> KeyChange {
    KeyChange {
        tick,
        held: held.to_vec(),
    }
}

#[test]
#[ignore = "pre-release: builds and runs the shmup example on the ROM through gbcli"]
fn prerelease_events_the_shmup_title_writes_what_the_rom_writes() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    // The title plays `theme` with no voices of its own and no key pressed.
    // A key into the play scene would diverge from there on: the ROM ticks
    // the driver from the timer while that scene's start has the display
    // off, which a frame loop does not mirror (project/2026-12-01-music-port
    // ▸ What the port does not do).
    let (_, on_rom, rom) = example(&bin, "shmup", Vec::new(), 950);
    let path = repo().join("examples/shmup").display().to_string();
    let seen = check(
        "shmup, title",
        &path,
        &blobs(&bin, "shmup"),
        &[],
        &on_rom,
        &table_tail(&rom),
        true,
    );
    assert!(
        seen.iter()
            .flatten()
            .any(|e| matches!(e, MusicEvent::Play(1)))
    );
}

#[test]
#[ignore = "pre-release: builds and runs the rpg example on the ROM through gbcli"]
fn prerelease_events_the_rpg_overworld_writes_what_the_rom_writes() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    // NEW GAME on the title, then the overworld plays `overworld_song`, the
    // first `song` in the source, from its scene's start. Only the first 40
    // ticks are held equal: at tick 41 the ROM's driver is ahead, having
    // ticked from the timer while the overworld's first ticks drew with the
    // display off, which a frame loop does not mirror (project/2026-12-01-
    // music-port.md ▸ What the port does not do).
    let keys = vec![press(5, &[Button::A]), press(6, &[])];
    let (_, on_rom, rom) = example(&bin, "rpg", keys.clone(), 40);
    let path = repo().join("examples/rpg").display().to_string();
    let seen = check(
        "rpg, new game into the overworld",
        &path,
        &blobs(&bin, "rpg"),
        &keys,
        &on_rom,
        &table_tail(&rom),
        false,
    );
    assert!(
        seen.iter()
            .flatten()
            .any(|e| matches!(e, MusicEvent::Play(1)))
    );
}

#[test]
#[ignore = "pre-release: a second scenario of the statements through scenes, 400 ticks on gbcli"]
fn prerelease_events_the_statements_through_scenes_for_longer() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    statements_through_scenes(&bin, "events_scenes_long", 400);
}
