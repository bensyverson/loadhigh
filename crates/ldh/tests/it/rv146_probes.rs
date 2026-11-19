//! Review rv146 of commit 6e199e68 (leaf U88aro): `ldh build`'s cartridge
//! headers and the `rom: 32k` refusals. The builds need gbcli.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv146")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn build(bin: &Path, name: &str, source: &str) -> (Option<i32>, serde_json::Value, PathBuf) {
    let dir = scratch(name);
    fs::write(dir.join("g.ldh"), source).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", "g.ldh", "--out", "g.gb", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let v = serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    (out.status.code(), v, dir)
}

/// A program with no `game` manifest that keeps a `saved` var builds,
/// and its header names no save RAM: a ROM whose header names a cartridge
/// different from what the program asked for.
#[test]
#[ignore = "rv146 red probe: a manifest-less program that saves builds with no RAM in its header"]
fn a_manifest_less_program_that_saves_is_not_built_without_ram() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = "var best: u8 = 0 saved\nscene Main {\n  wait press a\n  best += 1\n  goto Main\n}\nstart Main\n";
    let (code, v, dir) = build(&bin, "no-manifest-saves", src);
    if code == Some(0) {
        let rom = fs::read(dir.join("g.gb")).unwrap();
        panic!(
            "built; header type ${:02X}, RAM ${:02X}: {v}",
            rom[0x147], rom[0x149]
        );
    }
}

/// A game of `arrays` constant arrays of 250 bytes, each read by index
/// (as crates/ldh/tests/it/cartridge.rs ▸ array_game).
fn array_game(manifest: &str, arrays: usize) -> String {
    let mut s = format!("{manifest}\nvar x: u8 = 0\nvar i: u8 = 0\n");
    for k in 0..arrays {
        let elems: Vec<String> = (0..250).map(|j| ((j * 7 + k) % 256).to_string()).collect();
        s.push_str(&format!("let T{k}: u8[250] = [{}]\n", elems.join(", ")));
    }
    s.push_str("scene S {\n  loop {\n    wait 1\n    i +%= 1\n");
    for k in 0..arrays {
        s.push_str(&format!("    if i < 250 {{ x = T{k}[i] }}\n"));
    }
    s.push_str("  }\n}\nstart S\n");
    s
}

/// A `rom: 32k` game with one section past 16 KB that fits 32 KB in all
/// builds: a cartridge with no mapper maps 32 KB flat.
#[test]
fn a_32k_game_with_one_section_past_a_bank_that_fits_builds() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = array_game("game G { target: dmg, edition: 1, rom: 32k }", 72);
    let (code, v, dir) = build(&bin, "32k-big-arrays-fit", &src);
    assert_eq!(code, Some(0), "{v}");
    let rom = fs::read(dir.join("g.gb")).unwrap();
    assert_eq!((rom[0x147], rom[0x149]), (0x00, 0x00));
}

/// A `rom: 32k` game past 32 KB whose tables are one section past 16 KB
/// is the cartridge's D-ROM-32K-OVERFLOW (exit 4), not the backend's
/// one-bank refusal (exit 5), which names banks a 32k cartridge lacks.
#[test]
#[ignore = "rv146 red probe: a too-big 32k game with a section past a bank gets the backend's refusal"]
fn a_32k_game_too_big_with_a_section_past_a_bank_is_d_rom_32k_overflow() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let src = array_game("game G { target: dmg, edition: 1, rom: 32k }", 124);
    let (code, v, dir) = build(&bin, "32k-big-arrays-past", &src);
    assert!(!dir.join("g.gb").exists(), "{v}");
    let msg = v["error"]["message"].as_str().unwrap_or_default();
    assert_eq!(code, Some(4), "{v}");
    assert!(msg.contains("D-ROM-32K-OVERFLOW"), "{msg}");
}
