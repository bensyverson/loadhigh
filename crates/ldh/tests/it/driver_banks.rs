//! Leaf ZNHJmL (06 ▸ Banking, Revision 1431; patterns.md Errata 431):
//! `ldh build` of a banked game with songs puts hUGEDriver's code in the
//! bank its songs share, not ROM0, and the ROM plays them as the
//! interpreter does. The builds need gbcli: without one they say so and
//! pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const TUNE: &str = include_str!("song/tune.song");

/// A game past ROM0 and bank 1 by its tables, which plays `tune` in two
/// scenes, with a test that runs through both.
fn banked_song_game() -> String {
    let mut s = String::from("game G { target: dmg, edition: 1 }\nsong tune\n");
    for t in 0..34 {
        let values: Vec<String> = (0..256u32)
            .map(|k| ((t * 7_919 + k * 104_729 + 13) % 1_000_000_007).to_string())
            .collect();
        s.push_str(&format!("let T{t}: u32[256] = [{}]\n", values.join(", ")));
    }
    s.push_str("var i: u8 = 0\nvar g: u32 = 0\nvar n: u8 = 0\n");
    for (scene, next) in [("One", "Two"), ("Two", "One")] {
        s.push_str(&format!(
            "scene {scene} {{\n  music tune\n  n = 0\n  loop {{\n"
        ));
        for t in 0..34 {
            s.push_str(&format!("    g = T{t}[i]\n"));
        }
        s.push_str(&format!(
            "    i +%= 37\n    n += 1\n    if n == 40 {{ goto {next} }}\n    yield\n  }}\n}}\n"
        ));
    }
    s.push_str("start One\n\ntest M1 \"music through two scene changes\" {\n  tick 100\n}\n");
    s
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("driver_banks")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("assets/song")).unwrap();
    fs::create_dir_all(dir.join(".gbcli")).unwrap();
    dir
}

fn ldh(dir: &Path, bin: &Path, args: &[&str]) -> (Option<i32>, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    (o.status.code(), out)
}

/// The bank of `name` in a `.sym`.
fn bank(sym: &str, name: &str) -> Option<u16> {
    sym.lines().find_map(|l| {
        let (at, n) = l.split_once(' ')?;
        (n.trim() == name).then(|| u16::from_str_radix(at.split(':').next()?, 16).ok())?
    })
}

#[test]
fn a_banked_games_driver_shares_its_songs_bank_and_agrees() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("songs");
    fs::write(dir.join("g.ldh"), banked_song_game()).unwrap();
    fs::write(dir.join("assets/song/tune.song"), TUNE).unwrap();
    let (code, out) = ldh(&dir, &bin, &["build", "g.ldh", "--out", "g.gb"]);
    assert_eq!(code, Some(0), "{out}");
    let rom = fs::metadata(dir.join("g.gb")).unwrap().len();
    assert!(rom > 32 * 1024, "{rom} bytes: the game is banked");
    let sym = fs::read_to_string(dir.join("g.sym")).unwrap();
    let driver = bank(&sym, ldh_gb::hugedriver::DOSOUND).expect("the driver's tick");
    let song = bank(&sym, &ldh_ir::lir::Song::descriptor_of("tune")).expect("the song");
    assert_ne!(driver, 0, "the driver's code is out of ROM0");
    assert_eq!(driver, song, "the driver shares its song's bank");
    let (code, out) = ldh(&dir, &bin, &["test", "g.ldh", "--on", "both"]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("1 pass"), "{out}");
}
