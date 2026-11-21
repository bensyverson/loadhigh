//! `ldh fix [PATH] [--only CODE]… [--all] [--dry-run] [--rev [FILE=]h-…]…
//! [--target T] [--json]` (07 ▸ Verbs; 08 ▸ `ldh fix`): the verb writes
//! what ldh-fix decided, prints its report and the new revs, keeps every
//! file under `--dry-run` and prints the diff instead, and refuses with
//! exit 3 when a file changed since its `--rev`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ldh::rev::rev;

const INOUT_AND_LET: &str = "\
record Car { speed: u8 = 0 }
proc rev(inout car: Car) { car.speed += 1 }
proc go() {
  var me: Car = Car()
  rev(me)
  let x: u8 = 1
  x = 2
}
";

const FIXED: &str = "\
record Car { speed: u8 = 0 }
proc rev(inout car: Car) { car.speed += 1 }
proc go() {
  var me: Car = Car()
  rev(&me)
  var x: u8 = 1
  x = 2
}
";

const LET: &str = "proc f() {\n  let x: u8 = 1\n  x = 2\n}\n";
const STRING: &str = "var s: string = \"hi\"\n";

/// A fresh folder of its own for one test, holding `files`.
fn workdir(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldh-fix-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        let path = dir.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn exits(o: &Output, code: i32) {
    assert_eq!(o.status.code(), Some(code), "{}{}", stdout(o), stderr(o));
}

fn read(dir: &Path, file: &str) -> String {
    fs::read_to_string(dir.join(file)).unwrap()
}

#[test]
fn fix_writes_the_fixes_and_prints_each_edit_and_the_new_rev() {
    let dir = workdir("writes", &[("a.ldh", INOUT_AND_LET)]);
    let o = ldh(&dir, &["fix"]);
    exits(&o, 0);
    assert_eq!(read(&dir, "a.ldh"), FIXED);
    assert_eq!(
        stdout(&o),
        format!(
            "a.ldh:5:7 insert & (D-INOUT-UNMARKED)\na.ldh:6 let → var (D-LET-REASSIGNED)\n\
             rev a.ldh {}\n",
            rev(FIXED.as_bytes())
        )
    );
    let again = ldh(&dir, &["check"]);
    exits(&again, 0);
}

#[test]
fn dry_run_prints_the_diff_and_writes_nothing() {
    let dir = workdir("dry", &[("a.ldh", LET)]);
    let o = ldh(&dir, &["fix", "--dry-run", "a.ldh"]);
    exits(&o, 0);
    assert_eq!(read(&dir, "a.ldh"), LET);
    assert_eq!(
        stdout(&o),
        "a.ldh:2 let → var (D-LET-REASSIGNED)\n--- a.ldh\n+++ a.ldh\n@@ -1,4 +1,4 @@\n \
         proc f() {\n-  let x: u8 = 1\n+  var x: u8 = 1\n   x = 2\n }\n"
    );
}

#[test]
fn a_refused_fix_keeps_its_file_and_says_why() {
    let dir = workdir("refused", &[("a.ldh", "var s: u8 = None\n")]);
    let o = ldh(&dir, &["fix"]);
    exits(&o, 0);
    assert_eq!(read(&dir, "a.ldh"), "var s: u8 = None\n");
    assert_eq!(
        stdout(&o),
        "a.ldh:1 None → none (D-UNKNOWN-NAME) skipped: would introduce D-TYPE-MISMATCH\n"
    );
}

#[test]
fn without_all_a_suggestion_is_left_with_the_hint() {
    let dir = workdir("hint", &[("a.ldh", STRING)]);
    let o = ldh(&dir, &["fix"]);
    exits(&o, 0);
    assert_eq!(read(&dir, "a.ldh"), STRING);
    assert_eq!(
        stdout(&o),
        "1 suggestion not applied; ldh fix --all applies it\n"
    );
}

#[test]
fn all_applies_the_suggestion() {
    let dir = workdir("all", &[("a.ldh", STRING)]);
    let o = ldh(&dir, &["fix", "--all"]);
    exits(&o, 0);
    assert_eq!(read(&dir, "a.ldh"), "var s: text = \"hi\"\n");
}

#[test]
fn only_applies_its_codes_fixes_alone() {
    let dir = workdir("only", &[("a.ldh", INOUT_AND_LET)]);
    let o = ldh(&dir, &["fix", "--only", "D-LET-REASSIGNED"]);
    exits(&o, 0);
    assert_eq!(read(&dir, "a.ldh"), INOUT_AND_LET.replace("let x", "var x"));
}

#[test]
fn only_refuses_a_code_that_is_none_or_has_no_edit() {
    let dir = workdir("only-bad", &[("a.ldh", LET)]);
    for (code, says) in [
        ("D-NOPE", "D-NOPE is no code"),
        ("D-LOOP-UNBOUNDED", "D-LOOP-UNBOUNDED carries no fix"),
    ] {
        let o = ldh(&dir, &["fix", "--only", code]);
        exits(&o, 2);
        assert!(stderr(&o).contains(says), "{}", stderr(&o));
    }
    assert_eq!(read(&dir, "a.ldh"), LET);
}

#[test]
fn fixes_every_file_of_a_game_folder() {
    let car = "record Car { speed: u8 = 0 }\nproc rev(inout car: Car) { car.speed += 1 }\n";
    let go = "proc go() {\n  var me: Car = Car()\n  rev(me)\n}\n";
    let dir = workdir(
        "folder",
        &[
            ("game/car.ldh", car),
            ("game/go.ldh", go),
            ("game/let.ldh", LET),
        ],
    );
    let o = ldh(&dir, &["fix", "game"]);
    exits(&o, 0);
    assert_eq!(read(&dir, "game/car.ldh"), car);
    assert_eq!(read(&dir, "game/go.ldh"), go.replace("rev(me)", "rev(&me)"));
    assert_eq!(read(&dir, "game/let.ldh"), LET.replace("let", "var"));
    let out = stdout(&o);
    assert!(
        out.contains("game/go.ldh:3:7 insert & (D-INOUT-UNMARKED)\n"),
        "{out}"
    );
    assert!(out.contains("rev game/go.ldh h-"), "{out}");
    assert!(out.contains("rev game/let.ldh h-"), "{out}");
    assert!(!out.contains("rev game/car.ldh"), "{out}");
}

#[test]
fn rev_of_the_file_as_it_is_lets_the_fix_through() {
    let dir = workdir("rev-ok", &[("a.ldh", LET)]);
    let r = rev(LET.as_bytes());
    let o = ldh(&dir, &["fix", "a.ldh", "--rev", &r]);
    exits(&o, 0);
    assert_eq!(read(&dir, "a.ldh"), LET.replace("let", "var"));
}

#[test]
fn a_file_changed_since_its_rev_is_exit_3_and_nothing_is_written() {
    let dir = workdir("rev-stale", &[("a.ldh", LET), ("b.ldh", INOUT_AND_LET)]);
    let stale = rev(b"proc f() {}\n");
    let o = ldh(&dir, &["fix", "--rev", &format!("a.ldh={stale}")]);
    exits(&o, 3);
    assert!(
        stderr(&o).starts_with("ldh: rev_mismatch: a.ldh changed since"),
        "{}",
        stderr(&o)
    );
    assert_eq!(read(&dir, "a.ldh"), LET);
    assert_eq!(read(&dir, "b.ldh"), INOUT_AND_LET);
}

#[test]
fn a_rev_guards_only_the_file_it_names() {
    let dir = workdir("rev-one", &[("a.ldh", LET), ("b.ldh", INOUT_AND_LET)]);
    let a = rev(LET.as_bytes());
    let o = ldh(&dir, &["fix", "--rev", &format!("a.ldh={a}")]);
    exits(&o, 0);
    assert_eq!(read(&dir, "a.ldh"), LET.replace("let", "var"));
    assert_eq!(read(&dir, "b.ldh"), FIXED);
}

#[test]
fn a_rev_that_names_no_file_of_the_game_is_a_usage_error() {
    let dir = workdir(
        "rev-bad",
        &[
            ("a.ldh", LET),
            ("b.ldh", LET.replace("f()", "g()").as_str()),
        ],
    );
    let r = rev(LET.as_bytes());
    for value in [format!("c.ldh={r}"), r.clone(), "a.ldh=h-xyz".to_owned()] {
        let o = ldh(&dir, &["fix", "--rev", &value]);
        exits(&o, 2);
        assert!(
            stderr(&o).starts_with("ldh: bad_request: "),
            "{}",
            stderr(&o)
        );
    }
    assert_eq!(read(&dir, "a.ldh"), LET);
}

#[test]
fn json_carries_what_was_applied_skipped_and_left() {
    let dir = workdir(
        "json",
        &[
            ("a.ldh", LET),
            ("b.ldh", "var s: u8 = None\n"),
            ("c.ldh", STRING),
        ],
    );
    let o = ldh(&dir, &["fix", "--json"]);
    exits(&o, 0);
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["ok"], true);
    let r = &v["result"];
    assert_eq!(r["target"], "dmg");
    assert_eq!(r["dry_run"], false);
    assert_eq!(r["applied"][0]["code"], "D-LET-REASSIGNED");
    assert_eq!(r["applied"][0]["kind"], "fix");
    assert_eq!(r["applied"][0]["edits"][0]["replacement"], "var");
    assert_eq!(r["skipped"][0]["code"], "D-UNKNOWN-NAME");
    assert_eq!(
        r["skipped"][0]["why"]["would_introduce"][0],
        "D-TYPE-MISMATCH"
    );
    assert_eq!(r["suggestions_left"], 1);
    assert_eq!(r["changed"][0], "a.ldh");
    assert_eq!(r["files"][0]["file"], "a.ldh");
    assert_eq!(r["files"][0]["rev"], rev(read(&dir, "a.ldh").as_bytes()));
}

#[test]
fn a_clean_game_prints_nothing_and_exits_0() {
    let dir = workdir("clean", &[("a.ldh", "var total: u8 = 0\n")]);
    let o = ldh(&dir, &["fix"]);
    exits(&o, 0);
    assert_eq!(stdout(&o), "");
}
