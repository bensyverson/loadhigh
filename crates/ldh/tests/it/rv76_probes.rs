//! Review rv76's probes of `ldh run` and `ldh trace` after 6ba7a9a7. Each
//! is ignored with its finding and is red when run with `--ignored`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Ticks 0 and 1 run; tick 2 adds to `c` until a step budget of 1,000
/// stops it part way.
const LONG: &str = "\
game Demo { target: dmg, edition: 1 }
var c: u16 = 0
scene Play {
  yield
  yield
  while true max 60000 { c += 1 }
  loop { yield }
}
start Play
";

fn scratch(name: &str, game: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv76-probes")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    fs::write(dir.join("game.ldh"), game).unwrap();
    dir
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs")
}

fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

/// F1: at exit 3, `--state` prints the world as the budget left it in the
/// middle of tick 2 (`vars.c` 333), labeled `tick 2`, while the trace's
/// own record for tick 2 says `c` is 0: two states under one tick, the
/// stated one no whole tick's. Session::record says power-on's state is
/// None "since no state was whole"; a tick stopped part way is no more
/// whole.
#[test]
#[ignore = "rv76 F1: --state at exit 3 is the stopped tick's partial state, labeled as the last whole tick"]
fn state_at_exit_3_is_the_last_whole_ticks() {
    let dir = scratch("partial-state", LONG);
    let o = ldh(
        &dir,
        &[
            "run",
            "game.ldh",
            "--logic-ticks",
            "5",
            "--step-budget",
            "1000",
            "--json",
            "--state",
            "--trace",
            "t.jsonl",
        ],
    );
    assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    let v: serde_json::Value = serde_json::from_str(out(&o).trim()).unwrap();
    let state = &v["result"]["state"];
    let trace = fs::read_to_string(dir.join("t.jsonl")).unwrap();
    let last: serde_json::Value = serde_json::from_str(trace.lines().last().unwrap()).unwrap();
    assert_eq!(state["tick"], last["tick"], "one tick number");
    assert_eq!(
        state["vars"], last["vars"],
        "the state labeled tick {} is the trace's record of that tick",
        last["tick"]
    );
}

/// F2: a run the step budget stopped whose trace file cannot be written
/// reports io_failed alone: stderr, the envelope's error and its result
/// (`stopped: null`) never say the budget ended it, so `ran 2 of 5`
/// reads as a run cut short by the file, and fixing the folder then
/// meets a different exit.
#[test]
#[ignore = "rv76 F2: io_failed replaces the budget_exhausted that ended the run, which nothing then reports"]
fn an_unwritable_trace_keeps_the_budget_stop_in_view() {
    let dir = scratch("io-and-budget", LONG);
    let o = ldh(
        &dir,
        &[
            "run",
            "game.ldh",
            "--logic-ticks",
            "5",
            "--step-budget",
            "1000",
            "--trace",
            "no/such/dir/t.jsonl",
        ],
    );
    let all = format!("{}{}", out(&o), err(&o));
    assert!(all.contains("io_failed"), "{all}");
    assert!(
        all.contains("budget_exhausted") || all.contains("step budget"),
        "the run's own stop is named somewhere: {all}"
    );
}
