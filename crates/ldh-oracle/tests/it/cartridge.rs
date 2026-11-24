//! Leaf U88aro, criterion MAs: a program declared `rom: 32k` builds to a
//! ROM whose header names no mapper and no RAM, gbcli links and runs it,
//! and it agrees with the interpreter at every tick boundary of a frozen
//! case, as the same program built for MBC5 does (built_roms.rs).

use ldh_oracle::compare;

use crate::built_roms::built_trace_of;
use crate::support::{case, interpret, program_source};

/// The cartridge type ($0147) and RAM size ($0149) of the ROM at `rom`.
fn header(rom: &std::path::Path) -> (u8, u8) {
    let bytes = std::fs::read(rom).expect("the built ROM");
    (bytes[0x147], bytes[0x149])
}

#[test]
fn a_32k_order_program_has_no_mapper_and_agrees_with_the_interpreter() {
    let c = case("das");
    let source = program_source(&c).replace(
        "game Das { target: dmg, edition: 1 }",
        "game Das { target: dmg, edition: 1, rom: 32k }",
    );
    assert!(source.contains("rom: 32k"), "the manifest moved");
    let test = "cartridge-32k";
    let (rom, scope, shaped) = match built_trace_of(test, &c, &source) {
        Ok(Some(built)) => built,
        Ok(None) => return,
        Err(e) => panic!("{e}"),
    };
    let v = compare(&interpret(&shaped, &source), &rom, &scope, "rom");
    assert!(v.fields > 0, "nothing compared");
    assert!(v.agrees(), "{v}");
    let built = workdir_rom(test, &c.name);
    assert_eq!(header(&built), (0x00, 0x00), "ROM only, no RAM");
    let size = std::fs::metadata(&built).unwrap().len();
    assert_eq!(size, 32 * 1024);
}

/// The same program with no `rom:` is MBC5 with no RAM, as before.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_order_program_with_no_rom_setting_is_mbc5_with_no_ram() {
    let c = case("das");
    let test = "cartridge-mbc5";
    match built_trace_of(test, &c, &program_source(&c)) {
        Ok(Some(_)) => {}
        Ok(None) => return,
        Err(e) => panic!("{e}"),
    }
    assert_eq!(header(&workdir_rom(test, &c.name)), (0x19, 0x00));
}

/// The ROM [`built_trace_of`] built for `case` under `test`, in the
/// folder support.rs ▸ workdir made for it.
fn workdir_rom(test: &str, case: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("ldh-oracle")
        .join(test)
        .join(case)
        .join(format!("{case}.gb"))
}
