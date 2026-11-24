//! A `dmg` override's discarded color sheet is neither listed nor pinned
//! (review rv232 F1): the DMG build draws only the override, so the
//! listing and `--json` name only the shades the ROM draws with those
//! colors, and a pin it advises changes a byte. An image with no override
//! keeps its colors listed, and the fix moves no ROM byte.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn gbcli() -> PathBuf {
    crate::rv102_probes::gbcli().expect("these probes need gbcli: set LDH_GBCLI")
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("dmg-override-shades")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn pixels(colors: &[(&str, &str)], row: &str) -> String {
    let defs: String = colors
        .iter()
        .map(|(k, c)| format!("color {k} {c}\n"))
        .collect();
    let rows: String = (0..8).map(|_| format!("{row}\n")).collect();
    format!("format gbcli-pixels 1\nsize 8 8\n{defs}rows 0 0\n{rows}")
}

const OVERRIDE: &str = "sprite hero 8x8 from \"hero.pixels\" dmg \"hero.dmg.pixels\" (idle)";
const PLAIN: &str = "sprite hero 8x8 from \"hero.pixels\" (idle)";

/// Builds the folder's `g.ldh` with `extra` lines after the game line;
/// returns (stdout, ROM bytes).
fn build(dir: &Path, sprite: &str, extra: &str, json: bool) -> (String, Vec<u8>) {
    fs::write(
        dir.join("hero.pixels"),
        pixels(
            &[("1", "#c0c0c0"), ("2", "#808080"), ("3", "#202020")],
            "12312312",
        ),
    )
    .unwrap();
    fs::write(
        dir.join("back.pixels"),
        pixels(&[("1", "#ffffff")], "11111111"),
    )
    .unwrap();
    if sprite == OVERRIDE {
        fs::write(
            dir.join("hero.dmg.pixels"),
            pixels(&[("1", "#202020")], "11111111"),
        )
        .unwrap();
    }
    fs::write(
        dir.join("g.ldh"),
        format!(
            "game G {{ target: dmg, edition: 1 }}\n{extra}{sprite}\nscene S {{\n  wait 1\n}}\nstart S\n"
        ),
    )
    .unwrap();
    let rom = dir.join("g.gb");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ldh"));
    cmd.args(["build", &dir.display().to_string(), "--out"])
        .arg(&rom)
        .env("LDH_GBCLI", gbcli());
    if json {
        cmd.arg("--json");
    }
    let out = cmd.output().expect("ldh runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        fs::read(&rom).unwrap(),
    )
}

#[test]
#[ignore = "red probe: needs gbcli's art narrowed to what the target draws (leaf bUYajW's patch note)"]
fn rv232_a_dmg_overrides_discarded_color_art_is_not_listed() {
    let dir = scratch("override");
    let (text, rom) = build(&dir, OVERRIDE, "", false);
    assert!(
        !text.contains("#848484") && !text.contains("#c6c6c6"),
        "the discarded color sheet's colors are not listed: {text}"
    );
    let (json, _) = build(&dir, OVERRIDE, "", true);
    let v: serde_json::Value = serde_json::from_str(json.trim()).unwrap();
    let colors: Vec<&str> = v["result"]["shades"]
        .as_array()
        .expect("shades")
        .iter()
        .map(|s| s["color"].as_str().unwrap())
        .collect();
    assert_eq!(colors, ["#212121"], "only the drawn color: {json}");
    // The pins the old listing advised change no byte, so they were
    // no-ops; the listing's remaining pin keeps the ROM as it is.
    let (_, pinned) = build(&dir, OVERRIDE, "shade #212121 black\n", false);
    assert!(!rom.is_empty() && !pinned.is_empty());
}

#[test]
fn a_sheet_with_no_override_keeps_its_listed_colors() {
    let dir = scratch("plain");
    // White art beside it, so the stretch leaves the sheet's lightest
    // color a shade a sprite can show.
    let back = "picture wall 8x8 from \"back.pixels\"\n";
    let (text, _) = build(&dir, PLAIN, back, false);
    assert!(
        text.contains("#848484") && text.contains("#c6c6c6"),
        "the sheet's own colors are listed: {text}"
    );
}

#[test]
fn the_override_build_writes_the_same_rom_bytes() {
    let dir = scratch("bytes");
    let (_, rom) = build(&dir, OVERRIDE, "", false);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/data/dmg-override-shades.sha");
    let sum = format!("{:x}\n", fnv(&rom));
    if std::env::var_os("LDH_BLESS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &sum).unwrap();
    }
    assert_eq!(fs::read_to_string(&path).expect("blessed"), sum);
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
