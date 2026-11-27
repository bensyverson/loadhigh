//! Review rv259 of leaf aCwvdp (commit f073b0ac): a test's `sav "file"`
//! on both executors. Each probe runs the built `ldh` on a scratch
//! project, so the path a `sav` names is resolved as a user's is.
//!
//! What they pin: a `sav` before the game's first tick, damaged and
//! foreign save files the game then writes over, a slot that ends exactly
//! at the first bank's end, a 32 KiB `sram:`, and where the path is read
//! from (a test in a module file in a subfolder, `ldh test` run from three
//! places), all agreeing on the interpreter and the ROM.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ldh_ir::sav::{self, Image, Layout};

use crate::rv102_probes::gbcli;

const GAME_8K: &str = "game G { target: dmg, edition: 1, sram: 8192 }
var best: u16 = 0 saved
var seen: bool = false
var loaded: bool = false
scene S {
  if has_save(0) {
    loaded = restore(0)
  }
  on press a {
    best = best + 1
    save(0)
  }
  every frame {
    seen = has_save(0)
  }
}
start S
";

/// `typed`'s save memory with each saved var's record in slot 0 under
/// the layout it derives, every value `value` (padded to its length).
fn good_save(typed: &ldh_ir::ast::Program, value: u16) -> Vec<u8> {
    let records: Vec<sav::Record> = (typed.globals.iter())
        .filter(|g| g.saved)
        .filter_map(|g| {
            let len = sav::image_len(typed, &g.ty).ok()?;
            let tag = sav::tag(&g.name, &sav::type_form(typed, &g.ty));
            let mut v = value.to_le_bytes().to_vec();
            v.resize(usize::from(len), 0);
            Some((tag, v))
        })
        .collect();
    let lens: Vec<u16> = records.iter().map(|(_, b)| b.len() as u16).collect();
    let game = typed.game.as_ref().unwrap();
    let sram = game.sram.unwrap();
    let layout = Layout::of(sram, game.save_slots, &lens).unwrap();
    let mut img = Image::blank(sram);
    assert!(img.save(layout, 0, &records));
    img.bytes().to_vec()
}

/// `best`'s record tag in `typed`.
fn best_tag(typed: &ldh_ir::ast::Program) -> u16 {
    let g = typed.globals.iter().find(|g| g.name == "best").unwrap();
    sav::tag(&g.name, &sav::type_form(typed, &g.ty))
}

/// A header naming `slots` slots of `stride` bytes, slot 0 holding only
/// the end tag with its checksum, the rest `fill`.
fn header_with_empty_slot(slots: u8, stride: u16, fill: u8) -> Vec<u8> {
    let mut b = vec![fill; 8192];
    let [s0, s1] = stride.to_le_bytes();
    b[..8].copy_from_slice(&[b'L', b'D', b'H', b'S', sav::EDITION, slots, s0, s1]);
    let at = 8 + 2 * usize::from(slots);
    b[at] = 0;
    b[at + 1] = 0;
    let [c0, c1] = sav::checksum(&[0, 0]).to_le_bytes();
    b[8] = c0;
    b[9] = c1;
    b
}

fn typed_of(src: &str) -> ldh_ir::ast::Program {
    let parses = vec![ldh_syntax::check("g.ldh", src)];
    let checked = ldh_check::check(&parses);
    checked.runnable().expect("the game checks").clone()
}

/// A fresh scratch folder for probe `name`, with `files` written under it.
fn scratch(name: &str, files: &[(&str, Vec<u8>)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("rv259-{name}"));
    let _ = fs::remove_dir_all(&dir);
    for (path, bytes) in files {
        let p = dir.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }
    dir
}

fn ldh(cwd: &Path, args: &[&str], gbcli: Option<&Path>) -> (Option<i32>, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ldh"));
    cmd.args(args).current_dir(cwd);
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

/// Every test of `text` passed on both, none diverged.
fn all_agree(code: Option<i32>, text: &str, n: usize) {
    assert_eq!(code, Some(0), "{text}");
    let s = if n == 1 { "" } else { "s" };
    assert!(
        text.contains(&format!(
            "{n} test{s} on both: {n} pass, 0 fail, 0 diverged"
        )),
        "{text}"
    );
}

/// A `sav` before the first tick: the start scene's script, which runs in
/// that tick, finds the save on both.
#[test]
fn a_sav_before_the_first_tick_agrees_on_both() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let typed = typed_of(GAME_8K);
    let test = "test F \"sav first\" {\n  sav \"good.sav\"\n  tick 2\n  expect seen && loaded && best == 777\n}\n";
    let dir = scratch(
        "first",
        &[
            ("g.ldh", format!("{GAME_8K}{test}").into_bytes()),
            ("good.sav", good_save(&typed, 777)),
        ],
    );
    let (code, text) = ldh(&dir, &["test", "g.ldh", "--on", "both"], Some(&bin));
    all_agree(code, &text, 1);
}

/// Save files the game's own save never writes, loaded mid-run, then the
/// game saves over them (`on press a`), and a power cycle restores: each
/// side's `has_save`, `save` and `restore` read the same bytes alike.
/// Slot 0 ending exactly at the first bank's end is a good slot on both;
/// one byte further is none on both.
#[test]
fn foreign_and_damaged_save_files_agree_on_both_when_the_game_writes_over_them() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let typed = typed_of(GAME_8K);
    let tag = best_tag(&typed);
    // A good save whose `best` record is one byte long, under its own
    // derived layout: the header's, not this build's.
    let short = {
        let records = vec![(tag, vec![9u8])];
        let layout = Layout::of(8192, None, &[1]).unwrap();
        let mut img = Image::blank(8192);
        assert!(img.save(layout, 0, &records));
        img.bytes().to_vec()
    };
    // Each file, and whether slot 0 holds a good save in it.
    let files: Vec<(&str, Vec<u8>, bool)> = vec![
        ("zeros", vec![0u8; 8192], false),
        ("blank", vec![0xFFu8; 8192], false),
        (
            "huge",
            {
                let mut b = vec![0u8; 8192];
                b[..8].copy_from_slice(&[b'L', b'D', b'H', b'S', sav::EDITION, 255, 0xFF, 0xFF]);
                b
            },
            false,
        ),
        ("empty", header_with_empty_slot(1, 2, 0x00), true),
        ("edge", header_with_empty_slot(1, 8192 - 10, 0x00), true),
        ("past", header_with_empty_slot(1, 8192 - 9, 0x00), false),
        ("short", short, true),
    ];
    let mut src = GAME_8K.to_owned();
    let mut all = vec![];
    for (name, bytes, good) in &files {
        let seen = if *good { "seen" } else { "!seen" };
        src.push_str(&format!(
            "test {} \"{name}\" {{\n  tick 2\n  sav \"saves/{name}.sav\"\n  tick 2\n  expect {seen}\n  press a\n  tick 2\n  power_cycle\n  tick 3\n  expect loaded && best == 1\n  sav \"saves/{name}.sav\"\n  power_cycle\n  tick 3\n}}\n",
            name.to_uppercase()
        ));
        all.push((format!("saves/{name}.sav"), bytes.clone()));
    }
    let mut written: Vec<(&str, Vec<u8>)> =
        all.iter().map(|(p, b)| (p.as_str(), b.clone())).collect();
    written.push(("g.ldh", src.into_bytes()));
    let dir = scratch("foreign", &written);
    let (code, text) = ldh(&dir, &["test", "g.ldh", "--on", "both"], Some(&bin));
    all_agree(code, &text, files.len());
}

/// A 32 KiB `sram:`: the file is four banks, each poked at its offset,
/// and slot 0 in the first is found on both after a power cycle.
#[test]
fn a_32k_save_file_loads_on_both() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let game = GAME_8K.replace("sram: 8192", "sram: 32768");
    let typed = typed_of(&game);
    let mut bytes = good_save(&typed, 777);
    assert_eq!(bytes.len(), 32768);
    for b in &mut bytes[0x2000..] {
        *b = 0x5A;
    }
    let test = "test K \"32 KiB\" {\n  tick 2\n  sav \"good.sav\"\n  power_cycle\n  tick 2\n  expect seen && loaded && best == 777\n}\n";
    let dir = scratch(
        "32k",
        &[
            ("g.ldh", format!("{game}{test}").into_bytes()),
            ("good.sav", bytes),
        ],
    );
    let (code, text) = ldh(&dir, &["test", "g.ldh", "--on", "both"], Some(&bin));
    all_agree(code, &text, 1);
}

/// A test in a module file in a subfolder reads its `sav` from that
/// subfolder, not the game's main file's folder, whether `ldh test` names
/// the folder from outside it, `.` from inside it, or its absolute path.
#[test]
fn a_test_in_a_module_file_reads_its_sav_from_its_own_folder_from_any_cwd() {
    let main = GAME_8K;
    let typed = typed_of(main);
    let test = "test M \"module\" {\n  sav \"s.sav\"\n  tick 2\n  expect seen && loaded && best == 777\n}\n";
    let dir = scratch(
        "module",
        &[
            ("proj/main.ldh", main.as_bytes().to_vec()),
            ("proj/sub/t.ldh", test.as_bytes().to_vec()),
            ("proj/sub/s.sav", good_save(&typed, 777)),
            // A decoy beside the main file, which must not be read.
            ("proj/s.sav", vec![0u8; 8192]),
        ],
    );
    let abs = dir.join("proj");
    for (cwd, arg) in [
        (dir.clone(), "proj".to_owned()),
        (dir.join("proj"), ".".to_owned()),
        (std::env::temp_dir(), abs.to_string_lossy().into_owned()),
    ] {
        let (code, text) = ldh(&cwd, &["test", &arg], None);
        assert_eq!(code, Some(0), "{arg} from {}: {text}", cwd.display());
        assert!(text.contains("1 test: 1 pass"), "{text}");
    }
}

/// `ldh check` reads no `sav` file: one that names a missing file checks.
#[test]
fn ldh_check_reads_no_sav_file() {
    let test = "test T \"t\" {\n  sav \"nowhere/gone.sav\"\n}\n";
    let dir = scratch(
        "check",
        &[("g.ldh", format!("{GAME_8K}{test}").into_bytes())],
    );
    let (code, text) = ldh(&dir, &["check", "g.ldh"], None);
    assert_eq!(code, Some(0), "{text}");
}

/// An absolute `sav` path is refused at `ldh check` (rulings ▸
/// Hundred-twenty-eighth round 4, amending 07 Revision 1536, which read it
/// as given): a test that passes on one machine only is no checked-in test.
/// `ldh test` stops at the check, so the file is never read.
#[test]
fn an_absolute_sav_path_is_refused_at_check() {
    let typed = typed_of(GAME_8K);
    let elsewhere = scratch("abs-file", &[("good.sav", good_save(&typed, 777))]);
    let path = elsewhere.join("good.sav");
    let test = format!(
        "test A \"abs\" {{\n  sav {:?}\n  tick 2\n  expect loaded && best == 777\n}}\n",
        path.to_string_lossy()
    );
    let dir = scratch("abs", &[("g.ldh", format!("{GAME_8K}{test}").into_bytes())]);
    for (verb, want) in [("check", 1), ("test", 4)] {
        let (code, text) = ldh(&dir, &[verb, "g.ldh"], None);
        assert_eq!(code, Some(want), "{verb}: {text}");
        assert!(text.contains("D-SAV-ABSOLUTE"), "{verb}: {text}");
    }
}

/// `..` is allowed in a `sav` path, so games can share a fixtures folder.
#[test]
fn a_sav_path_may_climb_out_of_the_files_folder() {
    let typed = typed_of(GAME_8K);
    let test = "test A \"up\" {\n  sav \"../fixtures/good.sav\"\n  tick 2\n  expect loaded && best == 777\n}\n";
    let dir = scratch(
        "dotdot",
        &[
            ("game/g.ldh", format!("{GAME_8K}{test}").into_bytes()),
            ("fixtures/good.sav", good_save(&typed, 777)),
        ],
    );
    let (code, text) = ldh(&dir.join("game"), &["test", "g.ldh"], None);
    assert_eq!(code, Some(0), "{text}");
}

/// A test `in` a scene other than the start runs on that scene's own ROM;
/// its `power_cycle` swaps in the start scene's ROM, and the loaded save
/// is what the cartridge's RAM carries across the swap.
#[test]
fn a_sav_in_a_test_of_another_scene_carries_across_the_rom_swap() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let game = GAME_8K.replace(
        "start S\n",
        "scene T {\n  every frame {\n    seen = has_save(0)\n  }\n}\nstart S\n",
    );
    let typed = typed_of(&game);
    let test = "test I \"in T\" in T {\n  tick 2\n  sav \"good.sav\"\n  tick 2\n  expect seen\n  power_cycle\n  tick 2\n  expect seen && loaded && best == 777\n}\n";
    let dir = scratch(
        "in-scene",
        &[
            ("g.ldh", format!("{game}{test}").into_bytes()),
            ("good.sav", good_save(&typed, 777)),
        ],
    );
    let (code, text) = ldh(&dir, &["test", "g.ldh", "--on", "both"], Some(&bin));
    all_agree(code, &text, 1);
}

/// F1: a `sav` whose file cannot be read is an error row whose `code` is
/// `unsupported` (game.rs ▸ code_of's catch-all), the code 07 gives a
/// construct the interpreter does not run yet; the interpreter runs `sav`,
/// and the file is the run's input. Red until code_of names RunError::Sav.
#[test]
fn an_unreadable_sav_file_is_not_an_unsupported_construct() {
    let test = "test T \"t\" {\n  sav \"nowhere/gone.sav\"\n}\n";
    let dir = scratch(
        "code",
        &[("g.ldh", format!("{GAME_8K}{test}").into_bytes())],
    );
    let (code, text) = ldh(&dir, &["test", "g.ldh", "--json"], None);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("loads no save: cannot read"), "{text}");
    assert!(!text.contains("\"code\":\"unsupported\""), "{text}");
}
