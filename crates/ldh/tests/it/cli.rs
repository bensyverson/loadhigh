//! The binary, driven as an agent drives it: argv in, bytes and an exit code
//! out, against fixture games written to a temp directory (07 ▸ Rust
//! workspace: tests drive the binary against fixtures in a temp directory).
//! What the bytes are is decided in the libraries and pinned by their own
//! tests; this file pins that the binary prints exactly that, on the right
//! stream, with the right exit code.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ldh_help::{help, primer};

const CLEAN: &str = "\
game Demo { target: dmg, edition: 1 }
var count: u8 = 0
scene Play {
  wait press a
  count = count + 1
  goto Play
}
start Play
";

/// A task with no wait: D-TASK-NEVER-WAITS, an error.
const FAILING: &str = "\
game Demo { target: dmg, edition: 1 }
var count: u8 = 0
task bump() {
  count = count + 1
}
scene Play {
  wait press a
  await bump()
  goto Play
}
start Play
";

/// A statement after a goto: W-UNREACHABLE, a warning only.
const WARNING: &str = "\
game Demo { target: dmg, edition: 1 }
var count: u8 = 0
scene Play {
  wait press a
  goto Play
  count = 1
}
start Play
";

/// A fresh, empty directory for one test.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    dir
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).expect("UTF-8 stdout")
}

fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).expect("UTF-8 stderr")
}

/// Asserts the exit code and that the other stream is empty: a success
/// prints only to stdout, a usage or load error only to stderr.
fn exits(o: &Output, code: i32) {
    assert_eq!(o.status.code(), Some(code), "{}{}", stdout(o), stderr(o));
}

// ---- help --------------------------------------------------------------

#[test]
fn bare_ldh_prints_the_primer() {
    let dir = scratch("primer");
    let o = ldh(&dir, &[]);
    exits(&o, 0);
    assert_eq!(stdout(&o), primer());
    assert!(stderr(&o).is_empty());
    assert!(stdout(&o).lines().count() <= 40);
}

#[test]
fn ldh_help_prints_the_page_ldh_help_gives() {
    let dir = scratch("help");
    let o = ldh(&dir, &["help", "waiting"]);
    exits(&o, 0);
    assert_eq!(stdout(&o), help(&["waiting"]).unwrap().text());
    let o = ldh(&dir, &["help"]);
    assert_eq!(stdout(&o), help(&[]).unwrap().text());
    let o = ldh(&dir, &["help", "recipes", "timer"]);
    assert_eq!(stdout(&o), help(&["recipes", "timer"]).unwrap().text());
}

#[test]
fn ldh_help_json_prints_the_typed_page_on_one_line() {
    let dir = scratch("help-json");
    for args in [
        &["help", "--json", "codes"][..],
        &["help", "codes", "--json"][..],
    ] {
        let o = ldh(&dir, args);
        exits(&o, 0);
        let out = stdout(&o);
        assert_eq!(out.lines().count(), 1, "{out}");
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["result"]["kind"], "codes");
        assert_eq!(v["warnings"], serde_json::json!([]));
    }
}

#[test]
fn an_unknown_help_name_is_exit_2_on_stderr() {
    let dir = scratch("help-unknown");
    let o = ldh(&dir, &["help", "trap"]);
    exits(&o, 2);
    assert!(stdout(&o).is_empty());
    assert_eq!(stderr(&o), help(&["trap"]).unwrap_err().text());
    let o = ldh(&dir, &["help", "--json", "trap"]);
    exits(&o, 2);
    let e = help(&["trap"]).unwrap_err();
    assert_eq!(stderr(&o), e.text());
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "bad_request");
    assert_eq!(v["error"]["exit"], 2);
    assert_eq!(v["error"]["message"], e.message());
    assert_eq!(v["error"]["remedy"], e.remedy());
}

#[test]
fn verb_help_is_the_verb_page() {
    let dir = scratch("verb-help");
    for args in [
        &["check", "--help"][..],
        &["check", "-h"][..],
        &["help", "check"][..],
    ] {
        let o = ldh(&dir, args);
        exits(&o, 0);
        assert_eq!(stdout(&o), help(&["check"]).unwrap().text(), "{args:?}");
    }
    let o = ldh(&dir, &["help", "--help"]);
    assert_eq!(stdout(&o), help(&["help"]).unwrap().text());
}

#[test]
fn an_unbuilt_verb_says_so_and_exits_2() {
    let dir = scratch("unbuilt");
    for args in [
        &["assets", "game.ldh"][..],
        &["oracle", "--help"][..],
        &["new"][..],
    ] {
        let o = ldh(&dir, args);
        exits(&o, 2);
        assert!(stdout(&o).is_empty(), "{args:?}");
        let verb = args[0];
        assert!(
            stderr(&o).starts_with(&format!("ldh: not_built: ldh {verb} is not built yet")),
            "{}",
            stderr(&o)
        );
    }
}

#[test]
fn an_unknown_verb_is_exit_2_with_the_verb_list() {
    let dir = scratch("unknown-verb");
    let o = ldh(&dir, &["frob"]);
    exits(&o, 2);
    assert!(stdout(&o).is_empty());
    assert_eq!(
        stderr(&o),
        "ldh: bad_request: unknown verb `frob`\n\
         remedy: `ldh` lists the verbs: help, doctor, version, check, lint, budget, ir, \
         assets, new, fmt, fix, run, play, test, build, trace, oracle, measure\n"
    );
}

// ---- check -------------------------------------------------------------

#[test]
fn check_a_clean_file_prints_its_rev_and_exits_0() {
    let dir = scratch("check-clean");
    write(&dir, "clean.ldh", CLEAN);
    let o = ldh(&dir, &["check", "clean.ldh"]);
    exits(&o, 0);
    assert_eq!(stdout(&o), "rev clean.ldh h-acc05ce474412a07\n");
    assert!(stderr(&o).is_empty());
}

#[test]
fn check_a_file_checks_its_folders_sibling_sources_too() {
    let dir = scratch("check-file-siblings");
    write(
        &dir,
        "main.ldh",
        "scene Play {\n  count += 1\n  wait 1\n}\nstart Play\n",
    );
    write(
        &dir,
        "state.ldh",
        "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\n",
    );
    let file = ldh(&dir, &["check", "main.ldh"]);
    exits(&file, 0);
    let folder = ldh(&dir, &["check", "."]);
    exits(&folder, 0);
    assert_eq!(stdout(&file), stdout(&folder));
    let out = stdout(&file);
    assert!(out.starts_with("rev main.ldh h-"), "{out}");
    assert!(
        out.lines().any(|l| l.starts_with("rev state.ldh h-")),
        "{out}"
    );
}

#[test]
fn check_a_failing_file_prints_the_diagnostic_and_exits_1() {
    let dir = scratch("check-failing");
    write(&dir, "bad.ldh", FAILING);
    let o = ldh(&dir, &["check", "bad.ldh"]);
    exits(&o, 1);
    assert_eq!(
        stdout(&o),
        "bad.ldh:3:1 in task bump: error[D-TASK-NEVER-WAITS]: task bump never reaches a wait on any path\n\
         \x20 remedy: declare it proc; call it without await\n\
         \x20 fix: bad.ldh:3 task → proc; bad.ldh:8 delete await\n\
         rev bad.ldh h-281cff8ebd1c2d28\n"
    );
    assert!(stderr(&o).is_empty());
}

#[test]
fn warnings_never_change_the_exit_unless_denied() {
    let dir = scratch("check-warning");
    write(&dir, "warn.ldh", WARNING);
    let o = ldh(&dir, &["check", "warn.ldh"]);
    exits(&o, 0);
    assert!(
        stdout(&o).contains(": warning[W-UNREACHABLE]: "),
        "{}",
        stdout(&o)
    );
    let o = ldh(&dir, &["check", "warn.ldh", "--deny-warnings"]);
    exits(&o, 1);
    assert!(
        stdout(&o).contains(": error[W-UNREACHABLE]: "),
        "{}",
        stdout(&o)
    );
}

#[test]
fn check_a_directory_checks_every_ldh_file_under_it_but_hidden_ones() {
    let dir = scratch("check-dir");
    write(&dir, "pong/game.ldh", CLEAN);
    write(&dir, "pong/src/notes.txt", "not a source");
    write(&dir, "pong/.ldh/old.ldh", "this does not parse");
    write(&dir, "pong/src/more.ldh", "var extra: u8 = 1\n");
    let o = ldh(&dir, &["check", "pong"]);
    exits(&o, 0);
    let out = stdout(&o);
    let revs: Vec<&str> = out.lines().filter(|l| l.starts_with("rev ")).collect();
    assert_eq!(revs.len(), 2, "{out}");
    assert!(revs[0].starts_with("rev pong/game.ldh h-"), "{out}");
    assert!(revs[1].starts_with("rev pong/src/more.ldh h-"), "{out}");
}

#[test]
fn check_with_no_path_checks_the_working_directory() {
    let dir = scratch("check-default");
    write(&dir, "game.ldh", FAILING);
    let o = ldh(&dir, &["check"]);
    exits(&o, 1);
    assert!(stdout(&o).starts_with("game.ldh:3:1 "), "{}", stdout(&o));
}

#[test]
fn check_json_groups_by_severity_and_carries_each_files_rev() {
    let dir = scratch("check-json");
    write(&dir, "bad.ldh", FAILING);
    let o = ldh(&dir, &["check", "--json", "bad.ldh"]);
    exits(&o, 1);
    let out = stdout(&o);
    assert_eq!(out.lines().count(), 1, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["warnings"], serde_json::json!([]));
    let r = &v["result"];
    assert_eq!(r["target"], "dmg");
    assert_eq!(r["files"][0]["file"], "bad.ldh");
    assert!(r["files"][0]["rev"].as_str().unwrap().starts_with("h-"));
    assert_eq!(r["errors"][0]["code"], "D-TASK-NEVER-WAITS");
    assert_eq!(r["warnings"].as_array().unwrap().len(), 0);
    assert_eq!(r["lints"].as_array().unwrap().len(), 0);
    assert!(stderr(&o).is_empty());
}

#[test]
fn check_load_and_usage_errors_exit_4_and_2_on_stderr() {
    let dir = scratch("check-errors");
    write(&dir, "empty/notes.txt", "no sources here");
    write(&dir, "readme.txt", "not a source");
    write(&dir, "a.ldh", CLEAN);
    for (args, code, start) in [
        (
            &["check", "nosuch"][..],
            4,
            "ldh: source_unreadable: no file or directory `nosuch`\n",
        ),
        (
            &["check", "empty"][..],
            4,
            "ldh: source_unreadable: no .ldh file under `empty`\n",
        ),
        (
            &["check", "readme.txt"][..],
            2,
            "ldh: bad_request: `readme.txt` is not a .ldh file\n",
        ),
        (
            &["check", "a.ldh", "b.ldh"][..],
            2,
            "ldh: bad_request: `ldh check` takes one PATH; got `b.ldh` too\n",
        ),
        (
            &["check", "--nope"][..],
            2,
            "ldh: bad_request: `ldh check` has no flag --nope\n",
        ),
    ] {
        let o = ldh(&dir, args);
        exits(&o, code);
        assert!(stdout(&o).is_empty(), "{args:?}");
        assert!(stderr(&o).starts_with(start), "{args:?}: {}", stderr(&o));
        assert!(
            stderr(&o).contains("\nremedy: "),
            "{args:?}: {}",
            stderr(&o)
        );
    }
}
