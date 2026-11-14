//! Review rv72's probes of commit b4dc1a60 (`ldh run`, `ldh trace`, `ldh
//! test`), driven through the binary. Each is ignored with its finding and
//! fails under `--include-ignored` while the finding stands.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// One test whose tick runs 100 iterations: past a step budget of 50.
const LONG_TEST: &str = "\
game Demo { target: dmg, edition: 1 }
var x: u16 = 0
scene Play {
  repeat 100 { x += 1 }
  wait 1
}
start Play

test T1 \"one tick\" {
  tick 1
  expect x == 100
}
";

fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv72")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    for (rel, text) in files {
        fs::write(dir.join(rel), text).unwrap();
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

/// 07 ▸ Verbs: exit 3's two exhaustions are told apart by code, and with
/// `--json` an error is `{"ok":false,"error":{code,exit,message,remedy}}`.
/// `ldh test --json` that the step budget ends prints `"ok":true` with no
/// error at all on stdout and exits 3, so an agent reading the envelope
/// sees success and cannot tell budget_exhausted from wall_guard.
#[test]
#[ignore = "rv72 F1: ldh test --json ending in exit 3 prints ok:true with no error code"]
fn rv72_test_json_exit_3_carries_its_error_code() {
    let dir = scratch("test-json-budget", &[("long.ldh", LONG_TEST)]);
    let o = ldh(&dir, &["test", "long.ldh", "--json", "--step-budget", "50"]);
    assert_eq!(o.status.code(), Some(3));
    let text = String::from_utf8(o.stdout).unwrap();
    let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    assert_eq!(v["ok"], false, "{text}");
    assert_eq!(v["error"]["code"], "budget_exhausted", "{text}");
}

/// A game `ldh check` accepts that has no typed AST is `unsupported`, exit
/// 5, from `ldh test` as from `run` and `trace` (test_verb.rs ▸
/// tests_error); `ldh run --help` and `ldh trace --help` list exit 5, and
/// `ldh test --help` does not.
#[test]
#[ignore = "rv72 F7: ldh test --help omits exit 5, which ldh test returns"]
fn rv72_test_help_lists_exit_5() {
    let dir = scratch("test-help", &[]);
    let o = ldh(&dir, &["test", "--help"]);
    assert_eq!(o.status.code(), Some(0));
    let text = String::from_utf8(o.stdout).unwrap();
    assert!(text.contains("\n  5  "), "{text}");
}
