//! hUGEDriver linked only when a program declares a `song` (leaf DnXay7;
//! project/2026-11-21-song-path.md ▸ Decisions 2; 04 §7a ▸ Music; 06 ▸
//! Memory layout): the vendored copy is gbcli's byte for byte, by the
//! sha256s its SOURCE gives; a song program assembles and links it and
//! its WRAM, with the song's own source, and exposes the calls and the
//! mute mask the runtime will use; a program with no song builds the ROM
//! it built before (no driver, no extra source, today's bytes).

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

const DRIVER_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ldh-gb/src/hugedriver");
const TUNE: &str = include_str!("song/tune.song");

/// SHA-256 (FIPS 180-4), for checking the vendored bytes without a
/// dependency.
fn sha256(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for (a, b) in h.iter_mut().zip(v) {
            *a = a.wrapping_add(b);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[test]
fn sha256_is_fips_180s() {
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

/// Each vendored file hashes to the sha256 SOURCE gives (gbcli's copy at
/// add8034, whose own SOURCE gives the same), and is what ldh-gb links.
#[test]
fn the_vendored_driver_is_gbclis_copy_byte_for_byte() {
    let source = std::fs::read_to_string(Path::new(DRIVER_DIR).join("SOURCE")).unwrap();
    assert!(
        source.contains("add8034b835ffeb668bdf3d22dfeb1f2dbfb6caa"),
        "SOURCE names the commit"
    );
    assert!(Path::new(DRIVER_DIR).join("LICENSE").is_file());
    let linked = ldh_gb::hugedriver::FILES;
    for (file, want) in [
        (
            "hUGEDriver.asm",
            "16870fd80f764e9d64aa098d5a7ebdc5d5d48033ca080a121a7d11c3e2e01d56",
        ),
        (
            "hUGE.inc",
            "fc9c768337328ffaf518beaa7cee0e212db6fcd12bfe2fca7df254213a6e77cd",
        ),
        (
            "hUGE_note_table.inc",
            "624d1364facea8e5deea26b15eff3f625ed19f22a3bae322790dc2bdac55099c",
        ),
    ] {
        let bytes = std::fs::read(Path::new(DRIVER_DIR).join(file)).unwrap();
        assert_eq!(sha256(&bytes), want, "{file}");
        assert!(
            source.contains(&format!("{file:<22}{want}")),
            "SOURCE gives {file}'s sha256"
        );
        let (_, text) = linked
            .iter()
            .find(|(path, _)| path.ends_with(&format!("/{file}")))
            .unwrap_or_else(|| panic!("ldh-gb links {file}"));
        assert!(text.as_bytes() == bytes, "{file} is linked as vendored");
    }
}

fn game(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("hugedriver")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join(".gbcli")).unwrap();
    for (path, text) in files {
        let p = d.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    d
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

const SONG_GAME: &str = "game G { target: dmg, edition: 1 }
song tune
song theme from \"music/theme.song\"
var n: u8 = 0
scene S {
  loop {
    n +%= 1
    yield
  }
}
start S
";

/// A `.sym` line's address for `name`, `BB:AAAA`.
fn sym(syms: &str, name: &str) -> Option<String> {
    syms.lines().find_map(|l| {
        let (at, n) = l.split_once(' ')?;
        (n.trim() == name).then(|| at.to_owned())
    })
}

#[test]
fn a_song_program_links_the_driver_its_ram_and_each_songs_source() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = game(
        "linked",
        &[
            ("g.ldh", SONG_GAME),
            ("assets/song/tune.song", TUNE),
            ("music/theme.song", TUNE),
        ],
    );
    let (code, out) = ldh(&d, &bin, &["build", "g.ldh"]);
    assert_eq!(code, Some(0), "{out}");
    let syms = std::fs::read_to_string(d.join("build/g.sym")).unwrap();
    for name in [
        ldh_gb::hugedriver::INIT,
        ldh_gb::hugedriver::DOSOUND,
        ldh_gb::hugedriver::MUTE_MASK,
        "song_tune",
        "song_theme",
    ] {
        assert!(sym(&syms, name).is_some(), "{name} is not in the .sym");
    }
    // The mute mask is in work RAM; the songs in ROM.
    let mask = sym(&syms, ldh_gb::hugedriver::MUTE_MASK).unwrap();
    assert!(
        mask.starts_with("00:c") || mask.starts_with("00:d"),
        "{mask}"
    );
    let map = std::fs::read_to_string(d.join("build/g.map")).unwrap();
    let line = map
        .lines()
        .find(|l| l.contains("[\"Playback variables\"]"))
        .unwrap_or_else(|| panic!("no driver RAM in the map:\n{map}"));
    let size = format!("(${:04X} bytes)", ldh_gb::hugedriver::WRAM_BYTES);
    assert!(line.contains(&size), "{line}");
}

#[test]
fn a_song_programs_budget_counts_the_drivers_ram_and_matches_its_map() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = game(
        "budget",
        &[
            ("g.ldh", SONG_GAME),
            ("assets/song/tune.song", TUNE),
            ("music/theme.song", TUNE),
        ],
    );
    let (r, map) = crate::cli_budget::budget_and_map(&bin, &d, "g.ldh", &[]);
    crate::cli_budget::assert_matches_map(&r, &map, "song game");
    let driver = r["wram"]["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["symbol"] == "hUGEDriver")
        .unwrap_or_else(|| panic!("no hUGEDriver among {}", r["wram"]));
    assert_eq!(
        driver["bytes"].as_u64(),
        Some(u64::from(ldh_gb::hugedriver::WRAM_BYTES))
    );
    assert_eq!(ldh_gb::hugedriver::WRAM_BYTES, 100);
}

fn lowered(src: &str) -> ldh_ir::lir::Program {
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    ldh_lower::lower(&checked).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_program_with_no_song_has_no_driver_source_and_no_driver_ram() {
    let src = SONG_GAME
        .replace("song tune\n", "")
        .replace("song theme from \"music/theme.song\"\n", "");
    let lir = lowered(&src);
    assert!(lir.songs.is_empty());
    assert_eq!(ldh_gb::hugedriver::sources(&lir, &[]), Ok(Vec::new()));
    let w = ldh_gb::wram_symbols(&lir);
    assert!(w.symbols.iter().all(|s| s.name != "hUGEDriver"), "{w:#?}");
}

#[test]
fn a_song_programs_sources_are_the_driver_and_each_song_in_declaration_order() {
    let lir = lowered(SONG_GAME);
    let names: Vec<&str> = lir.songs.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["tune", "theme"]);
    let art = |name: &str| ldh_ir::lir::SongArt {
        name: name.into(),
        asm: format!("; {name}\n"),
        blob: Vec::new(),
    };
    let sources = ldh_gb::hugedriver::sources(&lir, &[art("theme"), art("tune")]).unwrap();
    let paths: Vec<&str> = sources.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "src/hUGEDriver.asm",
            "include/hUGE.inc",
            "include/hUGE_note_table.inc",
            "include/hardware.inc",
            "src/song_1_tune.asm",
            "src/song_2_theme.asm",
        ]
    );
    assert_eq!(sources[4].text, "; tune\n");
    // A declared song the host converted no source for is a defect.
    assert!(ldh_gb::hugedriver::sources(&lir, &[art("tune")]).is_err());
}

/// A program with no song builds the ROM ldh-gb's assembly alone builds,
/// byte for byte: nothing is linked beside it.
#[test]
fn a_program_with_no_song_builds_todays_rom() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/programs/pong.ldh"
    );
    let d = game("no-song", &[]);
    let (code, out) = ldh(&d, &bin, &["build", path, "--out", "pong.gb"]);
    assert_eq!(code, Some(0), "{out}");
    let g = ldh::game::load(path, None).unwrap();
    let checked = ldh::game::check(path, &g).unwrap();
    let (_, asm) =
        ldh::build::lower_and_emit(&bin, path, &checked, &ldh_opt::Passes::all()).unwrap();
    let rom = d.join("alone.gb");
    ldh_gbcli::build_asm(&bin, &d.join("alone"), &asm, &rom).unwrap();
    assert!(
        std::fs::read(d.join("pong.gb")).unwrap() == std::fs::read(&rom).unwrap(),
        "pong's ROM changed"
    );
}

/// The vendored driver's one section line for its WRAM.
const FLOATING: &str = "SECTION \"Playback variables\", WRAM0\n";

/// The section type ldh-gb gives a WRAM section at `at`: WRAM0 below
/// `$D000`, else WRAMX bank 1.
fn pinned_at(at: u16) -> String {
    if at < 0xD000 {
        format!("SECTION \"Playback variables\", WRAM0[${at:04X}]\n")
    } else {
        format!("SECTION \"Playback variables\", WRAMX[${at:04X}], BANK[1]\n")
    }
}

fn empty_art(name: &str) -> ldh_ir::lir::SongArt {
    ldh_ir::lir::SongArt {
        name: name.into(),
        asm: format!("; {name}\n"),
        blob: Vec::new(),
    }
}

/// Leaf ce0yMA: the driver's WRAM section is pinned at the layout's
/// reserve (lir::Song::DRIVER_WRAM), the one line of the vendored text
/// that changes, so the linker never has to find a gap for it.
#[test]
fn the_drivers_wram_section_is_pinned_at_the_layouts_reserve() {
    let lir = lowered(SONG_GAME);
    let reserve = lir
        .memory
        .symbol(ldh_ir::lir::Song::DRIVER_WRAM)
        .expect("a reserve for the driver");
    assert_eq!(reserve.bytes, ldh_ir::lir::Song::DRIVER_WRAM_BYTES);
    let sources =
        ldh_gb::hugedriver::sources(&lir, &[empty_art("tune"), empty_art("theme")]).unwrap();
    let vendored = ldh_gb::hugedriver::FILES[0].1;
    assert_eq!(vendored.matches(FLOATING).count(), 1);
    assert_eq!(
        sources[0].text,
        vendored.replacen(FLOATING, &pinned_at(reserve.address), 1)
    );
}

/// The program's own assembly labels no reserve: the driver's pinned
/// section holds those bytes, and a `ds` there would overlap it.
#[test]
fn the_programs_assembly_labels_no_driver_reserve() {
    let lir = lowered(SONG_GAME);
    assert!(lir.memory.symbol(ldh_ir::lir::Song::DRIVER_WRAM).is_some());
    let asm = ldh_gb::emit(&lir).unwrap();
    let name = ldh_ir::lir::Song::DRIVER_WRAM;
    assert!(!asm.contains(&format!("{name}:")), "{name} is labeled");
    assert!(!asm.contains(&format!("hardware layer {name}")));
}

/// A song program whose layout holds no reserve is refused by name, not
/// left to float the driver's section.
#[test]
fn a_song_program_with_no_driver_reserve_is_refused_by_name() {
    let mut lir = lowered(SONG_GAME);
    let name = ldh_ir::lir::Song::DRIVER_WRAM;
    assert!(lir.memory.symbol(name).is_some());
    lir.memory.symbols.retain(|s| s.name != name);
    match ldh_gb::hugedriver::sources(&lir, &[empty_art("tune"), empty_art("theme")]) {
        Err(ldh_gb::EmitError::Lir(why)) => assert!(why.contains(name), "{why}"),
        other => panic!("{other:?}"),
    }
}

/// `ldh budget --wram` counts the driver once, as the layout's reserve.
#[test]
fn the_budget_counts_the_reserve_once() {
    let lir = lowered(SONG_GAME);
    assert!(lir.memory.symbol(ldh_ir::lir::Song::DRIVER_WRAM).is_some());
    let w = ldh_gb::wram_symbols(&lir);
    let driver: Vec<_> = w
        .symbols
        .iter()
        .filter(|s| s.name == "hUGEDriver")
        .collect();
    assert_eq!(driver.len(), 1, "{w:#?}");
    assert_eq!(driver[0].bytes, ldh_gb::hugedriver::WRAM_BYTES);
}

/// A song game whose state leaves WRAM0 no 100-byte gap (the RPG's case,
/// leaf ce0yMA): $C0C6–$C100 and $CFED–$D000 are WRAM0's only free bytes.
const FULL_WRAM0: &str = "game G { target: dmg, edition: 1 }
song tune
var pad: u8[180] = [for i in 0..180: 0]
var big: u8[3800] = [for i in 0..3800: 0]
var n: u8 = 0
scene S {
  loop {
    n +%= 1
    yield
  }
}
start S
";

/// Where the `.map` puts section `name`.
fn map_start(map: &str, name: &str) -> Option<u16> {
    let line = map
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("SECTION: $") && l.contains(&format!("[\"{name}\"]")))?;
    u16::from_str_radix(&line["SECTION: $".len()..][..4], 16).ok()
}

#[test]
fn a_song_game_whose_wram0_is_full_links_the_driver_at_its_reserve() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli");
        return;
    };
    let d = game(
        "full-wram0",
        &[("full.ldh", FULL_WRAM0), ("assets/song/tune.song", TUNE)],
    );
    let (code, out) = ldh(&d, &bin, &["build", "full.ldh"]);
    assert_eq!(code, Some(0), "{out}");
    let reserve = lowered(FULL_WRAM0)
        .memory
        .symbol(ldh_ir::lir::Song::DRIVER_WRAM)
        .cloned()
        .expect("a reserve");
    let map = std::fs::read_to_string(d.join("build/full.map")).unwrap();
    assert_eq!(
        map_start(&map, "Playback variables"),
        Some(reserve.address),
        "{map}"
    );
    let (r, map) = crate::cli_budget::budget_and_map(&bin, &d, "full.ldh", &[]);
    crate::cli_budget::assert_matches_map(&r, &map, "full WRAM0");
}
