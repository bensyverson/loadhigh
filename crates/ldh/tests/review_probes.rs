//! Review probes for e892511 (the `ldh` executable). Each test asserts the
//! behavior the review argues is correct, so it fails today; the ones that
//! need a ruling before they are the fix's red test say so.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CLEAN: &str = "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\nscene Play {\n  wait press a\n  count = count + 1\n  goto Play\n}\nstart Play\n";
const ERR: &str = "var hp: u8 = 30\nproc strike(dmg: u8) {\n  hp = hp - dmg\n}\n";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldh-review-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, rel: &str, text: &[u8]) {
    let p = dir.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, text).unwrap();
}

fn ldh_in(dir: &Path, args: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    let args: Vec<&std::ffi::OsStr> = args.iter().map(std::ffi::OsStr::new).collect();
    ldh_in(dir, &args)
}

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// DEFECT (high): main.rs reads argv with `std::env::args()`, which panics
/// on an argument that is not UTF-8 (exit 101 and a Rust panic message).
/// Rewritten to the leaf's ruling: a usage error, exit 2 (was 2 or 4).
#[cfg(unix)]
#[test]
fn a_non_utf8_argument_is_an_error_not_a_panic() {
    use std::os::unix::ffi::OsStrExt;
    let dir = scratch("argv");
    let arg = std::ffi::OsStr::from_bytes(b"\xff.ldh");
    let o = ldh_in(&dir, &[std::ffi::OsStr::new("check"), arg]);
    let err = s(&o.stderr);
    assert!(!err.contains("panicked"), "{err}");
    assert_eq!(o.status.code(), Some(2), "{err}");
    assert!(err.starts_with("ldh: bad_request: "), "{err}");
}

/// RULED (rulings > Twenty-eighth round 3): the lexer accepts a leading BOM.
/// That change is agent syn's (ldh-syntax); this stays red here until it
/// lands. The rev hashes the raw bytes, BOM included (tests/cli_flags.rs).
/// DEFECT (medium; the remedy needs a ruling): a clean program saved with a
/// UTF-8 byte-order mark (Windows editors) fails with D-SYNTAX at 1:1 whose
/// message quotes an invisible character: "unexpected `\u{feff}`".
#[test]
#[ignore = "waits for the lexer's BOM change (leaf ZBvfeb item 2, agent syn)"]
fn a_clean_program_with_a_bom_checks_clean() {
    let dir = scratch("bom");
    let mut text = b"\xef\xbb\xbf".to_vec();
    text.extend_from_slice(CLEAN.as_bytes());
    write(&dir, "g.ldh", &text);
    let o = ldh(&dir, &["check", "g.ldh"]);
    assert_eq!(o.status.code(), Some(0), "{}", s(&o.stdout));
}

/// DEFECT (low): an unreadable folder inside the game directory is reported
/// under the top directory's name (`noperm`), not the folder's.
#[cfg(unix)]
#[test]
fn an_unreadable_subfolder_is_named() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("noperm");
    write(&dir, "game/sub/a.ldh", CLEAN.as_bytes());
    let sub = dir.join("game/sub");
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o000)).unwrap();
    let o = ldh(&dir, &["check", "game"]);
    fs::set_permissions(&sub, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(o.status.code(), Some(4));
    assert!(s(&o.stderr).contains("game/sub"), "{}", s(&o.stderr));
}

/// DEFECT (low): `ldh check --help` lists exit 2 as "an unknown flag, or
/// more than one PATH", but a PATH that is a file not ending in .ldh is
/// exit 2 too (07 ▸ Verbs ▸ What the executable does today).
#[test]
fn check_help_exit_2_covers_a_file_that_is_not_ldh() {
    let dir = scratch("help2");
    write(&dir, "notes.txt", b"x");
    assert_eq!(ldh(&dir, &["check", "notes.txt"]).status.code(), Some(2));
    let page = s(&ldh(&dir, &["check", "--help"]).stdout);
    let line = page
        .lines()
        .find(|l| l.starts_with("  2  "))
        .expect("an exit 2 line");
    assert!(line.contains(".ldh"), "{line}");
}

/// RULED (rulings > Twenty-eighth round 3): a symlinked folder inside a game
/// is followed, with loop detection. Rewritten from "checked or named" to
/// checked, under the working-directory name of round 2 (`game/src/a.ldh`,
/// where the probe had the game-relative `src/a.ldh`).
#[cfg(unix)]
#[test]
fn a_symlinked_folder_in_a_game_is_checked_or_named() {
    let dir = scratch("symlink");
    write(&dir, "real/a.ldh", CLEAN.as_bytes());
    fs::create_dir_all(dir.join("game")).unwrap();
    std::os::unix::fs::symlink(dir.join("real"), dir.join("game/src")).unwrap();
    let o = ldh(&dir, &["check", "game"]);
    let out = s(&o.stdout) + &s(&o.stderr);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("rev game/src/a.ldh h-"), "{out}");
}

/// RULED (rulings > Twenty-eighth round 2): files are named relative to the
/// working directory. Kept as written, plus the name and the rev line.
/// Was: NEEDS A RULING (medium): one file gets two names. `ldh check game`
/// names it relative to the PATH (`src/bad.ldh`, as ldh-diag ▸ Span says),
/// which does not open from where the agent ran the command; `ldh check
/// game/src/bad.ldh` names it as typed. The rev line, which `fix --rev`
/// will key on per file, differs the same way.
#[test]
fn a_file_has_one_name_in_both_path_forms() {
    let dir = scratch("names");
    write(&dir, "game/main.ldh", CLEAN.as_bytes());
    write(&dir, "game/src/bad.ldh", ERR.as_bytes());
    let by_dir = s(&ldh(&dir, &["check", "game"]).stdout);
    let by_file = s(&ldh(&dir, &["check", "game/src/bad.ldh"]).stdout);
    let first = |t: &str| t.split(':').next().unwrap_or_default().to_owned();
    assert_eq!(first(&by_dir), first(&by_file), "{by_dir}\n{by_file}");
    assert_eq!(first(&by_dir), "game/src/bad.ldh");
    let rev = |t: &str| {
        t.lines()
            .find(|l| l.starts_with("rev game/src/bad.ldh "))
            .map(str::to_owned)
    };
    assert!(rev(&by_dir).is_some(), "{by_dir}");
    assert_eq!(rev(&by_dir), rev(&by_file));
}

/// RULED (rulings > Twenty-eighth round 2): gbcli's envelope on every verb.
/// Tightened from "stdout parses as JSON" to the envelope, with the text
/// error still on stderr, as gbcli prints an op's error.
/// Was: NEEDS A RULING (low): `ldh help --json` prints its errors as JSON on
/// stdout, "since the JSON is the result either way", but `ldh check
/// --json` prints a load or usage error as text on stderr with empty
/// stdout, so an agent parsing `--json` stdout gets nothing to parse.
#[test]
fn check_json_reports_a_load_error_as_json() {
    let dir = scratch("jsonerr");
    let o = ldh(&dir, &["check", "nosuch", "--json"]);
    assert_eq!(o.status.code(), Some(4));
    let line = s(&o.stdout);
    let v: serde_json::Value = serde_json::from_str(line.trim())
        .unwrap_or_else(|e| panic!("{e}: stdout {line:?}, stderr {:?}", s(&o.stderr)));
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "source_unreadable");
    assert_eq!(v["error"]["exit"], 4);
    assert!(
        s(&o.stderr).starts_with("ldh: source_unreadable: "),
        "{}",
        s(&o.stderr)
    );
}
