//! `ldh check` says what `ldh build` will refuse (leaf `HoDzlT`; 07 ▸
//! Verbs ▸ `ldh check`): once the checker finds no error it lowers the
//! game, and a refusal is W-BUILD-REFUSES at the line, a warning, so the
//! exit does not change. Every warning here is held against `ldh build`,
//! which refuses before it needs gbcli.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ldh::check_build::line_span;
use ldh_check::{CheckOptions, SourceFile};

/// A `saved` array of text: the checker and the interpreter take it, and
/// the backend does not lower it (line 2).
const REFUSED: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var names: text[2] saved
scene S {
  loop { yield }
}
start S
";

const WARNING: &str = "g.ldh:2:1: warning[W-BUILD-REFUSES]: ldh build does not lower \
a `saved` var holding an array of text (05 ▸ Save/SRAM) yet, so it refuses this game; \
the interpreter runs it";

fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("check-build")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    for (file, text) in files {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().unwrap()).expect("a scratch directory");
        fs::write(path, text).unwrap();
    }
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let Output {
        status,
        stdout,
        stderr,
    } = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs");
    let text = |b| String::from_utf8(b).unwrap();
    (status.code().unwrap(), text(stdout), text(stderr))
}

/// The warning rows of `ldh check`'s text output.
fn warnings(out: &str) -> Vec<&str> {
    out.lines()
        .filter(|l| l.contains("W-BUILD-REFUSES"))
        .collect()
}

/// `ldh build` refuses the game at `path`, exit `code`, naming `part`.
fn build_refuses(dir: &Path, path: &str, code: i32, part: &str) {
    let (got, _, err) = ldh(dir, &["build", path, "--out", "refused.gb"]);
    assert_eq!(got, code, "{err}");
    assert!(err.contains(part), "{err}");
}

#[test]
fn a_game_the_build_refuses_is_warned_at_its_line() {
    let dir = scratch("refused", &[("g.ldh", REFUSED)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, 0, "a warning changes no exit: {out}");
    assert_eq!(warnings(&out), [WARNING], "{out}");
    assert!(
        out.contains(
            "  remedy: write it another way before ldh build; ldh run runs the game \
             on the interpreter meanwhile\n"
        ),
        "{out}"
    );
    build_refuses(
        &dir,
        "g.ldh",
        5,
        "g.ldh:2: the backend does not lower a `saved` var holding an array of text",
    );
    assert_eq!(ldh(&dir, &["run", "g.ldh", "--logic-ticks", "2"]).0, 0);
}

#[test]
fn a_game_that_builds_has_no_warning() {
    let built = REFUSED.replace("text[2]", "u8[2]");
    let dir = scratch("builds", &[("g.ldh", &built)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out.lines().count(), 1, "the rev row alone: {out}");
}

#[test]
fn deny_warnings_promotes_it() {
    let dir = scratch("deny", &[("g.ldh", REFUSED)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh", "--deny-warnings"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error[W-BUILD-REFUSES]"), "{out}");
}

#[test]
fn json_carries_it_among_the_warnings() {
    let dir = scratch("json", &[("g.ldh", REFUSED)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh", "--json"]);
    assert_eq!(code, 0, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        v["result"]["warnings"][0]["code"], "W-BUILD-REFUSES",
        "{out}"
    );
    assert_eq!(v["result"]["warnings"][0]["primary"]["line"], 2, "{out}");
}

/// A game the checker refuses is not lowered: the error stands alone.
#[test]
fn an_error_leaves_the_lowering_unsaid() {
    let broken = REFUSED.replace("loop { yield }", "loop { yield }\n  nope = 1");
    let dir = scratch("error", &[("g.ldh", &broken)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, 1, "{out}");
    assert_eq!(warnings(&out), Vec::<&str>::new(), "{out}");
}

/// A constant that cannot be computed is an error the checker's walk does
/// not give, and it stops the lowering's warning too.
#[test]
fn a_faulting_constant_leaves_the_lowering_unsaid() {
    let broken = format!("{REFUSED}fn zero() -> u8 {{\n  return 0\n}}\nlet N: u8 = 10 / zero()\n");
    let dir = scratch("faults", &[("g.ldh", &broken)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("D-LET-FAULTS"), "{out}");
    assert_eq!(warnings(&out), Vec::<&str>::new(), "{out}");
}

/// Another warning, promoted or not, does not hide this one.
#[test]
fn another_denied_warning_does_not_hide_it() {
    let two = format!("{REFUSED}actor A 8x8 {{}}\n");
    let dir = scratch("two", &[("g.ldh", &two)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh", "--deny-warnings"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("W-KIND-NEVER-SPAWNED"), "{out}");
    assert_eq!(warnings(&out).len(), 1, "{out}");
}

/// A file is checked as its folder's program, and the warning names the
/// sibling the refused line is in.
#[test]
fn a_siblings_line_is_named() {
    let dir = scratch(
        "sibling",
        &[
            (
                "game/main.ldh",
                "game P { target: dmg, edition: 1, sram: 8192 }\n\
                 scene S {\n  loop { yield }\n}\nstart S\n",
            ),
            ("game/saves.ldh", "var names: text[2] saved\n"),
        ],
    );
    let (code, out, _) = ldh(&dir, &["check", "game/main.ldh"]);
    assert_eq!(code, 0, "{out}");
    let w = warnings(&out);
    assert_eq!(w.len(), 1, "{out}");
    assert!(w[0].starts_with("game/saves.ldh:1:1: "), "{out}");
    build_refuses(&dir, "game", 5, "game/saves.ldh:1:");
}

/// A file with no `start` is lowered as `ldh build` lowers it.
#[test]
fn a_game_with_no_start_is_warned_as_build_refuses_it() {
    let text = REFUSED.replace("start S\n", "");
    let dir = scratch("no-start", &[("g.ldh", &text)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(warnings(&out), [WARNING], "{out}");
    build_refuses(&dir, "g.ldh", 5, "does not lower");
}

/// A std module checked by itself builds, so it has no warning.
#[test]
fn a_std_module_by_itself_has_no_warning() {
    let std = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ldh-std/std");
    for entry in fs::read_dir(std).unwrap() {
        let path = entry.unwrap().path();
        let (_, out, err) = ldh(Path::new("."), &["check", path.to_str().unwrap()]);
        assert_eq!(warnings(&out), Vec::<&str>::new(), "{out}{err}");
    }
}

/// A refusal of the whole program has no line: it stands at the manifest.
#[test]
fn a_refusal_with_no_line_stands_at_the_manifest() {
    let text = "// state past WRAM
game P { target: dmg, edition: 1 }
var a: u8[4100]
var b: u8[4100]
scene S {
  loop { yield }
}
start S
";
    let dir = scratch("no-line", &[("g.ldh", text)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, 0, "{out}");
    let w = warnings(&out);
    assert_eq!(w.len(), 1, "{out}");
    assert!(w[0].starts_with("g.ldh:2:1: "), "{out}");
    assert!(w[0].contains("overruns WRAM"), "{out}");
    build_refuses(&dir, "g.ldh", 5, "overruns WRAM");
}

/// A machine limit no later edition lowers is not said to be "yet": the
/// warning is build's own message, with build's own remedy.
#[test]
fn a_program_too_big_for_wram_gets_builds_words() {
    let text = "game P { target: dmg, edition: 1 }
var a: u8[3000]
var b: u8[3000]
scene S {
  text \"HI\" at (0, 0)
  loop { yield }
}
start S
";
    let dir = scratch("overrun", &[("g.ldh", text)]);
    let (code, out, _) = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(code, 0, "{out}");
    let w = warnings(&out);
    assert_eq!(w.len(), 1, "{out}");
    assert!(w[0].contains("ldh build refuses this game: "), "{out}");
    assert!(!w[0].contains(" yet"), "{out}");
    assert!(out.contains("  remedy: make room in WRAM"), "{out}");
    build_refuses(&dir, "g.ldh", 5, "make room in WRAM");
}

/// `ldh lint` and `ldh fix` check as `ldh check` does but do not lower.
#[test]
fn lint_and_fix_do_not_say_it() {
    let dir = scratch("others", &[("g.ldh", REFUSED)]);
    for verb in ["lint", "fix"] {
        let (_, out, err) = ldh(&dir, &[verb, "g.ldh"]);
        assert!(!out.contains("W-BUILD-REFUSES"), "{out}");
        assert!(!err.contains("W-BUILD-REFUSES"), "{err}");
    }
}

/// A std module's line has no file to open: the program's call of it is
/// named, and of two lines of the program's own, the refused one.
#[test]
fn a_called_from_place_takes_the_programs_own_line() {
    let sources = [SourceFile {
        name: "dir/g.ldh".into(),
        text: "a\n  b()  \nc\n".into(),
    }];
    let game = ldh::game::parse(&sources, &CheckOptions::default()).unwrap();
    let at =
        |place: &str| line_span(&sources, &game, place).map(|s| (s.line, s.col, s.start, s.end));
    let call = Some((2, 3, 4, 7));
    assert_eq!(at("dir/g.ldh:2"), call);
    assert_eq!(at("<std>:0 (called from dir/g.ldh:2)"), call);
    assert_eq!(at("std/draw.ldh:9 (called from dir/g.ldh:2)"), call);
    assert_eq!(at("dir/g.ldh:2 (called from dir/g.ldh:3)"), call);
    assert_eq!(at("<std>:0"), None);
    assert_eq!(at(""), None);
}
