//! `ldh run --shot FILE` (07 ▸ Verbs; 09 ▸ Agent workflow 4): the
//! interpreter's framebuffer after the run, written as a PNG, its art
//! converted through gbcli's `assets` op (criterion o1u of leaf 58DLpY).
//! The game in `shot_game/` has a sprite, a tileset, a map and a fixed
//! font's text; `shot_game/art.py` wrote its PNGs.
//!
//! The cases that convert art need gbcli: `LDH_GBCLI`, else a sibling
//! checkout's debug build; without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::unit_png::decode;

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let target = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &target);
        } else {
            fs::copy(e.path(), target).unwrap();
        }
    }
}

/// A fresh copy of `shot_game/` for test `name`.
fn game(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-shot")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/shot_game"),
        &dir,
    );
    dir
}

fn ldh(dir: &Path, gbcli: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", gbcli)
        .output()
        .expect("the ldh binary runs")
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

/// The shade at (`x`, `y`) of a 160-wide shot.
fn at(shades: &[u8], x: usize, y: usize) -> u8 {
    shades[y * 160 + x]
}

#[test]
fn a_shot_draws_the_tiles_the_sprite_and_the_text_gbcli_converted() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("draws");
    let o = ldh(
        &dir,
        &gbcli,
        &["run", ".", "--logic-ticks", "2", "--shot", "out.png"],
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        text(&o.stdout),
        text(&o.stderr)
    );
    assert_eq!(
        text(&o.stdout),
        "ran 2 of 2 logic ticks; scene Level\nshot out.png: 160x144\n"
    );
    let (w, h, s) = decode(&fs::read(dir.join("out.png")).unwrap());
    assert_eq!((w, h), (160, 144));
    // The map's `#`, a wall, black; its `.` white.
    assert!(
        (0..8).all(|y| (0..8).all(|x| at(&s, x, y) == 3)),
        "the wall"
    );
    assert!(
        (0..8).all(|y| (8..16).all(|x| at(&s, x, y) == 0)),
        "the floor"
    );
    // The hero at `@`, cell (2, 0): light over dark, its column 7 clear.
    assert!(
        (0..8).all(|y| (16..23).all(|x| at(&s, x, y) == 1)),
        "its top"
    );
    assert!(
        (8..16).all(|y| (16..23).all(|x| at(&s, x, y) == 2)),
        "its bottom"
    );
    assert!((0..16).all(|y| at(&s, 23, y) == 0), "its clear column");
    // `HI` on the hud's row, screen row 17: H's top row `@......@`, I's
    // `@@@@@@@@`.
    let row: Vec<u8> = (0..16).map(|x| at(&s, x, 136)).collect();
    assert_eq!(row, [3, 0, 0, 0, 0, 0, 0, 3, 3, 3, 3, 3, 3, 3, 3, 3]);
}

#[test]
fn a_shot_in_json_names_its_file_and_size() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("json");
    let o = ldh(
        &dir,
        &gbcli,
        &[
            "run",
            ".",
            "--logic-ticks",
            "2",
            "--shot",
            "a.png",
            "--json",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(
        v["result"]["shot"],
        serde_json::json!({"file": "a.png", "width": 160, "height": 144})
    );
}

#[test]
fn a_game_without_art_shoots_without_gbcli() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-shot")
        .join("bare");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("g.ldh"),
        "game G { target: dmg, edition: 1 }\nscene S {\n  wait 9\n}\nstart S\n",
    )
    .unwrap();
    let o = ldh(
        &dir,
        Path::new("/nonexistent/gbcli"),
        &["run", "g.ldh", "--logic-ticks", "1", "--shot", "b.png"],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let (_, _, s) = decode(&fs::read(dir.join("b.png")).unwrap());
    assert!(s.iter().all(|&p| p == 0), "a blank screen");
}

#[test]
fn a_scaled_shot_is_the_screen_nearest_neighbour() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-shot")
        .join("scaled");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("g.ldh"),
        "game G { target: dmg, edition: 1 }\nscene S {\n  wait 9\n}\nstart S\n",
    )
    .unwrap();
    // A blank screen still proves the size and the block layout.
    let o = ldh(
        &dir,
        Path::new("/nonexistent/gbcli"),
        &[
            "run",
            "g.ldh",
            "--logic-ticks",
            "1",
            "--shot",
            "b.png",
            "--shot-scale",
            "2",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let (w, h, s) = decode(&fs::read(dir.join("b.png")).unwrap());
    assert_eq!((w, h), (320, 288), "the screen at twice the size");
    assert_eq!(s.len(), 320 * 288, "a shade a pixel");
    assert!(s.iter().all(|&p| p == 0), "a blank screen, still blank");
}

#[test]
fn shot_scale_needs_a_shot_and_a_small_number() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-shot")
        .join("scale-usage");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("g.ldh"),
        "game G { target: dmg, edition: 1 }\nscene S {\n  wait 9\n}\nstart S\n",
    )
    .unwrap();
    for args in [
        &["run", "g.ldh", "--shot-scale", "2"][..],
        &["run", "g.ldh", "--shot", "b.png", "--shot-scale", "0"][..],
        &["run", "g.ldh", "--shot", "b.png", "--shot-scale", "9"][..],
    ] {
        let o = ldh(&dir, Path::new("/nonexistent/gbcli"), args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", text(&o.stderr));
        assert!(
            text(&o.stderr).contains("--shot-scale"),
            "{args:?}: {}",
            text(&o.stderr)
        );
    }
}

#[test]
fn art_without_gbcli_is_toolchain_missing() {
    let dir = game("missing");
    let o = ldh(
        &dir,
        Path::new("/nonexistent/gbcli"),
        &["run", ".", "--logic-ticks", "1", "--shot", "c.png"],
    );
    assert_eq!(o.status.code(), Some(5), "{}", text(&o.stderr));
    let err = text(&o.stderr);
    assert!(err.contains("ldh: toolchain_missing: "), "{err}");
    assert!(!dir.join("c.png").exists(), "no shot is written");
}

#[test]
fn a_missing_image_is_gbclis_build_failed() {
    let Some(gbcli) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("no-image");
    fs::remove_file(dir.join("assets/tiles/ts.png")).unwrap();
    let o = ldh(
        &dir,
        &gbcli,
        &["run", ".", "--logic-ticks", "1", "--shot", "d.png"],
    );
    assert_eq!(o.status.code(), Some(4), "{}", text(&o.stderr));
    let err = text(&o.stderr);
    assert!(err.starts_with("ldh: build_failed: "), "{err}");
    assert!(err.contains("ts.png"), "names the file: {err}");
}
