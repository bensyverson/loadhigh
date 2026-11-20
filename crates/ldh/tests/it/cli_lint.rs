//! `ldh lint [PATH] [--only CODE] [--deny CODE]` (07 ▸ Verbs; 08 ▸ Style
//! guide 8, Lint catalog): criterion r9H. Lint exits 1 on a finding and 0
//! on none; `--only` reports the named lints alone; `--deny` prints a lint
//! as an error; a code that is not a lint is a usage error; and `ldh check`
//! keeps exit 0 on the same game.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const GAME: &str = "game G { target: dmg, edition: 1 }\n";

fn two_lints() -> String {
    format!("{GAME}scene S {{\n  var x: u8 = 3\n  let y: u8 = x\n  wait 1\n}}\nstart S\n")
}

fn clean() -> String {
    format!(
        "{GAME}scene S {{\n  let x: u8 = 3\n  text \"{{x}}\" at (1, 1)\n  wait 1\n}}\nstart S\n"
    )
}

/// A fresh folder of its own for one test, holding `g.ldh`.
fn workdir(name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ldh-lint-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("g.ldh"), text).unwrap();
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

fn shown(o: &Output) -> String {
    format!("{}{}", stdout(o), String::from_utf8_lossy(&o.stderr))
}

#[test]
fn lint_exits_1_and_prints_each_lint_then_the_revs() {
    let dir = workdir("found", &two_lints());
    let o = ldh(&dir, &["lint", "."]);
    assert_eq!(o.status.code(), Some(1), "{}", shown(&o));
    let out = stdout(&o);
    let lines: Vec<&str> = out.lines().filter(|l| !l.starts_with(' ')).collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert_eq!(
        lines[0],
        "./g.ldh:3:3 in scene S: lint[L-VAR-NEVER-MUTATED]: var x is never written after its initializer"
            .replace("./", "")
    );
    assert!(
        lines[1].contains("lint[L-UNUSED]: let y is never read"),
        "{out}"
    );
    assert!(lines[2].starts_with("rev g.ldh h-"), "{out}");
    assert!(out.contains("  fix: g.ldh:3 var → let"), "{out}");
}

#[test]
fn lint_exits_0_on_a_game_with_no_lint() {
    let dir = workdir("clean", &clean());
    let o = ldh(&dir, &["lint"]);
    assert_eq!(o.status.code(), Some(0), "{}", shown(&o));
    assert!(stdout(&o).starts_with("rev g.ldh h-"), "{}", shown(&o));
}

#[test]
fn a_lint_never_changes_check_s_exit_code() {
    let dir = workdir("check", &two_lints());
    let o = ldh(&dir, &["check", "."]);
    assert_eq!(o.status.code(), Some(0), "{}", shown(&o));
}

#[test]
fn only_reports_the_named_lint_and_can_be_repeated() {
    let dir = workdir("only", &two_lints());
    let o = ldh(&dir, &["lint", "--only", "L-UNUSED"]);
    assert_eq!(o.status.code(), Some(1), "{}", shown(&o));
    assert!(stdout(&o).contains("L-UNUSED"), "{}", shown(&o));
    assert!(!stdout(&o).contains("L-VAR-NEVER-MUTATED"), "{}", shown(&o));
    let both = ldh(
        &dir,
        &[
            "lint",
            "--only",
            "L-UNUSED",
            "--only",
            "L-VAR-NEVER-MUTATED",
        ],
    );
    assert!(
        stdout(&both).contains("L-VAR-NEVER-MUTATED"),
        "{}",
        shown(&both)
    );
    let none = ldh(&dir, &["lint", "--only", "L-LONG-FILE"]);
    assert_eq!(none.status.code(), Some(0), "{}", shown(&none));
}

#[test]
fn deny_prints_the_lint_as_an_error_and_json_groups_it_so() {
    let dir = workdir("deny", &two_lints());
    let o = ldh(&dir, &["lint", "--deny", "L-UNUSED"]);
    assert_eq!(o.status.code(), Some(1), "{}", shown(&o));
    assert!(stdout(&o).contains("error[L-UNUSED]"), "{}", shown(&o));
    assert!(
        stdout(&o).contains("lint[L-VAR-NEVER-MUTATED]"),
        "{}",
        shown(&o)
    );
    let j = ldh(&dir, &["lint", "--deny", "L-UNUSED", "--json"]);
    let v: serde_json::Value = serde_json::from_str(stdout(&j).trim()).unwrap();
    let r = &v["result"];
    assert_eq!(v["ok"], true);
    assert_eq!(r["target"], "dmg");
    assert_eq!(r["files"][0]["file"], "g.ldh");
    assert_eq!(r["errors"][0]["code"], "L-UNUSED");
    assert_eq!(r["lints"][0]["code"], "L-VAR-NEVER-MUTATED");
    assert_eq!(r["lints"][0]["fixable"], true);
}

#[test]
fn a_code_that_is_no_lint_is_a_usage_error() {
    let dir = workdir("usage", &two_lints());
    for args in [
        &["lint", "--only", "D-WAIT-ZERO"][..],
        &["lint", "--deny", "L-NO-SUCH"],
        &["lint", "--only"],
        &["lint", "--color"],
    ] {
        let o = ldh(&dir, args);
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", shown(&o));
    }
}

#[test]
fn a_game_with_an_error_reports_it_and_exits_1() {
    let dir = workdir(
        "refused",
        &format!("{GAME}scene S {{\n  wait true\n}}\nstart S\n"),
    );
    let o = ldh(&dir, &["lint"]);
    assert_eq!(o.status.code(), Some(1), "{}", shown(&o));
    assert!(stdout(&o).contains(": error[D-"), "{}", shown(&o));
    assert!(!stdout(&o).contains("lint["), "{}", shown(&o));
}
