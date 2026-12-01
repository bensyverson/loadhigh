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

/// A file that does not check without its siblings is one `ldh build` takes
/// only as its folder, so the folder is lowered, and the warning names the
/// sibling the refused line is in.
#[test]
fn a_siblings_line_is_named() {
    let dir = scratch(
        "sibling",
        &[
            (
                "game/main.ldh",
                "game P { target: dmg, edition: 1, sram: 8192 }\n\
                 scene S {\n  names[0] = \"A\"\n  loop { yield }\n}\nstart S\n",
            ),
            ("game/saves.ldh", "var names: text[2] saved\n"),
        ],
    );
    let (code, out, _) = ldh(&dir, &["check", "game/main.ldh"]);
    assert_eq!(code, 0, "{out}");
    let w = warnings(&out);
    assert_eq!(w.len(), 1, "{out}");
    assert!(w[0].starts_with("game/saves.ldh:1:1: "), "{out}");
    build_refuses(&dir, "game/main.ldh", 4, "does not check");
    build_refuses(&dir, "game", 5, "game/saves.ldh:1:");
}

/// A file that checks alone is lowered alone, as `ldh build FILE` lowers
/// it: a sibling's refusal is the folder's, and is said of the folder.
#[test]
fn a_file_that_stands_alone_is_not_warned_for_a_sibling() {
    let main = REFUSED.replace("var names: text[2] saved\n", "");
    let dir = scratch(
        "alone",
        &[
            ("game/main.ldh", &main),
            ("game/saves.ldh", "var names: text[2] saved\n"),
        ],
    );
    let (code, out, err) = ldh(&dir, &["check", "game/main.ldh"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(warnings(&out), Vec::<&str>::new(), "{out}");
    assert!(out.contains("rev game/saves.ldh"), "still checked: {out}");
    let (_, out, _) = ldh(&dir, &["check", "game"]);
    assert_eq!(warnings(&out).len(), 1, "{out}");
    build_refuses(&dir, "game", 5, "game/saves.ldh:1:");
}

/// A file path spelled another way is still one of its folder's files, not
/// a file beside itself.
#[test]
fn a_file_spelled_another_way_is_read_once() {
    let dir = scratch(
        "spelled",
        &[
            ("game/main.ldh", REFUSED),
            ("game/a.ldh", "fn one() -> u8 {\n  return 1\n}\n"),
        ],
    );
    for spelled in ["game//main.ldh", "game/./main.ldh", "./game//main.ldh"] {
        let name = spelled.trim_start_matches("./");
        let (code, out, err) = ldh(&dir, &["check", spelled]);
        assert_eq!(code, 0, "{spelled}: {out}{err}");
        assert!(!out.contains("D-MEMBER-TWICE"), "{spelled}: {out}");
        let revs: Vec<&str> = out.lines().filter(|l| l.starts_with("rev ")).collect();
        assert_eq!(revs.len(), 2, "{spelled}: {out}");
        let w = warnings(&out);
        assert_eq!(w.len(), 1, "{spelled}: {out}");
        assert!(w[0].starts_with(&format!("{name}:2:1: ")), "{out}");
        build_refuses(&dir, spelled, 5, &format!("{name}:2:"));
        // `lint` and `fix` read the file's folder too: as the plain path.
        for verb in ["lint", "fix"] {
            let plain = ldh(&dir, &[verb, "game/main.ldh"]).0;
            let (code, out, err) = ldh(&dir, &[verb, spelled]);
            assert_eq!(code, plain, "{verb} {spelled}: {out}{err}");
            assert!(!out.contains("D-MEMBER-TWICE"), "{verb} {spelled}: {out}");
        }
    }
}

/// A file that checks alone and is itself refused is warned at its own
/// line, whatever its siblings hold, promoted by `--deny-warnings`.
#[test]
fn a_file_that_stands_alone_is_warned_at_its_own_line() {
    let dir = scratch(
        "alone-refused",
        &[
            ("game/a.ldh", "fn one() -> u8 {\n  return 1\n}\n"),
            ("game/main.ldh", REFUSED),
        ],
    );
    let (code, out, _) = ldh(&dir, &["check", "game/main.ldh", "--deny-warnings"]);
    assert_eq!(code, 1, "{out}");
    let w = warnings(&out);
    assert_eq!(w.len(), 1, "{out}");
    assert!(w[0].starts_with("game/main.ldh:2:1: error"), "{out}");
    build_refuses(&dir, "game/main.ldh", 5, "game/main.ldh:2:");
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

/// An actor's record fits a page: one past it is warned, whatever walks
/// its pool, and one of exactly a page is not.
#[test]
fn an_actor_record_past_a_page_is_warned() {
    let record = |cells: u16| {
        format!(
            "game P {{ target: dmg, edition: 1 }}
var n: u8 = 0
actor T 8x8 {{
  cells: u8[{cells}]
  loop {{ yield }}
}}
pool ts: T[2]
scene S {{
  spawn T(pos: (0, 0)) in ts
  loop {{
    if let t = ts.first {{ n = t.cells[0] }}
    yield
  }}
}}
start S
"
        )
    };
    let (fits, past) = (record(240), record(241));
    let dir = scratch(
        "record-page",
        &[("fits/g.ldh", &fits), ("past/g.ldh", &past)],
    );
    let (_, out, _) = ldh(&dir, &["check", "fits/g.ldh"]);
    assert_eq!(warnings(&out), Vec::<&str>::new(), "{out}");
    let (code, out, _) = ldh(&dir, &["check", "past/g.ldh"]);
    assert_eq!(code, 0, "{out}");
    let w = warnings(&out);
    assert_eq!(w.len(), 1, "{out}");
    assert!(w[0].contains("record of 257 bytes, past a page"), "{out}");
    build_refuses(&dir, "past/g.ldh", 5, "past a page");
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
