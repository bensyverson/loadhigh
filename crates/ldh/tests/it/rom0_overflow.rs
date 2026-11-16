//! Leaf CcoFoi: until the backend switches banks (06 ▸ Banking, leaf
//! `U88aro`), a game whose code and data pass ROM0 and bank 1 (scripts in
//! bank 1, the rest in ROM0: patterns.md Errata 44, leaf nKrsTG) is refused
//! by name with its size and the limit, `unsupported` (exit 5), not relayed
//! as RGBDS's link error under `build_failed`, "a compiler defect". ldh-gb reads
//! RGBDS's refusal and the measuring build's `.map`; `ldh build` runs that
//! build only after a build failed so. The builds need gbcli: without one
//! they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_gb::{
    FIXED_BYTES, ROM0_BYTES, Rom0Overflow, Rom0Size, measuring_asm, rom_bytes_used, rom0_overflow,
    rom0_size,
};

use crate::rv102_probes::gbcli;

#[test]
fn rom0_is_16_kb_and_the_fixed_banks_32() {
    assert_eq!(ROM0_BYTES, 16_384);
    assert_eq!(FIXED_BYTES, 32_768);
}

/// Leaf nKrsTG: a script that bank 1 cannot hold beside the others is an
/// overflow too, since scripts go there (Errata 44).
#[test]
fn a_link_that_places_a_section_nowhere_in_bank_1_is_an_overflow() {
    let m = "the build failed with 1 error: Unable to place \"g.ldh:3:S0.main\" (ROMX section) in bank $01 (rgblink)";
    assert_eq!(
        rom0_overflow(m),
        Some(Rom0Overflow::Placement {
            section: "g.ldh:3:S0.main".into()
        })
    );
}

#[test]
fn a_link_that_places_a_section_nowhere_in_rom0_is_an_overflow() {
    let m = "the build failed with 1 error: Unable to place \"g.ldh:9:S2.main\" (ROM0 section) anywhere (rgblink)";
    assert_eq!(
        rom0_overflow(m),
        Some(Rom0Overflow::Placement {
            section: "g.ldh:9:S2.main".into()
        })
    );
}

#[test]
fn a_section_that_grew_too_big_is_an_overflow_with_its_size() {
    let m = "src/main.asm:42668: Section \"g.ldh:3:S.main\" grew too big (max size = 0x8000 bytes, reached 0xEE94) (rgbasm)";
    assert_eq!(
        rom0_overflow(m),
        Some(Rom0Overflow::Section {
            section: "g.ldh:3:S.main".into(),
            bytes: 0xEE94
        })
    );
}

#[test]
fn other_build_errors_are_no_overflow() {
    assert_eq!(
        rom0_overflow("src/main.asm:12: syntax error (rgbasm)"),
        None
    );
    // A ROMX section placed nowhere is banking's, not ROM0's.
    assert_eq!(
        rom0_overflow("Unable to place \"x\" (ROMX section) anywhere (rgblink)"),
        None
    );
}

#[test]
fn the_measuring_build_floats_every_rom0_and_bank_1_section_in_romx() {
    let asm = "SECTION \"g.ldh:1:start-up\", ROM0\n\tnop\nSECTION \"g.ldh:3:S.main\", ROMX, BANK[1]\n\tnop\nSECTION \"runtime.asm:20:header\", ROM0[$0100]\n\tnop\nSECTION \"g.ldh:1:state\", WRAM0[$C000]\n\tds 1\n";
    assert_eq!(
        measuring_asm(asm),
        "SECTION \"g.ldh:1:start-up\", ROMX\n\tnop\nSECTION \"g.ldh:3:S.main\", ROMX\n\tnop\nSECTION \"runtime.asm:20:header\", ROM0[$0100]\n\tnop\nSECTION \"g.ldh:1:state\", WRAM0[$C000]\n\tds 1\n"
    );
}

#[test]
fn the_rom_bytes_used_are_rom0s_and_romxs() {
    let map = "SUMMARY:\n\tROM0: 336 bytes used / 16048 free\n\tROMX: 49601 bytes used / 16 free in 4 banks\n\tWRAM0: 30 bytes used / 4066 free\n";
    assert_eq!(rom_bytes_used(map), Some(49_937));
    assert_eq!(rom_bytes_used("SUMMARY:\n\tWRAM0: 1 bytes used\n"), None);
}

/// Review rv121: the refusal says "past" only of a size past the limit,
/// now ROM0 and bank 1 (Errata 44). A placement failure measured within
/// them (fixed sections leaving no gap a section fits, or scripts that
/// bank 1 alone cannot hold) is not a size past the limit.
#[test]
fn only_a_size_past_the_fixed_banks_is_past_them() {
    assert_eq!(rom0_size(Some((32_769, true))), Rom0Size::Past(32_769));
    assert_eq!(rom0_size(Some((32_768, true))), Rom0Size::Within(32_768));
    assert_eq!(rom0_size(Some((16_385, true))), Rom0Size::Within(16_385));
    assert_eq!(rom0_size(Some((900, true))), Rom0Size::Within(900));
    assert_eq!(rom0_size(Some((40_000, false))), Rom0Size::AtLeast(40_000));
    assert_eq!(rom0_size(Some((32_768, false))), Rom0Size::Unknown);
    assert_eq!(rom0_size(None), Rom0Size::Unknown);
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rom0-overflow")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A game of `scenes` scenes, each `steps` adds and waits long.
fn long_game(scenes: usize, steps: usize) -> String {
    let mut s = String::from("game G { target: dmg, edition: 1 }\nvar x: u8 = 0\n");
    for n in 0..scenes {
        s.push_str(&format!("scene S{n} {{\n"));
        for i in 0..steps {
            s.push_str(&format!("  x += {}\n  wait 1\n", i % 7 + 1));
        }
        s.push_str(&format!("  goto S{}\n}}\n", (n + 1) % scenes));
    }
    s.push_str("start S0\n");
    s
}

/// `ldh build --json` of `source` in a scratch folder: exit code and JSON.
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

#[test]
fn a_game_whose_scenes_together_pass_rom0_is_refused_with_its_size() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, v, dir) = build(&bin, "together", &long_game(4, 400));
    assert_eq!(code, Some(5), "{v}");
    assert_eq!(v["error"]["code"], "unsupported", "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(msg.starts_with("the game's code and data take "), "{msg}");
    assert!(
        msg.contains(" bytes, past the 32,768 of ROM0 and bank 1"),
        "{msg}"
    );
    let n: u32 = msg["the game's code and data take ".len()..]
        .split(' ')
        .next()
        .unwrap()
        .replace(',', "")
        .parse()
        .unwrap();
    assert!(n > FIXED_BYTES, "{msg}");
    assert!(
        v["error"]["remedy"]
            .as_str()
            .unwrap()
            .contains("ldh run g.ldh")
    );
    assert!(!dir.join("g.gb").exists());
}

#[test]
fn a_script_too_big_by_itself_is_refused_at_its_line() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let (code, v, _) = build(&bin, "one", &long_game(1, 1400));
    assert_eq!(code, Some(5), "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(
        msg.starts_with("g.ldh:3: in S0.main: this code takes at least "),
        "{msg}"
    );
    assert!(msg.contains("past the 32,768 of ROM0 and bank 1"), "{msg}");
}
