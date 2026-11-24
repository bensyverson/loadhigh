//! Review rv75b's fixes in `ldh run` and `ldh trace`: what ran before an
//! exit 3 or 5 is kept, as a debug check's stop keeps it (F1), and a
//! debug check at power-on honors `--allow-debug` (F2). The probes'
//! companions: rv75b_probes.rs holds the three the review wrote.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Ticks 0 and 1 run; tick 2's loop runs past a step budget of 1,000.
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

/// Ticks 0 and 1 run; tick 2 meets a construct the interpreter does not
/// run, in the middle of the tick, with no tick-end event after it: a `say`
/// in a scene with no message box, which the checker accepts (question 495).
/// `rand` into a `px` stood here until ldh check refused it (04 §6,
/// Revision 1760; `rotated`, a pair binder over a pool, optional chaining,
/// a ring's method and an index into a ring ran before that). A `cut` in a
/// `race` branch will not do: it stops at its tick's end, after the tick
/// ran. When this runs or the checker refuses it, swap in another
/// construct the interpreter refuses mid-tick: exit 5.
const UNSUPPORTED: &str = "\
game T { target: dmg, edition: 1 }
var x: u8 = 0
scene S {
  yield
  yield
  await say \"hi\"
  loop { yield }
}
start S
";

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

/// A scene field's default runs past a step budget of 50 at power-on.
const POWER_ON_LONG: &str = "\
game Demo { target: dmg, edition: 1 }
var x: u16 = 0
proc spin() -> u16 {
  repeat 100 { x += 1 }
  return x
}
scene Play {
  f: u16 = spin()
  wait 9
}
start Play
";

const BUDGET: &str = "ldh: budget_exhausted: a tick ran past the step budget in tick 2, at `while true max 60000 { c += 1 }`\n\
     remedy: a loop or emit cycle runs away, or the tick is meant to be this long: \
     raise --step-budget N (default 4194304)\n";

const OVERFLOW: &str = "200 + 200 does not fit u8 (the ROM gives 144)";

fn scratch(name: &str, game: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv75b-fixes")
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

const LONG_RUN: &[&str] = &["game.ldh", "--logic-ticks", "5", "--step-budget", "1000"];

fn with<'a>(verb: &'a str, rest: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![verb];
    args.extend_from_slice(LONG_RUN);
    args.extend_from_slice(rest);
    args
}

// ---- F1: exit 3 keeps what ran -------------------------------------------

#[test]
fn run_at_exit_3_prints_the_ticks_it_ran_and_the_error() {
    let dir = scratch("run-text", LONG);
    let o = ldh(&dir, &with("run", &[]));
    exits(&o, 3);
    assert_eq!(out(&o), "ran 2 of 5 logic ticks; scene Play\n");
    assert_eq!(err(&o), BUDGET);
}

#[test]
fn run_state_at_exit_3_prints_the_last_whole_ticks_state() {
    let dir = scratch("run-state", LONG);
    let o = ldh(&dir, &with("run", &["--state"]));
    exits(&o, 3);
    let text = out(&o);
    assert!(
        text.starts_with("ran 2 of 5 logic ticks; scene Play\ntick 2\nscene Play\n"),
        "{text}"
    );
    // Tick 1's whole state, the trace's last record: tick 2's loop had
    // added to `c` when the budget stopped it (review rv76 F1).
    assert!(text.contains("\nvars.c 0\n"), "{text}");
}

#[test]
fn run_trace_at_exit_3_writes_the_records_before_the_stop() {
    let dir = scratch("run-trace", LONG);
    let o = ldh(&dir, &with("run", &["--trace", "t.jsonl"]));
    exits(&o, 3);
    assert_eq!(
        out(&o),
        "ran 2 of 5 logic ticks; scene Play\ntrace t.jsonl: 2 records\n"
    );
    let trace = fs::read_to_string(dir.join("t.jsonl")).expect("the trace file");
    assert_eq!(trace.lines().count(), 2, "{trace}");
}

#[test]
fn run_json_at_exit_3_carries_the_run_beside_the_error() {
    let dir = scratch("run-json", LONG);
    let o = ldh(
        &dir,
        &with("run", &["--json", "--state", "--trace", "t.jsonl"]),
    );
    exits(&o, 3);
    let v = json(&o);
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "budget_exhausted");
    assert_eq!(v["error"]["exit"], 3);
    let r = &v["result"];
    assert_eq!(
        (r["ran"].as_u64(), r["scene"].as_str()),
        (Some(2), Some("Play"))
    );
    assert_eq!(r["stopped"], serde_json::Value::Null);
    assert_eq!(r["trace"]["records"], 2);
    assert_eq!(r["state"]["tick"], 2);
    assert_eq!(
        r["state"]["vars"]["c"], 0,
        "the last whole tick's (rv76 F1)"
    );
    assert_eq!(v["warnings"], serde_json::json!([]));
    assert_eq!(err(&o), BUDGET, "the two lines on stderr, as ldh test's");
}

#[test]
fn trace_json_at_exit_3_carries_the_records_beside_the_error() {
    let dir = scratch("trace-json", LONG);
    let o = ldh(&dir, &with("trace", &["--json"]));
    exits(&o, 3);
    let v = json(&o);
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "budget_exhausted");
    assert_eq!(v["result"]["records"].as_array().map(Vec::len), Some(2));
    assert_eq!(err(&o), BUDGET);
}

#[test]
fn trace_at_exit_3_puts_the_error_after_the_records_on_stderr() {
    let dir = scratch("trace-text", LONG);
    let o = ldh(&dir, &with("trace", &[]));
    exits(&o, 3);
    assert_eq!(out(&o).lines().count(), 2);
    assert_eq!(err(&o), BUDGET);
}

// ---- F1: exit 5 keeps what ran -------------------------------------------

#[test]
fn run_and_trace_at_exit_5_keep_the_ticks_before_the_construct() {
    let dir = scratch("unsupported", UNSUPPORTED);
    let o = ldh(&dir, &["run", "game.ldh", "--logic-ticks", "5", "--json"]);
    exits(&o, 5);
    let v = json(&o);
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "unsupported");
    assert_eq!(v["result"]["ran"], 2);
    let o = ldh(&dir, &["run", "game.ldh", "--logic-ticks", "5"]);
    exits(&o, 5);
    assert_eq!(out(&o), "ran 2 of 5 logic ticks; scene S\n");
    assert!(err(&o).starts_with("ldh: unsupported: "), "{}", err(&o));
    let o = ldh(&dir, &["trace", "game.ldh", "--logic-ticks", "5"]);
    exits(&o, 5);
    assert_eq!(out(&o).lines().count(), 2);
    assert!(err(&o).starts_with("ldh: unsupported: "), "{}", err(&o));
}

#[test]
fn a_trace_file_that_cannot_be_written_keeps_the_run_beside_io_failed() {
    let dir = scratch("io-failed", LONG);
    let o = ldh(
        &dir,
        &[
            "run",
            "game.ldh",
            "--logic-ticks",
            "2",
            "--trace",
            "no/such/dir/t.jsonl",
            "--json",
        ],
    );
    exits(&o, 5);
    let v = json(&o);
    assert_eq!(v["error"]["code"], "io_failed");
    assert_eq!(v["result"]["ran"], 2);
    assert_eq!(
        v["result"]["trace"],
        serde_json::Value::Null,
        "no file was written"
    );
}

// ---- before and at power-on ----------------------------------------------

#[test]
fn the_step_budget_at_power_on_is_exit_3_with_no_tick_and_no_state() {
    let dir = scratch("power-on-budget", POWER_ON_LONG);
    let args = [
        "run",
        "game.ldh",
        "--logic-ticks",
        "3",
        "--step-budget",
        "50",
    ];
    let o = ldh(&dir, &args);
    exits(&o, 3);
    assert_eq!(out(&o), "ran 0 of 3 logic ticks; scene Play\n");
    assert!(
        err(&o).starts_with("ldh: budget_exhausted: "),
        "{}",
        err(&o)
    );
    let mut args = args.to_vec();
    args.extend(["--json", "--state"]);
    let o = ldh(&dir, &args);
    exits(&o, 3);
    let v = json(&o);
    assert_eq!(v["result"]["ran"], 0);
    assert_eq!(v["result"]["state"], serde_json::Value::Null);
}

#[test]
fn a_debug_check_at_power_on_stops_the_run_as_a_ticks_does() {
    let dir = scratch("power-on-run", POWER_ON);
    let o = ldh(&dir, &["run", "game.ldh", "--logic-ticks", "3"]);
    exits(&o, 1);
    assert_eq!(
        out(&o),
        format!("ran 0 of 3 logic ticks; scene Play\ndebug check at power-on: {OVERFLOW}\n")
    );
    assert_eq!(err(&o), "");
    let o = ldh(
        &dir,
        &["run", "game.ldh", "--logic-ticks", "3", "--json", "--state"],
    );
    exits(&o, 1);
    let v = json(&o);
    assert_eq!(v["ok"], true);
    assert_eq!(v["result"]["ran"], 0);
    assert_eq!(v["result"]["stopped"]["check"], "overflow");
    assert_eq!(v["result"]["stopped"]["message"], OVERFLOW);
    assert_eq!(v["result"]["state"], serde_json::Value::Null);
}

#[test]
fn a_debug_check_at_power_on_ends_a_trace_before_any_record() {
    let dir = scratch("power-on-trace", POWER_ON);
    let o = ldh(&dir, &["trace", "game.ldh", "--logic-ticks", "3"]);
    exits(&o, 1);
    assert_eq!(out(&o), "");
    assert_eq!(
        err(&o),
        format!(
            "ldh: debug_check: a debug check fired at power-on: {OVERFLOW}\n\
             remedy: no tick ran; fix what the check names, or pass --allow-debug to exit 0\n"
        )
    );
    let o = ldh(
        &dir,
        &["trace", "game.ldh", "--logic-ticks", "3", "--allow-debug"],
    );
    exits(&o, 0);
}
