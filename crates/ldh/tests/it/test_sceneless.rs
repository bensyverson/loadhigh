//! Leaf 8M6Q7r: `ldh test FILE --on rom|both` of a lone module file with no
//! scene (a game's other file, not its folder) refuses by name instead of
//! indexing the empty scene list; the same file still tests on the
//! interpreter alone and still builds.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::rv102_probes::gbcli;

const MODULE: &str = "\
game Demo { target: dmg, edition: 1 }
var n: u8 = 0
test Fine \"a count\" {
  expect n == 0
}
";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("test-sceneless")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    fs::write(dir.join("lib.ldh"), MODULE).unwrap();
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ldh"));
    c.args(args).current_dir(dir);
    if let Some(bin) = gbcli() {
        c.env("LDH_GBCLI", bin);
    }
    c.output().expect("the ldh binary runs")
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn refused(on: &str) {
    if gbcli().is_none() {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    }
    let dir = scratch(on);
    let o = ldh(&dir, &["test", "lib.ldh", "--on", on]);
    let text = err(&o);
    assert!(!text.contains("panicked"), "{text}");
    assert_eq!(o.status.code(), Some(2), "{text}");
    assert!(text.contains("lib.ldh"), "names the file: {text}");
    assert!(text.contains("no scene to start"), "says why: {text}");
    assert!(
        text.contains("pass the game's folder"),
        "says the way out: {text}"
    );
}

#[test]
fn on_rom_refuses_a_file_with_no_scene() {
    refused("rom");
}

#[test]
fn on_both_refuses_a_file_with_no_scene() {
    refused("both");
}

#[test]
fn the_interpreter_alone_still_reports_the_file() {
    let dir = scratch("interp");
    let o = ldh(&dir, &["test", "lib.ldh"]);
    assert!(!err(&o).contains("panicked"), "{}", err(&o));
}
