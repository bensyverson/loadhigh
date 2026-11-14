//! Review rv72's fixes beyond its probes (rv72_probes.rs), through the
//! binary: `ldh test --json` at exit 3 is the error envelope with the rows
//! attached, an error row carries the code its error would end a run with,
//! and a game with no tests says so as the CLI's warning.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// T1's tick runs 100 iterations, past a step budget of 50; T2 overflows.
const GAME: &str = "\
game Demo { target: dmg, edition: 1 }
var x: u16 = 0
var hp: u8 = 250
scene Play {
  repeat 100 { x += 1 }
  wait 1
}
start Play

test T1 \"one tick\" {
  tick 1
  expect x == 100
}

test T2 \"hp wraps\" {
  set hp = hp + 10
}
";

const NO_TESTS: &str = "\
game Demo { target: dmg, edition: 1 }
var x: u16 = 0
scene Play {
  wait 1
}
start Play
";

fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv72-fixes")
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

fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn json(o: &Output) -> serde_json::Value {
    let text = out(o);
    assert_eq!(text.lines().count(), 1, "{text}");
    serde_json::from_str(&text).unwrap()
}

const BUDGET_LINE: &str = "ldh: budget_exhausted: test T1: a tick ran past the step budget in tick 0, \
     at `x += 1`\n";

#[test]
fn test_json_at_exit_3_attaches_the_rows_to_the_error() {
    let dir = scratch("json-exit-3", &[("g.ldh", GAME)]);
    let o = ldh(&dir, &["test", "g.ldh", "--json", "--step-budget", "50"]);
    assert_eq!(o.status.code(), Some(3), "{}{}", out(&o), err(&o));
    let v = json(&o);
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "budget_exhausted");
    assert_eq!(v["error"]["exit"], 3);
    assert_eq!(
        v["error"]["message"],
        "test T1: a tick ran past the step budget in tick 0, at `x += 1`"
    );
    let tests = &v["result"]["tests"];
    assert_eq!(tests[0]["status"], "error");
    assert_eq!(tests[1]["status"], "error");
    assert_eq!(v["result"]["error"], 2);
    assert!(err(&o).starts_with(BUDGET_LINE), "{}", err(&o));
}

#[test]
fn an_error_row_carries_the_code_its_error_ends_a_run_with() {
    let dir = scratch("row-codes", &[("g.ldh", GAME)]);
    let o = ldh(&dir, &["test", "g.ldh", "--json", "--step-budget", "50"]);
    let v = json(&o);
    let tests = &v["result"]["tests"];
    assert_eq!(tests[0]["error"]["code"], "budget_exhausted");
    assert_eq!(tests[1]["error"]["code"], "debug_check");
    assert_eq!(tests[1]["error"]["check"], "overflow");
}

#[test]
fn a_game_with_no_tests_passes_and_says_it_has_none() {
    let dir = scratch("no-tests", &[("g.ldh", NO_TESTS)]);
    let o = ldh(&dir, &["test", "g.ldh"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o), "0 tests: 0 pass, 0 fail, 0 rom-only, 0 error\n");
    assert_eq!(
        err(&o),
        "warning: the game has no test blocks; `ldh help tests` shows how to write one\n"
    );
    let o = ldh(&dir, &["test", "g.ldh", "--json"]);
    assert_eq!(o.status.code(), Some(0));
    let v = json(&o);
    assert_eq!(v["ok"], true);
    assert_eq!(
        v["warnings"],
        serde_json::json!(["the game has no test blocks; `ldh help tests` shows how to write one"])
    );
    assert_eq!(err(&o), "");
}

#[test]
fn trace_and_run_print_the_unapplied_keys_warning_on_stderr() {
    let dir = scratch("unapplied", &[("g.ldh", NO_TESTS)]);
    let warning = "warning: not applied, at or past tick 4: B@6\n";
    let o = ldh(
        &dir,
        &["run", "g.ldh", "--logic-ticks", "4", "--keys", "B@6"],
    );
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o), "ran 4 of 4 logic ticks; scene Play\n");
    assert_eq!(err(&o), warning);
    let o = ldh(
        &dir,
        &["trace", "g.ldh", "--logic-ticks", "4", "--keys", "B@6"],
    );
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(err(&o), warning);
}

/// The wall guard's remedy fits the verb: `ldh test` has no
/// `--logic-ticks`, so it names `--only` (the integrator's follow-up).
#[test]
fn the_wall_guards_remedy_in_test_names_only_not_logic_ticks() {
    use ldh::game::{Guarded, WallGuard};
    let guard = WallGuard::new(None);
    let e = guard.error(Guarded::Test { name: "T1" }, 7);
    assert_eq!(
        e.message,
        "the test T1 took more than 60 s of host time, stopped after 7 logic ticks"
    );
    assert_eq!(
        e.remedy,
        "host time ran out, not a budget of the game's: retry, raise --wall-guard SECONDS \
         (up to 3600), or run fewer tests with --only ID"
    );
    let e = guard.error(Guarded::Run { logic_ticks: 100 }, 7);
    assert_eq!(
        e.message,
        "the run took more than 60 s of host time, stopped after 7 of 100 logic ticks"
    );
    assert!(
        e.remedy.ends_with("or run fewer --logic-ticks"),
        "{}",
        e.remedy
    );
}
