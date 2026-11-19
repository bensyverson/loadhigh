//! Leaf U88aro (rulings ▸ Eighty-fourth round 6, Eighty-fifth round 1):
//! `ldh build`'s two cartridge layouts. The header names MBC5 alone by
//! default, MBC5 with RAM and battery only for a program that declares
//! `sram:` (its size from the setting), and ROM only for `rom: 32k`
//! (criterion Pna). A `rom: 32k` game that does not fit its 32 KB is
//! refused with D-ROM-32K-OVERFLOW and its sizes by section (code, tables,
//! tiles); one that saves never reaches the backend (D-NO-SAVE-RAM). The
//! builds need gbcli: without one they say so and pass.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_gb::{RomClass, RomUse, rom_use};

use crate::rv102_probes::gbcli;

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cartridge")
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

/// The cartridge type ($0147) and RAM size ($0149) of the ROM `ldh build`
/// wrote in `dir`.
fn header(dir: &Path) -> (u8, u8) {
    let bytes = fs::read(dir.join("g.gb")).expect("the built ROM");
    (bytes[0x147], bytes[0x149])
}

const BODY: &str = "var best: u8 = 0 saved\nscene Main {\n  wait press a\n  best += 1\n  goto Main\n}\nstart Main\n";

fn header_of(name: &str, manifest: &str) -> Option<(u8, u8)> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    // Only a game that declares `sram:` may save (D-NO-SAVE-RAM under
    // `rom: 32k`, D-SAVE-NEEDS-SRAM under MBC5).
    let body = if manifest.contains("sram:") {
        BODY.to_owned()
    } else {
        BODY.replace(" saved", "")
    };
    let (code, v, dir) = build(&bin, name, &format!("{manifest}\n{body}"));
    assert_eq!(code, Some(0), "{v}");
    Some(header(&dir))
}

#[test]
fn the_default_header_names_mbc5_and_no_ram() {
    if let Some(h) = header_of("mbc5", "game G { target: dmg, edition: 1 }") {
        assert_eq!(h, (0x19, 0x00));
    }
}

#[test]
fn sram_8192_names_mbc5_with_ram_and_battery_and_8_kib() {
    if let Some(h) = header_of("sram8", "game G { target: dmg, edition: 1, sram: 8192 }") {
        assert_eq!(h, (0x1B, 0x02));
    }
}

#[test]
fn sram_32768_names_32_kib_of_ram() {
    if let Some(h) = header_of("sram32", "game G { target: dmg, edition: 1, sram: 32768 }") {
        assert_eq!(h, (0x1B, 0x03));
    }
}

#[test]
fn rom_32k_names_rom_only_and_no_ram() {
    if let Some(h) = header_of("plain", "game G { target: dmg, edition: 1, rom: 32k }") {
        assert_eq!(h, (0x00, 0x00));
    }
}

/// The checker refuses a `rom: 32k` game that saves, so `ldh build` stops
/// at check_failed naming the code, before the backend.
#[test]
fn a_32k_game_that_saves_is_refused_with_its_code() {
    let src = format!("game G {{ target: dmg, edition: 1, rom: 32k }}\n{BODY}");
    let dir = scratch("saves");
    fs::write(dir.join("g.ldh"), src).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", "g.ldh", "--out", "g.gb", "--json"])
        .current_dir(&dir)
        .env("LDH_GBCLI", "/nonexistent/gbcli")
        .output()
        .unwrap();
    let v: serde_json::Value =
        serde_json::from_str(String::from_utf8_lossy(&out.stdout).trim()).unwrap();
    assert_eq!(out.status.code(), Some(4), "{v}");
    assert_eq!(v["error"]["code"], "check_failed", "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(msg.contains("D-NO-SAVE-RAM: var best is saved"), "{msg}");
}

/// A game of `scenes` scenes, each `steps` adds and waits long.
fn long_game(manifest: &str, scenes: usize, steps: usize) -> String {
    let mut s = format!("{manifest}\nvar x: u8 = 0\n");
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

/// The number after `prefix` in `msg`, its thousands commas dropped.
fn number_after(msg: &str, prefix: &str) -> u32 {
    let at = msg
        .find(prefix)
        .unwrap_or_else(|| panic!("{prefix:?} in {msg}"))
        + prefix.len();
    msg[at..]
        .split(|c: char| !c.is_ascii_digit() && c != ',')
        .next()
        .unwrap()
        .replace(',', "")
        .parse()
        .unwrap_or_else(|_| panic!("a number after {prefix:?} in {msg}"))
}

#[test]
fn a_32k_game_too_big_is_refused_with_its_sizes_by_section() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = long_game("game G { target: dmg, edition: 1, rom: 32k }", 4, 400);
    let (code, v, dir) = build(&bin, "too-big", &src);
    assert_eq!(code, Some(4), "{v}");
    assert_eq!(v["error"]["code"], "build_failed", "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(
        msg.starts_with("g.ldh:1:1: D-ROM-32K-OVERFLOW: the game takes "),
        "{msg}"
    );
    assert!(
        msg.contains(" bytes, past the 32,768 of rom: 32k: code "),
        "{msg}"
    );
    let total = number_after(msg, "the game takes ");
    let code_bytes = number_after(msg, ": code ");
    let tables = number_after(msg, ", tables ");
    let tiles = number_after(msg, ", tiles ");
    assert!(total > 32_768, "{msg}");
    assert_eq!(code_bytes + tables + tiles, total, "{msg}");
    assert!(code_bytes > tables, "{msg}");
    assert_eq!(
        v["error"]["remedy"],
        "shrink the largest; a rom: 32k cartridge has no banks to spill into"
    );
    assert!(!dir.join("g.gb").exists());
}

/// One script too big by itself is refused at its line, by the code's
/// second wording.
#[test]
fn a_32k_script_too_big_by_itself_is_refused_at_its_line() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = long_game("game G { target: dmg, edition: 1, rom: 32k }", 1, 1400);
    let (code, v, _) = build(&bin, "one-big", &src);
    assert_eq!(code, Some(4), "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(
        msg.starts_with("g.ldh:3: D-ROM-32K-OVERFLOW: S0.main takes at least "),
        "{msg}"
    );
    assert!(
        msg.ends_with(" bytes by itself, past the 32,768 of rom: 32k"),
        "{msg}"
    );
}

/// Under MBC5 the refusal is still the backend's, until it switches
/// banks, and now gives the same sizes by section.
#[test]
fn an_mbc5_game_too_big_gives_its_sizes_by_section_too() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = long_game("game G { target: dmg, edition: 1 }", 4, 400);
    let (code, v, _) = build(&bin, "too-big-mbc5", &src);
    assert_eq!(code, Some(5), "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(msg.contains("past the 32,768 of ROM0 and bank 1"), "{msg}");
    let total = number_after(msg, "the game's code and data take ");
    let parts = number_after(msg, "(code ")
        + number_after(msg, ", tables ")
        + number_after(msg, ", tiles ");
    assert_eq!(parts, total, "{msg}");
}

#[test]
fn sections_class_as_code_tables_or_tiles() {
    let class = |name: &str| ldh_gb::rom_class(name);
    assert_eq!(class("g.ldh:1:sprite tiles"), RomClass::Tiles);
    for t in [
        "g.ldh:1:sprite ball",
        "g.ldh:1:text",
        "g.ldh:1:map table",
        "g.ldh:1:map flags 0",
        "g.ldh:1:constant arrays",
        "g.ldh:1:constant records",
        "g.ldh:1:ring descriptors",
        "g.ldh:1:animation tables",
    ] {
        assert_eq!(class(t), RomClass::Tables, "{t}");
    }
    for c in [
        "g.ldh:3:S0.main",
        "g.ldh:71:Play walk",
        "runtime.asm:20:header",
        "queue.asm:58:drain",
        "g.ldh:1:start-up",
        "g.ldh:1:scene picture",
        "g.ldh:1:animation step",
        "g.ldh:1:sound",
        "g.ldh:9:text walk",
    ] {
        assert_eq!(class(c), RomClass::Code, "{c}");
    }
}

#[test]
fn rom_use_sums_the_rom_sections_of_a_map_by_class() {
    let map = "SUMMARY:\n\tROM0: 60 bytes used / 1 free\n\nROM0 bank #0:\n\tSECTION: $0100-$014f ($0050 bytes) [\"runtime.asm:20:header\"]\n\tSECTION: $0150-$015f ($0010 bytes) [\"g.ldh:1:sprite tiles\"]\n\t         $0150 = SpriteTiles\n\tSECTION: $0160-$0163 ($0004 bytes) [\"g.ldh:1:text\"]\n\tSECTION: $0000 ($0000 bytes) [\"g.ldh:5:S dispatch\"]\n\nROMX bank #1:\n\tSECTION: $4000-$4001 ($0002 bytes) [\"g.ldh:3:S.main\"]\n\nWRAM0 bank #0:\n\tSECTION: $c000-$c0ff ($0100 bytes) [\"g.ldh:1:state\"]\n\nHRAM bank #0:\n\tSECTION: $ff80-$ff80 ($0001 byte) [\"runtime.asm:52:hram\"]\n";
    assert_eq!(
        rom_use(map),
        Some(RomUse {
            code: 0x50 + 2,
            tables: 4,
            tiles: 0x10
        })
    );
    assert_eq!(rom_use(map).unwrap().total(), 0x50 + 2 + 4 + 0x10);
    assert_eq!(rom_use("SUMMARY:\n"), None);
}

/// The measuring build floats every section in ROMX banks, which only a
/// mapper switches, so it names MBC5 whatever the game's layout.
#[test]
fn the_measuring_build_names_mbc5() {
    let asm = "DEF CART_TYPE EQU $00\nSECTION \"g.ldh:1:start-up\", ROM0\n\tnop\n";
    let m = ldh_gb::measuring_asm(asm);
    assert!(m.starts_with("DEF CART_TYPE EQU $19\n"), "{m}");
}

/// rgblink's refusal of one section bigger than a 16 KB bank (a constant
/// array's data, say) is an overflow, not a compiler defect.
#[test]
fn a_section_bigger_than_a_bank_is_an_overflow() {
    let m = "the build failed with 1 error: Section \"g.ldh:1:constant arrays\" is bigger than the max size for that type: $4650 > $4000 (rgblink)";
    assert_eq!(
        ldh_gb::rom0_overflow(m),
        Some(ldh_gb::Rom0Overflow::Bank {
            section: "g.ldh:1:constant arrays".into(),
            bytes: 0x4650,
        })
    );
}

/// A game of `arrays` constant arrays of 250 bytes, each read by index.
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

/// Under MBC5 the constant arrays' one section past 16 KB is the
/// backend's honest refusal, with the game's bytes by class.
#[test]
fn an_mbc5_data_section_past_a_bank_is_refused_with_its_sizes() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let src = array_game("game G { target: dmg, edition: 1 }", 72);
    let (code, v, dir) = build(&bin, "big-arrays", &src);
    assert_eq!(code, Some(5), "{v}");
    assert_eq!(v["error"]["code"], "unsupported", "{v}");
    let msg = v["error"]["message"].as_str().unwrap();
    assert!(
        msg.starts_with("g.ldh:1: in constant arrays: this section takes 18,000 bytes, past the 16,384 one bank holds; the game's code and data take "),
        "{msg}"
    );
    let total = number_after(msg, "the game's code and data take ");
    let tables = number_after(msg, ", tables ");
    let parts = number_after(msg, "(code ") + tables + number_after(msg, ", tiles ");
    assert_eq!(parts, total, "{msg}");
    assert!(tables >= 18_000, "{msg}");
    assert!(!dir.join("g.gb").exists());
}
