//! The browser player's Rust surface (leaf fxUvJv, crates/ldh-web) held to
//! `ldh run --shot`: a game's files in memory, scripted keys, and the frame
//! after N ticks equal to the shot gbcli's art and the interpreter make.
//! Pong has PNG art; haiku-platformer's art is pixel text, so both of the
//! pure converter's inputs are held.
//!
//! The shot's art comes from gbcli: `LDH_GBCLI`, else a sibling checkout's
//! debug build; without one the cases say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_player::Key;
use ldh_web::{Files, Game, key_code};

use crate::unit_png::decode;

/// One frame's period in ms, a hair over, so each update owes one tick.
const FRAME_MS: f64 = 16.742_708;

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn folder(dir: &Path) -> Files {
    fn walk(root: &Path, dir: &Path, files: &mut Files) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(root, &path, files);
            } else {
                let rel = path.strip_prefix(root).unwrap().to_str().unwrap();
                files.add(rel, fs::read(&path).unwrap());
            }
        }
    }
    let mut files = Files::new();
    walk(dir, dir, &mut files);
    files
}

/// The shot of `name` after `ticks` ticks with `keys`, as grays 0 to 3.
fn shot(gbcli: &Path, name: &str, ticks: u32, keys: &str) -> Vec<u8> {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("web-parity-{name}.png"));
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("run")
        .arg(example(name))
        .args([
            "--logic-ticks",
            &ticks.to_string(),
            "--keys",
            keys,
            "--shot",
        ])
        .arg(&out)
        .env("LDH_GBCLI", gbcli)
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let (w, h, shades) = decode(&fs::read(&out).unwrap());
    assert_eq!((w, h), (160, 144));
    shades
}

/// The web player's frame after `ticks` ticks of the same script, as the
/// shades `ldh run --shot` decodes to (gray to shade).
fn played(name: &str, ticks: u32, script: &[(u32, Key, bool)]) -> Vec<u8> {
    let mut game = Game::open(&folder(&example(name)));
    assert!(game.running(), "{}{}", game.diagnostics(), game.error());
    for tick in 0..ticks {
        for (at, key, down) in script {
            if *at == tick {
                game.key(key_code(*key), *down);
            }
        }
        assert!(game.update_ms(FRAME_MS), "tick {tick} drew a frame");
    }
    assert_eq!(game.ticks(), ticks);
    game.frame()
        .chunks(4)
        .map(|p| match p[0] {
            0xFF => 0,
            0xAA => 1,
            0x55 => 2,
            _ => 3,
        })
        .collect()
}

fn same(name: &str, ticks: u32, keys: &str, script: &[(u32, Key, bool)]) {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let want = shot(&gbcli, name, ticks, keys);
    let got = played(name, ticks, script);
    assert_eq!(got, want, "{name}: the web frame is the shot's");
    assert!(got.iter().any(|s| *s != 0), "{name}: a blank frame");
}

#[test]
fn pong_in_memory_is_pong_run_with_a_shot() {
    same(
        "pong",
        150,
        "START@5 -START@6 DOWN@100",
        &[
            (5, Key::Enter, true),
            (6, Key::Enter, false),
            (100, Key::Down, true),
        ],
    );
}

#[test]
fn a_pixel_text_game_in_memory_is_the_same_run_with_a_shot() {
    same(
        "haiku-platformer",
        120,
        "START@5 -START@6 RIGHT@20",
        &[
            (5, Key::Enter, true),
            (6, Key::Enter, false),
            (20, Key::Right, true),
        ],
    );
}
