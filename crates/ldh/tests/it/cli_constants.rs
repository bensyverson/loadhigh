//! `ldh check` reports a top-level constant whose evaluation faults
//! (rulings ▸ Fifty-first round 1, question 351): once the checker accepts
//! the game, ldh-interp evaluates every constant, and each fault joins the
//! output and the `--json` envelope as D-LET-FAULTS, exit 1.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// `B` divides by zero behind a call, and no path reads it.
const FAULTING: &str = "\
game Demo { target: dmg, edition: 1 }
fn zero() -> u8 {
  return 0
}
let B: u8 = 10 / zero()
var count: u8 = 0
scene Play {
  wait press a
  count = count + 1
  goto Play
}
start Play
";

/// The same game with a statement after a goto (W-UNREACHABLE) and an
/// error the checker finds (D-TASK-NEVER-WAITS): the constants are not
/// evaluated, since the checker refused the game.
const REFUSED: &str = "\
game Demo { target: dmg, edition: 1 }
fn zero() -> u8 {
  return 0
}
let B: u8 = 10 / zero()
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

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli_constants")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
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
    String::from_utf8(o.stdout.clone()).expect("UTF-8 stdout")
}

#[test]
fn check_reports_a_constant_whose_evaluation_faults() {
    let dir = scratch("text");
    fs::write(dir.join("game.ldh"), FAULTING).unwrap();
    let o = ldh(&dir, &["check", "game.ldh"]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    let out = stdout(&o);
    assert!(
        out.starts_with(
            "game.ldh:5:5: error[D-LET-FAULTS]: let B cannot be computed: division by zero\n  remedy: change B's definition so it computes"
        ),
        "{out}"
    );
    assert!(out.contains("\nrev game.ldh h-"), "{out}");
}

#[test]
fn check_json_carries_the_constant_s_fault_as_an_error() {
    let dir = scratch("json");
    fs::write(dir.join("game.ldh"), FAULTING).unwrap();
    let o = ldh(&dir, &["check", "--json", "game.ldh"]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["ok"], true);
    let errors = v["result"]["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{errors:#?}");
    assert_eq!(errors[0]["code"], "D-LET-FAULTS");
    assert_eq!(
        errors[0]["message"],
        "let B cannot be computed: division by zero"
    );
}

#[test]
fn a_game_the_checker_refuses_has_no_constant_evaluated() {
    let dir = scratch("refused");
    fs::write(dir.join("game.ldh"), REFUSED).unwrap();
    let o = ldh(&dir, &["check", "game.ldh"]);
    assert_eq!(o.status.code(), Some(1));
    let out = stdout(&o);
    assert!(out.contains("D-TASK-NEVER-WAITS"), "{out}");
    assert!(!out.contains("D-LET-FAULTS"), "{out}");
}

/// A warning `--deny-warnings` makes an error is still no error of the
/// checker's: the constants are evaluated, and both are reported.
#[test]
fn a_denied_warning_still_has_the_constants_evaluated() {
    let dir = scratch("deny");
    let src = FAULTING.replace("  goto Play\n", "  goto Play\n  count = 1\n");
    fs::write(dir.join("game.ldh"), src).unwrap();
    let o = ldh(&dir, &["check", "--deny-warnings", "game.ldh"]);
    assert_eq!(o.status.code(), Some(1));
    let out = stdout(&o);
    assert!(out.contains("error[W-UNREACHABLE]"), "{out}");
    assert!(out.contains("error[D-LET-FAULTS]"), "{out}");
}
