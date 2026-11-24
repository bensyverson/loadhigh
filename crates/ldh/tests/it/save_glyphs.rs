//! The verbs' save glyphs (05 ▸ Save/SRAM, Revision 1365): `ldh run`
//! (`play.rs`) hands `RunOptions::save_glyphs` and `ldh test`
//! (`test_verb.rs`) its `Placement`'s, both `ldh_ir::sav::save_glyphs` of
//! the typed AST. A verb that hands none keeps every code, which for a
//! same-build save is the wrong glyph: a restored scalar past the BMP draws
//! its Private Use stand-in where the ROM draws the glyph, and a restored
//! named glyph becomes the blank, since only a list of glyphs spells its
//! code back (leaf `gkIazN`). These tests drive the verbs, so a reverted
//! host is red (review rv234's note: rv226's probe calls `sav::save_glyphs`
//! directly).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output as Run};

use ldh::*;
use ldh_help::ExitCode;

use crate::unit_png::decode;

/// `ldh` in-process, on `args`.
fn r(args: &[&str]) -> Output {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    run(&args)
}

/// A fresh folder for test `name`.
fn game(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("save-glyphs")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    dir
}

/// gbcli: `LDH_GBCLI`, else a sibling checkout's debug build.
fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

/// The ldh binary on `args` in `dir`, handed gbcli at `bin`.
fn ldh(dir: &Path, bin: &Path, args: &[&str]) -> Run {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .env("LDH_GBCLI", bin)
        .output()
        .expect("the ldh binary runs")
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

/// The shade at (`x`, `y`) of a 160-wide shot.
fn at(shades: &[u8], x: usize, y: usize) -> u8 {
    shades[y * 160 + x]
}

/// `ldh test` hands a restore the glyphs its texts show: the test saves a
/// scene field default's astral glyph, clears the text and restores it, and
/// the screen shows the glyph where a verb handing no glyphs would draw its
/// Private Use stand-in, which `shown` does not match. The test's own
/// `expect` is the verdict, so `ldh test` exits 0 only when the restore maps
/// back to the glyph.
#[test]
fn a_test_restores_a_saved_astral_glyph() {
    const TEXT: &str = r#"game SaveGlyphTest { target: dmg, edition: 1, sram: 8192 }
var t: text = "" saved
var show: bool = false
scene S {
  label: text = "\u{10001}"
  clear(bg)
  every frame {
    if show {
      text t at (0, 0)
    }
  }
}
start S
test restores_astral "a field default's restored glyph draws itself" in S {
  set show = true
  set t = label
  save(0)
  set t = ""
  tick 1
  restore(0)
  tick 1
  expect shown("\u{10001}")
}
"#;
    let dir = game("test");
    std::fs::write(dir.join("g.ldh"), TEXT).unwrap();
    let o = r(&["test", dir.to_str().unwrap()]);
    assert_eq!(o.exit, ExitCode::Success, "{}{}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("1 test: 1 pass, 0 fail"),
        "the test's `shown` holds:\n{}",
        o.stdout
    );
}

/// The typed list still restores a plain character's cell (leaf gkIazN):
/// the same round trip with characters, which the screen shows where a
/// restore that mapped nothing would leave blanks.
#[test]
fn a_test_restores_a_saved_plain_character() {
    const TEXT: &str = r#"game SavePlainTest { target: dmg, edition: 1, sram: 8192 }
var t: text = "" saved
var show: bool = false
scene S {
  label: text = "Hi"
  clear(bg)
  every frame {
    if show {
      text t at (0, 0)
    }
  }
}
start S
test restores_plain "a saved text's characters draw themselves" in S {
  set show = true
  set t = label
  save(0)
  set t = ""
  tick 1
  restore(0)
  tick 1
  expect shown("Hi")
}
"#;
    let dir = game("plain");
    std::fs::write(dir.join("g.ldh"), TEXT).unwrap();
    let o = r(&["test", dir.to_str().unwrap()]);
    assert_eq!(o.exit, ExitCode::Success, "{}{}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("1 test: 1 pass, 0 fail"),
        "the test's `shown` holds:\n{}",
        o.stdout
    );
}

/// `ldh test` restores a named glyph as itself (leaf gkIazN): the test
/// saves `\g{btn_a}Z`, clears the text and restores it, then draws it. The
/// interpreter's cells hold characters and no font's names reach it, so a
/// run without `display` does not draw a text holding a named glyph (draw.rs
/// ▸ `text_glyphs`) — where the blank the code restored as before would
/// draw a cell, and the `Z` after it. The test's own `expect` is the
/// verdict, so `ldh test` exits 0 only when `ldh test`'s host list mapped
/// the code back to the name.
#[test]
fn a_test_restores_a_saved_named_glyph_as_itself() {
    const TEXT: &str = r#"game SaveNamedTest { target: dmg, edition: 1, sram: 8192 }
var t: text = "\g{btn_a}Z" saved
var show: bool = false
scene S {
  clear(bg)
  every frame {
    if show {
      text t at (0, 0)
    }
  }
}
start S
test restores_named "a saved named glyph restores as itself" in S {
  set show = true
  save(0)
  set t = ""
  tick 1
  restore(0)
  tick 1
  expect !shown("Z")
}
"#;
    let dir = game("named");
    std::fs::write(dir.join("g.ldh"), TEXT).unwrap();
    let o = r(&["test", dir.to_str().unwrap()]);
    assert_eq!(o.exit, ExitCode::Success, "{}{}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("1 test: 1 pass, 0 fail"),
        "the test's `shown` holds:\n{}",
        o.stdout
    );
}

/// `ldh test` hands a restore the glyphs a test block's own `set` stores
/// (leaf esb4Vs): no scene code shows "Hi", so only the walk's reach into
/// the test's statements can map the codes back, and a verb that misses
/// them draws blanks where the test's `shown` expects the text.
#[test]
fn a_test_restores_a_glyph_only_a_test_stores() {
    const TEXT: &str = r#"game SaveTestStores { target: dmg, edition: 1, sram: 8192 }
var t: text = "" saved
var show: bool = false
scene S {
  clear(bg)
  every frame {
    if show {
      text t at (0, 0)
    }
  }
}
start S
test stores "a text only the test stores restores" in S {
  set show = true
  set t = "Hi"
  save(0)
  set t = ""
  tick 1
  restore(0)
  tick 1
  expect shown("Hi")
}
"#;
    let dir = game("test-stores");
    std::fs::write(dir.join("g.ldh"), TEXT).unwrap();
    let o = r(&["test", dir.to_str().unwrap()]);
    assert_eq!(o.exit, ExitCode::Success, "{}{}", o.stdout, o.stderr);
    assert!(
        o.stdout.contains("1 test: 1 pass, 0 fail"),
        "the test's `shown` holds:\n{}",
        o.stdout
    );
}

/// `ldh run --shot` hands the same list: a game whose start body saves a
/// kind's field default (an astral glyph), clears the text and restores it,
/// and draws it, shows the glyph's ink where a verb handing no glyphs draws
/// the Private Use stand-in, which the declared font has no glyph for and so
/// draws blank.
#[test]
fn a_run_shoots_a_restored_astral_glyph() {
    const FONT: &str = "name: talk\n\nu+0020:\n    ........\n    ........\n    ........\n    ........\n    ........\n    ........\n    ........\n    ........\n\nu+10001:\n    @@@@@@@@\n    @@@@@@@@\n    @@@@@@@@\n    @@@@@@@@\n    @@@@@@@@\n    @@@@@@@@\n    @@@@@@@@\n    @@@@@@@@\n";
    const TEXT: &str = r#"game SaveGlyphRun { target: dmg, edition: 1, sram: 8192 }
font talk fixed from "assets/fonts/talk.yaff"
actor P 8x8 {
  label: text = "\u{10001}"
}
var t: text = "" saved
scene S {
  clear(bg)
  spawn P
  t = P.label
  save(0)
  t = ""
  restore(0)
  text t at (0, 0) on bg font talk
  wait 1
  loop { yield }
}
start S
"#;
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("run");
    std::fs::write(dir.join("assets/fonts/talk.yaff"), FONT).unwrap();
    std::fs::write(dir.join("g.ldh"), TEXT).unwrap();
    let o = ldh(
        &dir,
        &bin,
        &["run", ".", "--logic-ticks", "2", "--shot", "out.png"],
    );
    assert_eq!(o.status.code(), Some(0), "{}", text(&o.stderr));
    let (w, h, s) = decode(&std::fs::read(dir.join("out.png")).unwrap());
    assert_eq!((w, h), (160, 144));
    assert!(
        (0..8).all(|y| (0..8).all(|x| at(&s, x, y) == 3)),
        "cell (0, 0) is the restored glyph's ink, not the blank"
    );
}
