//! Review rv243's verb probes of commits 88c66d1e and 48770a9b: `ldh test`
//! hands a restore `ldh_ir::sav::save_glyphs`, which must hold every glyph
//! the ROM's save table numbers.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use ldh::*;
use ldh_help::ExitCode;

fn r(args: &[&str]) -> Output {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    run(&args)
}

fn game(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv243")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn gbcli() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LDH_GBCLI") {
        return Some(PathBuf::from(p));
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .map(|a| a.join("gbcli/target/debug/gbcli"))
        .find(|p| p.is_file())
}

/// A saved text whose hole is an enum: its record holds the member name's
/// glyphs, which no literal spells. The scene saves, clears and restores
/// it, then draws it; the test expects the name back.
const ENUM_HOLE: &str = r#"game Rv243EnumHole { target: dmg, edition: 1, sram: 8192 }
enum Mood { calm, wild }
var m: Mood = .wild
var t: text = "{m}" saved
scene S {
  clear(bg)
  save(0)
  t = ""
  restore(0)
  text t at (0, 0)
  loop { yield }
}
start S
test restores_name "a restored enum hole's name draws itself" in S {
  tick 3
  expect shown("wild")
}
"#;

/// rv243 F1 on the interpreter: the save writes `w`, `i`, `l`, `d`'s codes,
/// the host list holds none of them, so the restore is four blanks and the
/// test's `shown` fails, while the ROM's table numbers all four.
#[test]
#[ignore = "red probe: rv243 F1 (an enum hole's name glyphs restore as blanks on the interpreter)"]
fn an_enum_holes_name_restores_on_the_interpreter() {
    let dir = game("enum-interp");
    std::fs::write(dir.join("g.ldh"), ENUM_HOLE).unwrap();
    let o = r(&["test", dir.to_str().unwrap()]);
    assert_eq!(o.exit, ExitCode::Success, "{}{}", o.stdout, o.stderr);
    assert!(o.stdout.contains("1 test: 1 pass, 0 fail"), "{}", o.stdout);
}

/// The same program on both executors: they must agree.
#[test]
#[ignore = "red probe: rv243 F1 (the ROM restores an enum hole's name, the interpreter the blank)"]
fn an_enum_holes_name_restores_alike_on_both() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = game("enum-both");
    std::fs::write(dir.join("g.ldh"), ENUM_HOLE).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", ".", "--on", "both"])
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .expect("the ldh binary runs");
    let out = String::from_utf8_lossy(&o.stdout);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{out}{err}");
}
