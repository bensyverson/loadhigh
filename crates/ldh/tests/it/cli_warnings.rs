//! The run's warnings (rulings ▸ Eighty-eighth round 7 (e), question 520
//! (e)): `ldh run` prints each on stderr as every diagnostic prints (08 ▸
//! Style guide 7), once per site, and with `--json` puts the same text in
//! the envelope's `warnings`; `ldh trace` leaves them out, and `ldh test`
//! prints them as `ldh run` does, once per site across its tests (question
//! 571 (c)). The camera clamp, W-CAMERA-CLAMPED, is the first.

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

/// Two tests whose runs reach the same clamp, the second after a power
/// cycle (`power_cycle`), which starts a fresh interpreter.
fn tests(dir: &Path) {
    fs::write(
        dir.join("t.ldh"),
        format!(
            "{GAME}test A \"clamp\" in S {{\n  tick 3\n  expect camera.x == 96\n}}\n\
             test B \"again\" in S {{\n  tick 2\n  power_cycle\n  tick 2\n  expect camera.x == 96\n}}\n"
        ),
    )
    .unwrap();
}

/// `ldh test` prints its runs' warnings as `ldh run` does, once per site
/// across the whole run, however many tests reach it (rulings ▸
/// Eighty-ninth round 4, question 571 (c)). This replaced
/// `test_prints_no_warning_until_question_571`, which pinned the silence
/// while the question was open: a clamp a test's input reaches is as
/// worth seeing as one a run's reaches.
#[test]
fn test_prints_each_warning_once_across_the_run() {
    let dir = scratch("test");
    tests(&dir);
    let o = ldh(&dir, &["test", "t.ldh"]);
    assert_eq!(text(&o.stderr), format!("{WARNING}\n"));
    assert!(text(&o.stdout).ends_with("2 tests: 2 pass, 0 fail, 0 rom-only, 0 error\n"));
}

#[test]
fn test_json_puts_the_warning_in_the_envelope_once() {
    let dir = scratch("test-json");
    tests(&dir);
    let o = ldh(&dir, &["test", "t.ldh", "--json"]);
    assert_eq!(text(&o.stderr), "");
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["warnings"], serde_json::json!([WARNING]));
}

/// A power cycle starts a fresh interpreter, but the warnings so far are
/// the run's: the clamp a test's scene `S2` gave before its `power_cycle`
/// is still printed, after the start scene's from the first test.
#[test]
fn test_keeps_a_warning_across_a_power_cycle() {
    let dir = scratch("test-cycle");
    fs::write(
        dir.join("t.ldh"),
        format!(
            "{GAME}scene S2 {{\n  loop {{\n    camera.y = 300\n    yield\n  }}\n}}\n\
             test A \"clamp\" in S {{\n  tick 3\n}}\n\
             test B \"cycle\" in S2 {{\n  tick 2\n  power_cycle\n  tick 2\n}}\n"
        ),
    )
    .unwrap();
    let o = ldh(&dir, &["test", "t.ldh"]);
    let err = text(&o.stderr);
    let lines: Vec<&str> = err.lines().filter(|l| l.contains("warning[")).collect();
    assert_eq!(lines.len(), 2, "{err}");
    assert!(err.starts_with(&format!("{WARNING}\n")), "{err}");
    assert!(
        lines[1].starts_with("t.ldh:11:5: warning[W-CAMERA-CLAMPED]: camera.y = 300"),
        "{err}"
    );
}
