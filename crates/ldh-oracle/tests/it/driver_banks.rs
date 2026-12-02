//! Leaf ZNHJmL (06 ▸ Banking, Revision 1431; patterns.md Errata 431):
//! hUGEDriver's code in a banked game. The driver is a source beside the
//! program's assembly, its code a `ROM0` section ("Sound Driver") the
//! assembly does not declare, so the plan reads it from the measuring
//! build's ROM0. The driver runs only with a song's bank mapped
//! (music.rs ▸ `MusicStart`, `MusicTick`), so when its code and every
//! song's data fit one bank together they share one (`Unit::Music`),
//! and ROM0 holds none of it; else the code stays in ROM0 and counts
//! against it. No gbcli: crates/ldh/tests/it/driver_banks.rs builds.

use ldh_gb::{BANK_BYTES, Banked, Place, Unit};
use ldh_ir::lir::{AsmSource, Program, Song, SongArt};

fn lowered(source: &str) -> Program {
    let parses = vec![ldh_syntax::check("p.ldh", source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"))
}

const SONGS: &str = r"game Songs { target: dmg, edition: 1 }
song tune
song theme
var n: u8 = 0
scene One {
  music tune
  loop {
    n +%= 1
    if n == 9 { goto Two }
    yield
  }
}
scene Two {
  music theme
  loop {
    n +%= 1
    yield
  }
}
start One
";

const DRIVER: u32 = 0x795;

/// A measuring build's `.map` of `banked`: its sections in one ROMX bank
/// at `size`'s bytes, each song's data at `song`'s, and the driver's code
/// in ROM0 when `driver`.
fn map(
    banked: &Banked,
    p: &Program,
    size: impl Fn(&str) -> u32,
    song: u32,
    driver: bool,
) -> String {
    let mut out = String::from("SUMMARY:\n\nROMX bank #1:\n");
    for line in banked.asm.lines().filter(|l| l.starts_with("SECTION ")) {
        if line.contains("WRAM") || line.contains("HRAM") {
            continue;
        }
        let name = line.split('"').nth(1).unwrap();
        out.push_str(&format!(
            "\tSECTION: $4000-$4000 (${:04x} bytes) [\"{name}\"]\n",
            size(name)
        ));
    }
    for s in &p.songs {
        out.push_str(&format!(
            "\tSECTION: $4000-$4000 (${song:04x} bytes) [\"{}\"]\n",
            Song::data_section_of(&s.name)
        ));
    }
    if driver {
        out.push_str(&format!(
            "\nROM0 bank #0:\n\tSECTION: $0507-$0c9b (${DRIVER:04x} bytes) [\"Sound Driver\"]\n"
        ));
    }
    out
}

/// The driver's code and both songs fit one bank: they share it, and
/// ROM0 holds as many bytes as it would with no driver.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_driver_and_every_song_share_a_bank_where_they_fit() {
    let p = lowered(SONGS);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, &p, |_| 50, 3_000, true)).unwrap();
    let Place::Bank(b) = plan.place(Unit::Music) else {
        panic!("the driver stays in ROM0: {plan:?}");
    };
    assert!(plan.used[usize::from(b)] >= DRIVER + 2 * 3_000, "{plan:?}");
    let none = ldh_gb::plan_banks(&p, &banked, &map(&banked, &p, |_| 50, 3_000, false)).unwrap();
    assert_eq!(plan.used[0], none.used[0], "ROM0 holds none of the driver");
}

/// The driver's code and the songs past one bank: the code stays in
/// ROM0, counted against it.
#[test]
fn a_driver_that_does_not_fit_beside_the_songs_stays_in_rom0() {
    let p = lowered(SONGS);
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let song = (BANK_BYTES - DRIVER) / 2 + 1;
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, &p, |_| 50, song, true)).unwrap();
    assert_eq!(plan.place(Unit::Music), Place::Rom0, "{plan:?}");
    let none = ldh_gb::plan_banks(&p, &banked, &map(&banked, &p, |_| 50, song, false)).unwrap();
    assert_eq!(plan.used[0], none.used[0] + DRIVER, "{plan:?}");
}

fn art(name: &str) -> SongArt {
    SongArt {
        name: name.into(),
        asm: format!(
            "; {name}\nSECTION \"{}\", ROMX\n{}::\n",
            Song::data_section_of(name),
            Song::descriptor_of(name)
        ),
        blob: Vec::new(),
    }
}

/// The placed build's sources: the driver's code and each song's data
/// pinned to the plan's bank for them, nothing else changed; with the
/// driver in ROM0, the sources as they were.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_placed_sources_pin_the_driver_and_the_songs_to_their_bank() {
    let p = lowered(SONGS);
    let sources = ldh_gb::hugedriver::sources(&p, &[art("tune"), art("theme")]).unwrap();
    let banked = ldh_gb::emit_measuring(&p).unwrap();
    let plan = ldh_gb::plan_banks(&p, &banked, &map(&banked, &p, |_| 50, 3_000, true)).unwrap();
    let Place::Bank(b) = plan.place(Unit::Music) else {
        panic!("{plan:?}");
    };
    let placed = ldh_gb::hugedriver::placed_sources(&p, &sources, &plan).unwrap();
    assert_eq!(placed.len(), sources.len());
    let text =
        |v: &[AsmSource], path: &str| v.iter().find(|s| s.path == path).unwrap().text.clone();
    let driver = text(&placed, "src/hUGEDriver.asm");
    assert!(driver.contains(&format!("SECTION \"Sound Driver\", ROMX, BANK[{b}]\n")));
    assert!(!driver.contains("SECTION \"Sound Driver\", ROM0"));
    assert_eq!(
        driver.replace(
            &format!("SECTION \"Sound Driver\", ROMX, BANK[{b}]\n"),
            "SECTION \"Sound Driver\", ROM0\n"
        ),
        text(&sources, "src/hUGEDriver.asm"),
        "one line changes"
    );
    for (i, name) in ["tune", "theme"].iter().enumerate() {
        let path = format!("src/song_{}_{name}.asm", i + 1);
        let want = format!(
            "SECTION \"{}\", ROMX, BANK[{b}]\n",
            Song::data_section_of(name)
        );
        assert!(text(&placed, &path).contains(&want), "{path}");
    }
    for path in ["include/hUGE.inc", "include/hardware.inc"] {
        assert_eq!(text(&placed, path), text(&sources, path));
    }
    let rom0 = ldh_gb::plan_banks(
        &p,
        &banked,
        &map(&banked, &p, |_| 50, (BANK_BYTES - DRIVER) / 2 + 1, true),
    )
    .unwrap();
    assert_eq!(
        ldh_gb::hugedriver::placed_sources(&p, &sources, &rom0).unwrap(),
        sources
    );
}
