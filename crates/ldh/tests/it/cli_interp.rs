//! `ldh run`, `ldh trace` and `ldh test` driven as an agent drives them:
//! argv in, bytes and an exit code out, on a copy of fixtures/programs'
//! Pong and on small games written to a temp directory (criteria NU9 and
//! zII of leaf wIXxG4).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// `hp += 10` overflows its `u8` in tick 3.
const OVERFLOW: &str = "\
game Demo { target: dmg, edition: 1 }
var hp: u8 = 250
scene Play {
  wait 3
  hp += 10
  wait 1
}
start Play
";

/// The help topic's shop, with a passing test, a failing one (two presses
/// back to back are one edge), a ROM-only one and one a debug check stops.
const SHOP: &str = "\
game Shop { target: dmg, edition: 1 }
var gold: u16 = 20
scene Shop {
  loop {
    wait press a
    if gold >= 5 { gold -= 5 }
  }
}
start Shop

test T1 \"a press buys one\" {
  tick 1
  press a
  expect gold == 15
}

test T2 \"two presses buy two\" {
  tick 1
  press a
  press a
  expect gold == 10
}

test T3 \"lag is the ROM's\" {
  expect lag == 0
}

test T4 \"gold wraps\" {
  set gold = 65535
  set gold = gold + 1
}
";

/// A tick that runs 100 iterations: past a step budget of 50.
const LONG_TICK: &str = "\
game Demo { target: dmg, edition: 1 }
var x: u16 = 0
scene Play {
  repeat 100 { x += 1 }
  wait 1
}
start Play
";

/// A task with no wait: D-TASK-NEVER-WAITS, an error.
const FAILING: &str = "\
game Demo { target: dmg, edition: 1 }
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

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// A fresh directory holding `files`.
fn scratch(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-interp")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a scratch directory");
    for (rel, text) in files {
        fs::write(dir.join(rel), text).unwrap();
    }
    dir
}

/// A scratch directory holding fixtures/programs/pong.ldh.
fn pong_dir(name: &str) -> PathBuf {
    let pong = fs::read_to_string(fixtures().join("programs/pong.ldh")).unwrap();
    scratch(name, &[("pong.ldh", &pong)])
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

/// pong-idle's input.json as a key script.
const PONG_IDLE_KEYS: &str =
    "START@30 -START@31 START@330 -START@331 START@630 -START@631 START@930 -START@931";

// ---- trace -------------------------------------------------------------

/// Criterion zII: a frozen trace, reproduced from the command line.
#[test]
fn trace_reproduces_the_frozen_pong_idle_trace_byte_for_byte() {
    let dir = pong_dir("trace-pong-idle");
    let o = ldh(
        &dir,
        &[
            "trace",
            "pong.ldh",
            "--logic-ticks",
            "1200",
            "--keys",
            PONG_IDLE_KEYS,
        ],
    );
    exits(&o, 0);
    let want = fs::read_to_string(fixtures().join("traces/pong-idle/trace.jsonl")).unwrap();
    assert!(
        out(&o) == want,
        "the trace differs from fixtures/traces/pong-idle"
    );
    assert_eq!(err(&o), "");
}

#[test]
fn trace_takes_its_keys_from_a_file_too() {
    let dir = pong_dir("trace-keys-file");
    fs::write(dir.join("idle.keys"), "# pong-idle\nSTART@30 -START@31\n").unwrap();
    let a = ldh(
        &dir,
        &[
            "trace",
            "pong.ldh",
            "--logic-ticks",
            "60",
            "--keys-file",
            "idle.keys",
        ],
    );
    let b = ldh(
        &dir,
        &[
            "trace",
            "pong.ldh",
            "--logic-ticks",
            "60",
            "--keys",
            "START@30 -START@31",
        ],
    );
    exits(&a, 0);
    assert_eq!(out(&a), out(&b));
    assert_eq!(out(&a).lines().count(), 60);
}

#[test]
fn trace_needs_logic_ticks() {
    let dir = pong_dir("trace-no-ticks");
    let o = ldh(&dir, &["trace", "pong.ldh"]);
    exits(&o, 2);
    assert_eq!(
        err(&o),
        "ldh: bad_request: `ldh trace` needs --logic-ticks N\n\
         remedy: pass the ticks to trace: ldh trace pong.ldh --logic-ticks 600\n"
    );
}

#[test]
fn trace_json_wraps_the_records() {
    let dir = pong_dir("trace-json");
    let o = ldh(&dir, &["trace", "pong.ldh", "--logic-ticks", "3", "--json"]);
    exits(&o, 0);
    let v = json(&o);
    assert_eq!(v["ok"], true);
    assert_eq!(v["result"]["logic_ticks"], 3);
    assert_eq!(v["result"]["records"].as_array().unwrap().len(), 3);
    assert_eq!(v["result"]["records"][2]["tick"], 3);
    assert_eq!(v["result"]["stopped"], serde_json::Value::Null);
}

#[test]
fn a_debug_check_in_a_trace_ends_it_with_exit_1() {
    let dir = scratch("trace-debug", &[("hp.ldh", OVERFLOW)]);
    let o = ldh(&dir, &["trace", "hp.ldh", "--logic-ticks", "10"]);
    exits(&o, 1);
    assert_eq!(out(&o).lines().count(), 3);
    assert_eq!(
        err(&o),
        "ldh: debug_check: a debug check fired in tick 3: 250 + 10 does not fit u8 (the ROM gives 4)\n\
         remedy: the records above are the ticks before it; pass --allow-debug to exit 0\n"
    );
    let o = ldh(
        &dir,
        &["trace", "hp.ldh", "--logic-ticks", "10", "--allow-debug"],
    );
    exits(&o, 0);
}

// ---- run ---------------------------------------------------------------

#[test]
fn run_prints_the_ticks_it_ran_and_the_scene() {
    let dir = pong_dir("run-pong");
    let o = ldh(
        &dir,
        &[
            "run",
            "pong.ldh",
            "--logic-ticks",
            "40",
            "--keys",
            "START@30 -START@31",
        ],
    );
    exits(&o, 0);
    assert_eq!(out(&o), "ran 40 of 40 logic ticks; scene Play\n");
    assert_eq!(err(&o), "");
}

#[test]
fn run_without_logic_ticks_runs_600() {
    let dir = pong_dir("run-default");
    let o = ldh(&dir, &["run", "pong.ldh"]);
    exits(&o, 0);
    assert_eq!(out(&o), "ran 600 of 600 logic ticks; scene Title\n");
}

/// Leaf 16wyem: `--state` shows a `var` array's elements, `vars.a[i]`, as
/// the trace's record names them, and a run without `--state` is as it was.
#[test]
fn run_state_includes_array_vars() {
    let game = "game Arr { target: dmg, edition: 1 }\nvar a: u8[3] = [1, 2, 3]\nvar w: u16[2] = [300, 400]\nvar n: u8 = 0\nscene S {\n  every frame {\n    a[n % 3] +%= 1\n    n += 1\n  }\n  loop { yield }\n}\nstart S\n";
    let dir = scratch("run-state-arrays", &[("arr.ldh", game)]);
    let o = ldh(&dir, &["run", "arr.ldh", "--logic-ticks", "2", "--state"]);
    exits(&o, 0);
    let text = out(&o);
    for row in [
        "vars.a[0] 2\n",
        "vars.a[1] 3\n",
        "vars.a[2] 3\n",
        "vars.w[0] 300\n",
        "vars.w[1] 400\n",
        "vars.n 2\n",
    ] {
        assert!(text.contains(row), "missing {row:?} in {text}");
    }
    let plain = ldh(&dir, &["run", "arr.ldh", "--logic-ticks", "2"]);
    exits(&plain, 0);
    assert_eq!(out(&plain), "ran 2 of 2 logic ticks; scene S\n");
}

#[test]
fn run_state_prints_the_compared_state_as_rows_that_poke() {
    let dir = pong_dir("run-state");
    let o = ldh(
        &dir,
        &[
            "run",
            "pong.ldh",
            "--logic-ticks",
            "2",
            "--scene",
            "Play",
            "--state",
        ],
    );
    exits(&o, 0);
    // Every actor carries the root fields (anim, flip, frame, pal,
    // visible), as the frozen traces do; Play's serve has stepped the
    // default stream once.
    let actor = |who: &str, own: &[(&str, &str)]| {
        let mut rows: Vec<(String, String)> = [
            ("anim", "0"),
            ("flip", "0"),
            ("frame", "0"),
            ("pal", "0"),
            ("visible", "1"),
        ]
        .iter()
        .chain(own)
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
        rows.sort();
        rows.iter()
            .map(|(k, v)| format!("actors.{who}.{k} {v}\n"))
            .collect::<String>()
    };
    let want = format!(
        "ran 2 of 2 logic ticks; scene Play\n\
         tick 2\nscene Play\ncamera.x 0\ncamera.y 0\n\
         vars.loser 0\nvars.p1 0\nvars.p2 0\npools.paddles 2\nrng.default 33153\n{}{}{}",
        actor(
            "Paddle[0]",
            &[("cpu", "0"), ("pos.x", "2048"), ("pos.y", "16384")]
        ),
        actor(
            "Paddle[1]",
            &[("cpu", "1"), ("pos.x", "36864"), ("pos.y", "16384")]
        ),
        actor(
            "Ball[0]",
            &[
                ("hits", "0"),
                ("moving", "0"),
                ("pos.x", "19456"),
                ("pos.y", "18432"),
                ("vx", "-1"),
                ("vy", "1"),
            ]
        ),
    );
    assert_eq!(out(&o), want);
}

#[test]
fn run_trace_writes_the_records_and_says_so() {
    let dir = pong_dir("run-trace");
    let o = ldh(
        &dir,
        &[
            "run",
            "pong.ldh",
            "--logic-ticks",
            "1200",
            "--keys",
            PONG_IDLE_KEYS,
            "--trace",
            "idle.jsonl",
        ],
    );
    exits(&o, 0);
    assert_eq!(
        out(&o),
        "ran 1200 of 1200 logic ticks; scene Title\ntrace idle.jsonl: 1200 records\n"
    );
    let want = fs::read_to_string(fixtures().join("traces/pong-idle/trace.jsonl")).unwrap();
    assert!(fs::read_to_string(dir.join("idle.jsonl")).unwrap() == want);
}

#[test]
fn a_debug_check_stops_the_run_with_exit_1_unless_allowed() {
    let dir = scratch("run-debug", &[("hp.ldh", OVERFLOW)]);
    let o = ldh(&dir, &["run", "hp.ldh", "--logic-ticks", "10"]);
    exits(&o, 1);
    let want = "ran 3 of 10 logic ticks; scene Play\n\
                debug check in tick 3: 250 + 10 does not fit u8 (the ROM gives 4)\n";
    assert_eq!(out(&o), want);
    assert_eq!(err(&o), "");
    let o = ldh(
        &dir,
        &["run", "hp.ldh", "--logic-ticks", "10", "--allow-debug"],
    );
    exits(&o, 0);
    assert_eq!(out(&o), want);
}

#[test]
fn run_json_carries_the_stop() {
    let dir = scratch("run-debug-json", &[("hp.ldh", OVERFLOW)]);
    let o = ldh(&dir, &["run", "hp.ldh", "--logic-ticks", "10", "--json"]);
    exits(&o, 1);
    let v = json(&o);
    assert_eq!(v["ok"], true);
    let r = &v["result"];
    assert_eq!(
        (r["logic_ticks"].as_u64(), r["ran"].as_u64()),
        (Some(10), Some(3))
    );
    assert_eq!(r["scene"], "Play");
    assert_eq!(r["stopped"]["tick"], 3);
    assert_eq!(r["stopped"]["check"], "overflow");
    assert_eq!(
        r["stopped"]["message"],
        "250 + 10 does not fit u8 (the ROM gives 4)"
    );
}

#[test]
fn a_key_event_past_the_last_tick_is_the_envelopes_warning_in_json() {
    let dir = pong_dir("run-unapplied-json");
    let o = ldh(
        &dir,
        &[
            "run",
            "pong.ldh",
            "--logic-ticks",
            "10",
            "--keys",
            "B@12",
            "--json",
        ],
    );
    exits(&o, 0);
    let v = json(&o);
    assert_eq!(
        v["warnings"],
        serde_json::json!(["not applied, at or past tick 10: B@12"])
    );
    assert_eq!(v["result"]["unapplied_keys"], serde_json::json!(["B@12"]));
}

#[test]
fn a_key_event_past_the_last_tick_is_a_warning() {
    let dir = pong_dir("run-unapplied");
    let o = ldh(
        &dir,
        &[
            "run",
            "pong.ldh",
            "--logic-ticks",
            "10",
            "--keys",
            "A@3 -A@10 B@12",
        ],
    );
    exits(&o, 0);
    // On stderr, as `ldh trace` prints it (the integrator's decision on
    // review rv72: one stream for the CLI's warnings); it was on stdout.
    assert_eq!(out(&o), "ran 10 of 10 logic ticks; scene Title\n");
    assert_eq!(
        err(&o),
        "warning: not applied, at or past tick 10: -A@10 B@12\n"
    );
}

#[test]
fn the_step_budget_is_a_run_option_and_running_past_it_is_exit_3() {
    let dir = scratch("run-steps", &[("long.ldh", LONG_TICK)]);
    let o = ldh(
        &dir,
        &[
            "run",
            "long.ldh",
            "--logic-ticks",
            "2",
            "--step-budget",
            "50",
        ],
    );
    exits(&o, 3);
    // What ran before the stop prints, as a debug check's stop prints it
    // (review rv75b F1): no tick finished here.
    assert_eq!(out(&o), "ran 0 of 2 logic ticks; scene Play\n");
    assert_eq!(
        err(&o),
        "ldh: budget_exhausted: a tick ran past the step budget in tick 0, at `x += 1`\n\
         remedy: a loop or emit cycle runs away, or the tick is meant to be this long: \
         raise --step-budget N (default 4194304)\n"
    );
    let o = ldh(&dir, &["run", "long.ldh", "--logic-ticks", "2"]);
    exits(&o, 0);
}

#[test]
#[ignore = "pre-release: it waits a second of host time for the wall guard"]
fn prerelease_timing_the_wall_guard_is_exit_3_told_apart_from_the_step_budget() {
    let dir = pong_dir("run-wall");
    let o = ldh(
        &dir,
        &[
            "run",
            "pong.ldh",
            "--logic-ticks",
            "4000000000",
            "--wall-guard",
            "1",
        ],
    );
    exits(&o, 3);
    let e = err(&o);
    assert!(
        e.starts_with("ldh: wall_guard: the run took more than 1 s of host time, stopped after "),
        "{e}"
    );
    assert!(
        e.ends_with(
            "remedy: host time ran out, not a budget of the game's: retry, raise \
             --wall-guard SECONDS (up to 3600), or run fewer --logic-ticks\n"
        ),
        "{e}"
    );
}

#[test]
fn run_refuses_its_usage_errors_with_exit_2() {
    let dir = pong_dir("run-usage");
    for (args, line) in [
        (
            &["run", "pong.ldh", "--rand-seed", "0"][..],
            "ldh: bad_request: --rand-seed 0 never changes: the default stream at state 0 stays at 0\n",
        ),
        (
            &["run", "pong.ldh", "--rand-seed", "70000"][..],
            "ldh: bad_request: --rand-seed takes 1 to 65535, not `70000`\n",
        ),
        (
            &["run", "pong.ldh", "--keys", "A@1 X@3"][..],
            "ldh: bad_request: bad key event `X@3`: `X` isn't a button\n",
        ),
        (
            &["run", "pong.ldh", "--scene", "Nope"][..],
            "ldh: bad_request: no scene `Nope`; the game's scenes: Play, Result, Title\n",
        ),
        (
            &["run", "pong.ldh", "--logic-ticks", "many"][..],
            "ldh: bad_request: --logic-ticks takes a count of ticks, not `many`\n",
        ),
        (
            &["run", "pong.ldh", "--wall-guard", "0"][..],
            "ldh: bad_request: the wall guard is whole seconds from 1 to 3600, not \"0\"\n",
        ),
        (
            &["run", "pong.ldh", "--frob"][..],
            "ldh: bad_request: `ldh run` has no flag --frob\n",
        ),
    ] {
        let o = ldh(&dir, args);
        exits(&o, 2);
        assert!(err(&o).starts_with(line), "{args:?}: {}", err(&o));
        assert_eq!(out(&o), "", "{args:?}");
    }
}

#[test]
fn a_game_that_does_not_check_does_not_run() {
    let dir = scratch("run-failing", &[("bad.ldh", FAILING)]);
    for verb in ["run", "trace", "test"] {
        let mut args = vec![verb, "bad.ldh"];
        if verb == "trace" {
            args.extend(["--logic-ticks", "1"]);
        }
        let o = ldh(&dir, &args);
        exits(&o, 4);
        let e = err(&o);
        assert!(
            e.starts_with(
                "ldh: check_failed: bad.ldh does not check: 1 error; the first is bad.ldh:3:"
            ),
            "{verb}: {e}"
        );
        assert!(
            e.ends_with(
                "remedy: ldh check bad.ldh lists every error; a game runs once it checks\n"
            ),
            "{e}"
        );
    }
}

#[test]
fn run_and_trace_and_test_help_print_their_pages() {
    let dir = scratch("interp-help", &[]);
    for verb in ["run", "trace", "test"] {
        let o = ldh(&dir, &[verb, "--help"]);
        exits(&o, 0);
        assert_eq!(out(&o), ldh_help::help(&[verb]).unwrap().text());
    }
}

// ---- test --------------------------------------------------------------

/// The platformer's eight test blocks, spike S2's F1 to F8, all pass under
/// the binary (leaf wIXxG4).
#[test]
fn the_platformers_f1_to_f8_pass_under_ldh_test() {
    let o = ldh(&fixtures().join("programs"), &["test", "plat.ldh"]);
    exits(&o, 0);
    let text = out(&o);
    for f in 1..=8 {
        assert!(text.contains(&format!("F{f} pass ")), "{text}");
    }
    assert!(
        text.ends_with("8 tests: 8 pass, 0 fail, 0 rom-only, 0 error\n"),
        "{text}"
    );
}

#[test]
fn test_reports_each_test_and_exits_1_on_a_failure() {
    let dir = scratch("test-shop", &[("shop.ldh", SHOP)]);
    let o = ldh(&dir, &["test", "shop.ldh"]);
    exits(&o, 1);
    assert_eq!(
        out(&o),
        "T1 pass \"a press buys one\"\n\
         T2 fail \"two presses buy two\"\n  \
           shop.ldh:21:3: expect gold == 10\n  \
           gold == 10 is false: gold is 15\n\
         T3 rom-only \"lag is the ROM's\"\n  \
           shop.ldh:25:3: expect lag == 0\n\
         T4 error \"gold wraps\"\n  \
           shop.ldh:30:3: set gold = gold + 1\n  \
           a debug check fired in the test's own statements before tick 0: \
           65535 + 1 does not fit u16 (the ROM gives 0)\n\
         4 tests: 1 pass, 1 fail, 1 rom-only, 1 error\n"
    );
    assert_eq!(err(&o), "");
}

#[test]
fn test_only_runs_one_test_and_a_pass_is_exit_0() {
    let dir = scratch("test-only", &[("shop.ldh", SHOP)]);
    let o = ldh(&dir, &["test", "shop.ldh", "--only", "T1"]);
    exits(&o, 0);
    assert_eq!(
        out(&o),
        "T1 pass \"a press buys one\"\n1 test: 1 pass, 0 fail, 0 rom-only, 0 error\n"
    );
    let o = ldh(&dir, &["test", "shop.ldh", "--only", "T3"]);
    exits(&o, 0);
    let o = ldh(&dir, &["test", "shop.ldh", "--only", "T9"]);
    exits(&o, 2);
    assert_eq!(
        err(&o),
        "ldh: bad_request: no test `T9`; the game's tests: T1, T2, T3, T4\n\
         remedy: pass one of them to --only, or leave it out to run them all\n"
    );
}

#[test]
fn test_json_lists_each_test() {
    let dir = scratch("test-json", &[("shop.ldh", SHOP)]);
    let o = ldh(&dir, &["test", "shop.ldh", "--json"]);
    exits(&o, 1);
    let v = json(&o);
    assert_eq!(v["ok"], true);
    let r = &v["result"];
    assert_eq!((r["pass"].as_u64(), r["fail"].as_u64()), (Some(1), Some(1)));
    assert_eq!(
        (r["rom_only"].as_u64(), r["error"].as_u64()),
        (Some(1), Some(1))
    );
    let t2 = &r["tests"][1];
    assert_eq!(t2["name"], "T2");
    assert_eq!(t2["status"], "fail");
    assert_eq!(t2["line"], 17);
    assert_eq!(t2["failure"]["line"], 21);
    assert_eq!(t2["failure"]["statement"], "expect gold == 10");
    assert_eq!(t2["failure"]["message"], "gold == 10 is false: gold is 15");
    assert_eq!(r["tests"][2]["rom_only"][0]["statement"], "expect lag == 0");
    assert_eq!(r["tests"][3]["error"]["check"], "overflow");
}

/// `--on rom` and `--on both` are built (leaf CLMZta; test_on_rom.rs).
#[test]
fn test_std_is_not_built() {
    let dir = scratch("test-on-rom", &[("shop.ldh", SHOP)]);
    for (args, line) in [
        (
            &["test", "shop.ldh", "--std"][..],
            "ldh: not_built: ldh test --std is not built yet\n",
        ),
        (
            &["test", "shop.ldh", "--on", "moon"][..],
            "ldh: bad_request: --on takes interp, rom or both, not `moon`\n",
        ),
    ] {
        let o = ldh(&dir, args);
        exits(&o, 2);
        assert!(err(&o).starts_with(line), "{args:?}: {}", err(&o));
    }
    let o = ldh(
        &dir,
        &["test", "shop.ldh", "--on", "interp", "--only", "T1"],
    );
    exits(&o, 0);
}
