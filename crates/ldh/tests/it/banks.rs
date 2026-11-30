//! Leaf GjOO2A (06 ▸ Banking; patterns.md Errata 100): `ldh build` banks
//! an MBC5 game past ROM0 and bank 1, and refuses one the plan cannot
//! place with D-ROM-OVERFLOW (08), naming the bank and its largest
//! contents. The builds need gbcli: without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("banks")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    // A session store of its own: without one gbcli walks up and finds an
    // enclosing checkout's.
    fs::create_dir_all(dir.join(".gbcli")).unwrap();
    dir
}

/// `ldh build --json` of `source` in a scratch folder: exit code, JSON
/// and the folder.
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

/// `steps` adds and waits, the body of a long script.
fn steps(n: usize) -> String {
    (0..n)
        .map(|i| format!("  x += {}\n  wait 1\n", i % 7 + 1))
        .collect()
}

/// One scene whose own script and its kind's script, which no other scene
/// runs, are each under a bank and together past one: they must share the
/// scene's bank, so the plan cannot place them.
fn crowded_scene(each: usize) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\nvar x: u8 = 0\nactor A 8x8 {{\n{}  loop {{ yield }}\n}}\nscene S0 {{\n  spawn A()\n{}  loop {{ yield }}\n}}\nstart S0\n",
        steps(each),
        steps(each)
    )
}

#[test]
fn a_scene_whose_scripts_pass_a_bank_is_d_rom_overflow() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, v, dir) = build(&bin, "crowded", &crowded_scene(400));
    assert_eq!(code, Some(4), "{v}");
    assert_eq!(v["error"]["code"], "build_failed", "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(
        msg.starts_with("g.ldh:1:1: D-ROM-OVERFLOW: bank 1 overflows by "),
        "{msg}"
    );
    assert!(msg.contains("S0.main ("), "{msg}");
    assert!(msg.contains("A.main ("), "{msg}");
    let remedy = v["error"]["remedy"].as_str().unwrap();
    assert!(remedy.contains("S0"), "{remedy}");
    // The advice that moves code out must not send a spawner the wrong
    // way: a proc that spawns is copied into each caller, and an `on hit`
    // costs code for every pair of pool slots (ldh help scripts, events).
    assert!(remedy.contains("a proc that spawns is copied"), "{remedy}");
    assert!(remedy.contains("pair of pool slots"), "{remedy}");
    assert!(!dir.join("g.gb").exists());
}

/// Two scenes, each with its own long script: each gets a bank of its
/// own, which its scene start switches in, so the scripts land in two
/// banks past bank 1's 16 KB together.
#[test]
fn an_mbc5_game_of_two_long_scenes_puts_them_in_two_banks() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\nvar x: u8 = 0\nscene S0 {{\n{}  goto S1\n}}\nscene S1 {{\n{}  goto S0\n}}\nstart S0\n",
        steps(400),
        steps(400)
    );
    let (code, v, dir) = build(&bin, "two", &src);
    assert_eq!(code, Some(0), "{v}");
    let sym = fs::read_to_string(dir.join("g.sym")).unwrap();
    let bank = |label: &str| {
        sym.lines()
            .find(|l| l.ends_with(&format!(" {label}")))
            .and_then(|l| l.split(':').next())
            .unwrap_or_else(|| panic!("{label} in {sym}"))
            .to_owned()
    };
    let (b0, b1) = (bank("S0_B0"), bank("S1_B0"));
    assert_ne!(b0, b1, "the two scenes' scripts share a bank");
    assert_ne!(b0, "00");
    assert_ne!(b1, "00");
}

/// A banked game's tileset is a unit the plan places in a switchable bank
/// (ldh-gb tilesets.rs), which ProgramInit maps around its copy into
/// video memory: the tiles are there when the game runs, though no
/// bank-1 code could reach them. Two long scenes force the banked
/// layout; the tileset is two 8x8 kinds, a solid black one and a solid
/// light gray one (leaf RqAfSP).
#[test]
fn a_banked_games_tileset_is_in_a_bank_and_loaded_at_power_on() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\nvar x: u8 = 0\ntiles ts (black, gray)\n\
         map m cell 8 legend {{ 'b': black, 'g': gray }} \"\"\"\nbgbg\n\"\"\"\n\
         scene S0 {{\n  map m\n{}  goto S1\n}}\nscene S1 {{\n{}  goto S0\n}}\nstart S0\n",
        steps(400),
        steps(400)
    );
    let dir = scratch("banked-tiles");
    fs::write(dir.join("g.ldh"), &src).unwrap();
    fs::create_dir_all(dir.join("assets/tiles")).unwrap();
    let shades: Vec<u8> = (0..8)
        .flat_map(|_| (0..16).map(|x| if x < 8 { 3 } else { 1 }))
        .collect();
    fs::write(
        dir.join("assets/tiles/ts.png"),
        ldh_assets::png::encode(16, 8, &shades),
    )
    .unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(args)
            .current_dir(&dir)
            .env("LDH_GBCLI", &bin)
            .output()
            .unwrap()
    };
    let o = run(&["build", "g.ldh", "--out", "g.gb"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let sym = fs::read_to_string(dir.join("g.sym")).unwrap();
    let bank = sym
        .lines()
        .find(|l| l.ends_with(" TilesetTiles0"))
        .and_then(|l| l.split(':').next())
        .unwrap_or_else(|| panic!("TilesetTiles0 in {sym}"));
    assert_ne!(bank, "00", "the tiles are in a switchable bank");
    let gb = |args: &[&str]| {
        Command::new(&bin)
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap()
    };
    let o = gb(&[
        "run",
        "g.gb",
        "--session",
        "banked-tiles",
        "--frames",
        "200",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // Background id 1 lies at $9010 (LCDC bit 4 clear).
    let o = gb(&["view", "memory", "$9010", "32", "--session", "banked-tiles"]);
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    // Tile 1 (kind 0) solid black, tile 2 (kind 1) not blank and not it.
    assert!(
        text.contains("ff ff ff ff ff ff ff ff"),
        "kind 0's tile is loaded: {text}"
    );
    assert!(
        !text.contains("00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00"),
        "kind 1's tile is not blank: {text}"
    );
}
