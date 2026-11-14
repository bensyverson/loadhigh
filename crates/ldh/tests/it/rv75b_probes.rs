//! Review rv75b's probes of the verbs (commit 617384b3): each is ignored
//! and red when run with `--ignored`, the fix's red test.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Ticks 0 and 1 run; tick 2's loop runs past a step budget of 1,000.
const GAME: &str = "\
game Demo { target: dmg, edition: 1 }
var c: u16 = 0
scene Play {
  yield
  yield
  while true max 60000 {
    c += 1
  }
  loop { yield }
}
start Play
";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv75b-probes")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    fs::write(dir.join("game.ldh"), GAME).unwrap();
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs")
}

/// F1: at exit 3 (budget_exhausted) `ldh run --json` is the error
/// envelope with no result, so the ticks that ran and the last state are
/// lost, where `ldh test --json` attaches its rows (07 Revision 33, citing
/// cli-design ▸ Exit codes: "last state attached").
#[test]
#[ignore = "rv75b F1: ldh run --json at exit 3 attaches no last state"]
fn run_json_at_exit_3_attaches_the_last_state() {
    let dir = scratch("run-json");
    let o = ldh(
        &dir,
        &[
            "run",
            "game.ldh",
            "--logic-ticks",
            "5",
            "--step-budget",
            "1000",
            "--state",
            "--json",
        ],
    );
    assert_eq!(o.status.code(), Some(3));
    let v: serde_json::Value =
        serde_json::from_slice(&o.stdout).expect("one JSON envelope on stdout");
    assert_eq!(v["error"]["code"], "budget_exhausted", "{v}");
    assert!(v.get("result").is_some(), "no result beside the error: {v}");
}

/// F1: `ldh trace` at exit 3 prints none of the records of the ticks that
/// ran before the budget stop, where a debug check ends the trace "after
/// the records before it" (07 ▸ ldh trace).
#[test]
#[ignore = "rv75b F1: ldh trace at exit 3 drops the records before the stop"]
fn trace_at_exit_3_keeps_the_records_before_the_stop() {
    let dir = scratch("trace");
    let o = ldh(
        &dir,
        &[
            "trace",
            "game.ldh",
            "--logic-ticks",
            "5",
            "--step-budget",
            "1000",
        ],
    );
    assert_eq!(o.status.code(), Some(3));
    let lines = String::from_utf8_lossy(&o.stdout).lines().count();
    assert_eq!(lines, 2, "the records of ticks 0 and 1");
}

/// A scene field's default overflows at power-on, before the first tick.
const POWER_ON: &str = "\
game Demo { target: dmg, edition: 1 }
var v: u8 = 200
scene Play {
  f: u8 = v + v
  wait 9
}
start Play
";

/// F2: a debug check at power-on ignores `--allow-debug` (exit 1, an
/// error envelope), where the flag's help says "exit 0 even if a debug
/// check stopped the run": crates/ldh/src/play.rs maps `Interp::start`'s
/// error itself (`game::run_error`), so the verdict for it is decided in
/// the CLI and never reaches ldh-interp's `run_verdict`.
#[test]
#[ignore = "rv75b F2: a power-on debug check ignores --allow-debug"]
fn a_power_on_debug_check_honors_allow_debug() {
    let dir = scratch("power-on");
    fs::write(dir.join("game.ldh"), POWER_ON).unwrap();
    let o = ldh(
        &dir,
        &["run", "game.ldh", "--logic-ticks", "3", "--allow-debug"],
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
}
