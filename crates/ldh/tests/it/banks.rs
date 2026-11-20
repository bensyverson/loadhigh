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
    fs::create_dir_all(&dir).unwrap();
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
