//! The run's warnings (rulings ▸ Eighty-eighth round 7 (e), question 520
//! (e)): `ldh run` prints each on stderr as every diagnostic prints (08 ▸
//! Style guide 7), once per site, and with `--json` puts the same text in
//! the envelope's `warnings`; `ldh trace` leaves them out. The camera
//! clamp, W-CAMERA-CLAMPED, is the first.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A camera write past the hardware map, run every tick.
const GAME: &str = "game T { target: dmg, edition: 1 }\n\
scene S {\n  loop {\n    camera.x = 300\n    yield\n  }\n}\nstart S\n";

const WARNING: &str = "t.ldh:4:5: warning[W-CAMERA-CLAMPED]: camera.x = 300 is outside 0 to 96 in scene S, so the camera holds at 96\n  remedy: keep camera.x within 0 to 96, or ignore this where the hold is meant";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-warnings")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    fs::write(dir.join("t.ldh"), GAME).unwrap();
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    o
}

fn text(b: &[u8]) -> String {
    String::from_utf8(b.to_vec()).unwrap()
}

#[test]
fn run_prints_a_warning_once_per_site_on_stderr() {
    let dir = scratch("run");
    let o = ldh(&dir, &["run", "t.ldh", "--logic-ticks", "5"]);
    assert_eq!(text(&o.stdout), "ran 5 of 5 logic ticks; scene S\n");
    assert_eq!(text(&o.stderr), format!("{WARNING}\n"));
}

#[test]
fn run_json_puts_the_warning_in_the_envelope() {
    let dir = scratch("run-json");
    let o = ldh(&dir, &["run", "t.ldh", "--logic-ticks", "5", "--json"]);
    assert_eq!(text(&o.stderr), "");
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["warnings"], serde_json::json!([WARNING]));
}

/// The run's warnings come before the CLI's own, a key event no tick
/// reads.
#[test]
fn run_prints_the_runs_warnings_before_the_clis() {
    let dir = scratch("run-keys");
    let o = ldh(
        &dir,
        &["run", "t.ldh", "--logic-ticks", "5", "--keys", "A@9"],
    );
    assert_eq!(
        text(&o.stderr),
        format!("{WARNING}\nwarning: not applied, at or past tick 5: A@9\n")
    );
}

#[test]
fn trace_leaves_the_warning_out() {
    let dir = scratch("trace");
    let o = ldh(&dir, &["trace", "t.ldh", "--logic-ticks", "3"]);
    assert_eq!(text(&o.stderr), "");
    assert_eq!(text(&o.stdout).lines().count(), 3);
    let o = ldh(&dir, &["trace", "t.ldh", "--logic-ticks", "3", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["warnings"], serde_json::json!([]));
}

/// `ldh test` gives no warning list yet: the ruling names `ldh run` and
/// `ldh trace` only, and whether a test's run prints its warnings is open
/// question 571.
#[test]
fn test_prints_no_warning_until_question_571() {
    let dir = scratch("test");
    fs::write(
        dir.join("t.ldh"),
        format!("{GAME}test T \"clamp\" in S {{\n  tick 3\n  expect camera.x == 96\n}}\n"),
    )
    .unwrap();
    let o = ldh(&dir, &["test", "t.ldh"]);
    assert_eq!(text(&o.stderr), "");
}
