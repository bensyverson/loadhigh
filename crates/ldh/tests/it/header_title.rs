//! The cartridge header's title in built ROMs (06 ▸ Banking ▸ The header's
//! title): `title:` or the `game` name uppercased, at $0134-$0142, padded
//! with zeros, and $0143, the CGB flag, left at zero, on every layout, with
//! a header checksum rgbfix computed over it. The cases need gbcli
//! (`LDH_GBCLI`); without one they say so and pass.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::rv102_probes::gbcli;

fn rom_of(name: &str, game: &str) -> Option<Vec<u8>> {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return None;
    };
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("header-title")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("g.ldh"),
        format!("{game}\nscene S {{\n  wait 1\n}}\nstart S\n"),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["build", "g.ldh", "--out", "g.gb"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    Some(fs::read(dir.join("g.gb")).unwrap())
}

/// The header's title bytes and CGB flag, with the header checksum held to
/// what the boot ROM computes.
fn assert_header(rom: &[u8], title: &str) {
    let mut want = [0u8; 16];
    want[..title.len()].copy_from_slice(title.as_bytes());
    assert_eq!(&rom[0x134..0x144], want, "{title}");
    let sum = rom[0x134..0x14D]
        .iter()
        .fold(0u8, |s, &b| s.wrapping_sub(b).wrapping_sub(1));
    assert_eq!(rom[0x14D], sum, "header checksum");
}

/// 15 characters, with the ones an assembler or its charmap could read as
/// its own.
#[test]
fn an_explicit_title_is_written_byte_for_byte() {
    let Some(rom) = rom_of(
        "explicit",
        r#"game G { target: dmg, edition: 1, title: "a\"b\\c\{d\}, $%;~Z" }"#,
    ) else {
        return;
    };
    assert_header(&rom, "a\"b\\c{d}, $%;~Z");
}

#[test]
fn the_fallback_is_the_name_on_each_layout() {
    for (name, settings, title) in [
        ("mbc5", "", "SPACEPIRATESOFT"),
        ("rom32k", ", rom: 32k", "SPACEPIRATESOFT"),
        ("sram", ", sram: 8192", "SPACEPIRATESOFT"),
    ] {
        let game = format!("game SpacePiratesOfTime {{ target: dmg, edition: 1{settings} }}");
        let Some(rom) = rom_of(name, &game) else {
            return;
        };
        assert_header(&rom, title);
    }
}
