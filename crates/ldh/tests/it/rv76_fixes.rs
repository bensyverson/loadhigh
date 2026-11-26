//! Review rv76's fixes in `ldh run`: the state a stop shows is the last
//! whole tick's, the one the trace file ends with, at every stop (F1);
//! and a trace file that cannot be written is a warning beside the run's
//! own stop, `io_failed` only when the run otherwise succeeded (F2).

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

/// Tick 0 sets `c` to 1; tick 1 sets it to 200, then overflows it.
const DEBUG_IN_TICK_1: &str = "\
game Demo { target: dmg, edition: 1 }
var c: u8 = 0
scene Play {
  c = 1
  yield
  c = 200
  c = c + c
  loop { yield }
}
start Play
";

/// Tick 0 sets `x` to 1; tick 1 sets it to 9, then meets a construct the
/// interpreter does not run, mid-tick: a `say` in a scene with no message
/// box, which the checker accepts (question 495). `rand` into a `px` stood
/// here until ldh check refused it (04 §6, Revision 1760); `rotated`, a
/// pair binder over a pool, optional chaining, a ring's method and an index
/// into a ring ran before that. A `cut` in a `race` branch will not do: it
/// stops at its tick's end, after the tick ran, so `x` would read 9. When
/// this runs or the checker refuses it, swap in another construct it
/// refuses mid-tick: exit 5.
const UNSUPPORTED: &str = "\
game T { target: dmg, edition: 1 }
var x: u8 = 0
scene S {
  x = 1
  yield
  x = 9
  await say \"hi\"
  loop { yield }
}
start S
";

const BUDGET: &str = "ldh: budget_exhausted: a tick ran past the step budget in tick 2, at `while true max 60000 { c += 1 }`\n\
     remedy: a loop or emit cycle runs away, or the tick is meant to be this long: \
     raise --step-budget N (default 4194304)\n";

const NO_DIR: &str = "no/such/dir/t.jsonl";

fn scratch(name: &str, game: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv76-fixes")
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

fn exits(o: &Output, code: i32) {
    assert_eq!(o.status.code(), Some(code), "{}{}", out(o), err(o));
}

fn json(o: &Output) -> serde_json::Value {
    let text = out(o);
    assert_eq!(text.lines().count(), 1, "{text}");
    serde_json::from_str(&text).unwrap()
}

fn run(rest: &[&str]) -> Vec<String> {
    let mut args = vec!["run", "game.ldh", "--logic-ticks", "5"];
    args.extend_from_slice(rest);
    args.into_iter().map(str::to_owned).collect()
}

fn ldh_run(dir: &Path, rest: &[&str]) -> Output {
    let args = run(rest);
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    ldh(dir, &refs)
}

/// The trace file's last record.
fn last_record(dir: &Path) -> serde_json::Value {
    let trace = fs::read_to_string(dir.join("t.jsonl")).expect("the trace file");
    serde_json::from_str(trace.lines().last().expect("a record")).unwrap()
}

/// The warning an unwritable trace file gives: the file, the code, and
/// the OS's own words.
fn unwritable(text: &str) -> bool {
    text.contains("cannot write the trace to `no/such/dir/t.jsonl` (io_failed): ")
        && text.contains("os error")
}

// ---- F1: the state a stop shows is the trace's last record ---------------

#[test]
fn a_debug_check_stop_shows_the_last_whole_ticks_state_with_or_without_allow_debug() {
    let dir = scratch("debug-state", DEBUG_IN_TICK_1);
    for (extra, code) in [(None, 1), (Some("--allow-debug"), 0)] {
        let mut rest = vec!["--json", "--state", "--trace", "t.jsonl"];
        rest.extend(extra);
        let o = ldh_run(&dir, &rest);
        exits(&o, code);
        let state = &json(&o)["result"]["state"];
        let last = last_record(&dir);
        assert_eq!(state["vars"]["c"], 1, "{extra:?}: tick 0's, not 200");
        assert_eq!(
            (&state["tick"], &state["vars"]),
            (&last["tick"], &last["vars"]),
            "{extra:?}"
        );
    }
    let o = ldh_run(&dir, &["--state"]);
    exits(&o, 1);
    assert!(out(&o).contains("\nvars.c 1\n"), "{}", out(&o));
}

#[test]
fn an_unsupported_stop_shows_the_last_whole_ticks_state() {
    let dir = scratch("unsupported-state", UNSUPPORTED);
    let o = ldh_run(&dir, &["--json", "--state", "--trace", "t.jsonl"]);
    exits(&o, 5);
    let v = json(&o);
    assert_eq!(v["error"]["code"], "unsupported");
    let state = &v["result"]["state"];
    assert_eq!(state["vars"]["x"], 1, "tick 0's, not 9");
    assert_eq!(state["vars"], last_record(&dir)["vars"]);
    let o = ldh_run(&dir, &["--state"]);
    exits(&o, 5);
    assert!(out(&o).contains("\nvars.x 1\n"), "{}", out(&o));
}

// ---- F2: an unwritable trace keeps the run's own stop --------------------

#[test]
fn an_unwritable_trace_beside_the_step_budget_is_exit_3_and_a_warning() {
    let dir = scratch("io-budget", LONG);
    let o = ldh_run(&dir, &["--step-budget", "1000", "--trace", NO_DIR]);
    exits(&o, 3);
    assert_eq!(out(&o), "ran 2 of 5 logic ticks; scene Play\n");
    let e = err(&o);
    assert!(e.starts_with("warning: "), "{e}");
    assert!(unwritable(&e), "{e}");
    assert!(e.ends_with(BUDGET), "{e}");
    let o = ldh_run(
        &dir,
        &["--step-budget", "1000", "--trace", NO_DIR, "--json"],
    );
    exits(&o, 3);
    let v = json(&o);
    assert_eq!(v["error"]["code"], "budget_exhausted");
    assert_eq!(v["result"]["trace"], serde_json::Value::Null);
    let w = v["warnings"].as_array().unwrap();
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(unwritable(w[0].as_str().unwrap()), "{w:?}");
}

#[test]
fn an_unwritable_trace_beside_an_unsupported_construct_is_exit_5_unsupported() {
    let dir = scratch("io-unsupported", UNSUPPORTED);
    let o = ldh_run(&dir, &["--trace", NO_DIR, "--json"]);
    exits(&o, 5);
    let v = json(&o);
    assert_eq!(v["error"]["code"], "unsupported");
    assert_eq!(v["result"]["trace"], serde_json::Value::Null);
    assert!(unwritable(&v["warnings"].to_string()), "{v}");
}

#[test]
fn an_unwritable_trace_beside_a_disallowed_debug_check_is_exit_1_and_a_warning() {
    let dir = scratch("io-debug", DEBUG_IN_TICK_1);
    let o = ldh_run(&dir, &["--trace", NO_DIR, "--json"]);
    exits(&o, 1);
    let v = json(&o);
    assert_eq!(v["ok"], true);
    assert_eq!(v["result"]["stopped"]["check"], "overflow");
    assert_eq!(v["result"]["trace"], serde_json::Value::Null);
    assert!(unwritable(&v["warnings"].to_string()), "{v}");
    let o = ldh_run(&dir, &["--trace", NO_DIR]);
    exits(&o, 1);
    assert!(unwritable(&err(&o)), "{}", err(&o));
}

#[test]
fn an_unwritable_trace_beside_an_allowed_debug_check_is_io_failed() {
    let dir = scratch("io-allowed", DEBUG_IN_TICK_1);
    let o = ldh_run(&dir, &["--trace", NO_DIR, "--allow-debug", "--json"]);
    exits(&o, 5);
    let v = json(&o);
    assert_eq!(v["error"]["code"], "io_failed");
    assert_eq!(v["result"]["stopped"]["check"], "overflow");
    assert_eq!(v["result"]["trace"], serde_json::Value::Null);
    assert_eq!(
        v["warnings"],
        serde_json::json!([]),
        "the error says it once"
    );
}
