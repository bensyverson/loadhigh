//! The port against the ROM's own register writes, frozen in
//! `fixtures/music/` (crates/ldh/tests/it/music_port.rs records them, and
//! holds the port to a live ROM over the whole corpus). Each scenario is a
//! script of `music` statements over packed songs, a mute mask, and every
//! write the ROM's driver and runtime made in each tick's frame; the port must
//! make exactly those, tick by tick, in order.

use std::fs;
use std::path::PathBuf;

use ldh_music::{Runtime, Song, Write};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/music")
}

/// One frozen scenario.
struct Scenario {
    songs: Vec<Song>,
    mask: u8,
    ticks: u32,
    /// (program tick, statement words).
    script: Vec<(u32, Vec<String>)>,
    /// The ROM's writes of each tick.
    rom: Vec<Vec<Write>>,
}

fn load(name: &str) -> Scenario {
    let text = fs::read_to_string(dir().join(format!("{name}.scenario")))
        .unwrap_or_else(|e| panic!("{name}.scenario: {e}; regenerate with LDH_MUSIC_BLESS=1"));
    let mut s = Scenario {
        songs: Vec::new(),
        mask: 0,
        ticks: 0,
        script: Vec::new(),
        rom: Vec::new(),
    };
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            ["mask", n] => s.mask = n.parse().unwrap(),
            ["ticks", n] => {
                s.ticks = n.parse().unwrap();
                s.rom = vec![Vec::new(); s.ticks as usize];
            }
            ["song", file] => {
                let blob = fs::read(dir().join(file)).unwrap();
                s.songs.push(Song::from_blob(&blob).unwrap());
            }
            ["script", at, rest @ ..] => s.script.push((
                at.parse().unwrap(),
                rest.iter().map(|w| w.to_string()).collect(),
            )),
            ["w", tick, address, value] => s.rom[tick.parse::<usize>().unwrap()].push((
                u16::from_str_radix(address, 16).unwrap(),
                u8::from_str_radix(value, 16).unwrap(),
            )),
            _ => {}
        }
    }
    s
}

/// The port's writes for the scenario.
fn port(s: &Scenario) -> Vec<Vec<Write>> {
    let mut rt = Runtime::new(s.songs.clone());
    (0..s.ticks)
        .map(|tick| {
            for (_, words) in s.script.iter().filter(|(at, _)| at - 1 == tick) {
                match words
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .as_slice()
                {
                    ["play", n] => rt.play(n.parse().unwrap()),
                    ["pause"] => rt.pause(),
                    ["rewind"] => rt.rewind(),
                    ["stop"] => rt.stop(),
                    other => panic!("a statement the fixture does not know: {other:?}"),
                }
            }
            rt.end_tick(s.mask);
            rt.frame().unwrap_or_else(|f| panic!("tick {tick}: {f}"))
        })
        .collect()
}

fn holds(name: &str) {
    let s = load(name);
    let port = port(&s);
    let total: usize = s.rom.iter().map(Vec::len).sum();
    assert!(total > 50, "{name}: the ROM wrote only {total} writes");
    for (tick, (p, r)) in port.iter().zip(&s.rom).enumerate() {
        assert_eq!(p, r, "{name}: tick {tick} (left the port, right the ROM)");
    }
}

#[test]
fn every_effect_song_matches_the_rom_with_every_voice_to_the_song() {
    holds("every-effect");
}

#[test]
fn every_effect_song_matches_the_rom_with_pulse_two_and_noise_left_alone() {
    holds("every-effect-masked");
}

#[test]
fn shmup_theme_matches_the_rom() {
    holds("shmup-theme");
}

#[test]
fn shmup_theme_matches_the_rom_with_its_play_scenes_voices() {
    holds("shmup-theme-voices");
}

#[test]
fn rpg_overworld_matches_the_rom() {
    holds("rpg-overworld");
}

#[test]
fn rpg_battle_matches_the_rom_with_an_effect_holding_pulse_two() {
    holds("rpg-battle");
}

#[test]
fn stress_song_matches_the_rom_across_looping_sequencing_and_effects() {
    holds("stress");
}

#[test]
fn stress_song_matches_the_rom_with_pulse_one_and_noise_left_alone() {
    holds("stress-masked");
}

#[test]
fn music_statements_stop_replace_rewind_and_pause_write_what_the_rom_writes() {
    holds("statements");
}
