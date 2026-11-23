//! Leaf aCwvdp: `ldh test` runs a test's `sav "file"` (07 ▸ `ldh test`).
//! The path is the string's value, resolved from the directory of the
//! file the statement is written in, not from where `ldh` runs; a file it
//! cannot read stops the test by name, with the path it tried. On the ROM
//! the same bytes go into the cartridge's save RAM through gbcli, so a
//! keys-only test that loads a save, good or damaged, mid-run or across a
//! power cycle, agrees on both. And the RPG's damaged-save fixture is the
//! RPG's own save with one byte flipped (`LDH_BLESS=1` rewrites it).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_ir::sav::{self, Image, Layout};

use crate::rv102_probes::gbcli;

const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192 }
var best: u16 = 0 saved
var seen: bool = false
var loaded: bool = false
scene S {
  if has_save(0) {
    loaded = restore(0)
  }
  every frame {
    seen = has_save(0)
  }
}
start S
";

const TEST: &str = "test T \"a loaded save is the save RAM, mid-run and across a power cycle\" {
  tick 2
  expect !seen && !loaded
  sav \"saves/good.sav\"
  tick 2
  expect seen && !loaded && best == 0
  sav \"saves/flipped.sav\"
  tick 2
  expect !seen
  power_cycle
  tick 2
  expect !seen && !loaded
  sav \"saves/good.sav\"
  power_cycle
  tick 2
  expect seen && loaded && best == 777
}
";

/// The save memory's bytes with each saved var's record in slot 0, under
/// the layout the program derives itself, each value from `value` given
/// the var's name and its record's length.
fn save_of(typed: &ldh_ir::ast::Program, value: impl Fn(&str, u16) -> Vec<u8>) -> Vec<u8> {
    let records: Vec<sav::Record> = (typed.globals.iter())
        .filter(|g| g.saved)
        .filter_map(|g| {
            let len = sav::image_len(typed, &g.ty).ok()?;
            let tag = sav::tag(&g.name, &sav::type_form(typed, &g.ty));
            Some((tag, value(&g.name, len)))
        })
        .collect();
    let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
    let game = typed.game.as_ref().expect("a game");
    let sram = game.sram.expect("save RAM");
    let layout = Layout::of(sram, game.save_slots, &lens).expect("a layout");
    let mut img = Image::blank(sram);
    assert!(img.save(layout, 0, &records));
    assert!(img.has_save(0));
    img.bytes().to_vec()
}

/// `bytes` with slot 0's first value byte flipped, so its checksum fails.
fn flip(mut bytes: Vec<u8>) -> Vec<u8> {
    let layout = Image::from_bytes(bytes.clone()).header_layout().unwrap();
    // A record is its tag and its length, two bytes each, then the value.
    let first_value = usize::from(layout.slot_at(0).unwrap()) + 4;
    bytes[first_value] ^= 0xFF;
    assert!(!Image::from_bytes(bytes.clone()).has_save(0));
    bytes
}

/// A project folder `proj/` under a fresh scratch folder: `g.ldh` (GAME
/// and `test`) and `saves/good.sav` and `saves/flipped.sav`. The scratch
/// folder, from which `ldh` runs as `ldh test proj/g.ldh`.
fn project(name: &str, test: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("test-sav-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("proj/saves")).unwrap();
    let parses = vec![ldh_syntax::check("g.ldh", GAME)];
    let checked = ldh_check::check(&parses);
    let typed = checked.runnable().expect("the game checks");
    let good = save_of(typed, |_, len| {
        let mut v = 777u16.to_le_bytes().to_vec();
        v.resize(usize::from(len), 0);
        v
    });
    fs::write(dir.join("proj/saves/good.sav"), &good).unwrap();
    fs::write(dir.join("proj/saves/flipped.sav"), flip(good)).unwrap();
    fs::write(dir.join("proj/g.ldh"), format!("{GAME}{test}")).unwrap();
    dir
}

fn ldh_test(dir: &Path, on: &str, gbcli: Option<&Path>) -> (Option<i32>, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ldh"));
    cmd.args(["test", "proj/g.ldh", "--on", on])
        .current_dir(dir);
    if let Some(bin) = gbcli {
        cmd.env("LDH_GBCLI", bin);
    }
    let out = cmd.output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.code(), text)
}

#[test]
fn a_sav_path_resolves_from_the_file_it_is_written_in() {
    let dir = project("interp", TEST);
    let (code, text) = ldh_test(&dir, "interp", None);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("1 test: 1 pass"), "{text}");
}

#[test]
fn a_sav_file_that_cannot_be_read_stops_its_test_naming_the_path_tried() {
    let dir = project("gone", "test T \"t\" {\n  sav \"saves/gone.sav\"\n}\n");
    let (code, text) = ldh_test(&dir, "interp", None);
    assert_eq!(code, Some(1), "{text}");
    let tried = Path::new("proj").join("saves/gone.sav");
    assert!(
        text.contains(&format!(
            "`sav \"saves/gone.sav\"` loads no save: cannot read {}: ",
            tried.display()
        )),
        "{text}"
    );
}

/// The ROM side loads the same bytes into the cartridge's save RAM
/// (gbcli's poke of `sram:`), so `has_save` there agrees tick by tick, and
/// the power cycle carries the loaded save into `restore`.
#[test]
fn a_sav_agrees_on_both() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = project("both", TEST);
    let (code, text) = ldh_test(&dir, "both", Some(&bin));
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("interp: pass, rom: pass"), "{text}");
    assert!(
        text.contains("1 test on both: 1 pass, 0 fail, 0 diverged"),
        "{text}"
    );
}

/// The RPG's R4 loads `fixtures/rpg-one-byte-flipped.sav` (beside
/// rpg.ldh), and R10 that and `fixtures/rpg-blank-save.sav`: the RPG's
/// save in slot 0, each saved var's record with its value bytes zero, and
/// in the flipped one that save with its first value byte flipped, so the
/// slot's checksum fails and CONTINUE is hidden. A change to the RPG's
/// saved vars changes the tags, so the fixtures follow it: `LDH_BLESS=1`
/// rewrites them.
#[test]
fn the_rpgs_save_fixtures_are_its_own_save_and_that_save_one_byte_flipped() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rpg = root.join("examples/rpg");
    let game = ldh::game::load(rpg.to_str().unwrap(), None).unwrap();
    let checked = ldh::game::check(rpg.to_str().unwrap(), &game).unwrap();
    let typed = checked.runnable().expect("the RPG checks");
    let blank = save_of(typed, |_, len| vec![0; usize::from(len)]);
    for (name, want) in [
        ("rpg-blank-save.sav", blank.clone()),
        ("rpg-one-byte-flipped.sav", flip(blank)),
    ] {
        let path = rpg.join("fixtures").join(name);
        if std::env::var_os("LDH_BLESS").is_some() {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, &want).unwrap();
        }
        let got = fs::read(&path).expect("the fixture (LDH_BLESS=1 writes it)");
        assert!(got == want, "{name} differs: run with LDH_BLESS=1");
    }
}
