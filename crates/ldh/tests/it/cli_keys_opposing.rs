//! D-KEYS-OPPOSING on every verb that reads a key script (04 ▸ 3; 08;
//! rulings ▸ Twelfth round 16), ported from S2's retired test_interp_keys.py ▸
//! `test_cli_refuses_opposing_script`: `ldh run` and `ldh trace` refuse a
//! `--keys` or `--keys-file` script that holds Up with Down or Left with
//! Right, exit 2 as for any bad key script, and `ldh test` refuses a test
//! block that does at the tick that would hold them. A script whose keys
//! merely share a tick still runs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const GAME: &str = "\
game Demo { target: dmg, edition: 1 }
var n: u8 = 0
scene Play {
  every frame { n += 1 }
  loop { yield }
}
start Play

test Fine \"a press\" {
  press a
  expect n == 1
}

test Mash \"both directions\" {
  tick 2
  press left, right
}
";

const MESSAGE: &str = "D-KEYS-OPPOSING: key script holds left and right together at tick 12; phase 1 reads that as neither";

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("cli-keys-opposing")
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

fn out(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn err(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn exits(o: &Output, code: i32) {
    assert_eq!(o.status.code(), Some(code), "{}{}", out(o), err(o));
}

fn refused(o: &Output, message: &str) {
    exits(o, 2);
    assert!(err(o).contains(message), "{}", err(o));
    assert!(
        err(o).contains("remedy: release one before pressing the other"),
        "{}",
        err(o)
    );
}

#[test]
fn trace_refuses_a_script_that_holds_left_and_right() {
    let dir = scratch("trace");
    let o = ldh(
        &dir,
        &[
            "trace",
            "game.ldh",
            "--logic-ticks",
            "30",
            "--keys",
            "LEFT@12 RIGHT@12",
        ],
    );
    refused(&o, MESSAGE);
    assert_eq!(out(&o), "", "no tick ran");
}

#[test]
fn run_refuses_it_and_names_up_and_down_and_the_tick() {
    let dir = scratch("run");
    let o = ldh(
        &dir,
        &[
            "run",
            "game.ldh",
            "--logic-ticks",
            "30",
            "--keys",
            "DOWN@3 UP@3 A@3",
        ],
    );
    refused(
        &o,
        "D-KEYS-OPPOSING: key script holds up and down together at tick 3; phase 1 reads that as neither",
    );
}

/// `ldh measure` replays the script on the ROM, where gbcli would mask one
/// of the pair, so it refuses before it builds anything.
#[test]
fn measure_refuses_it_before_it_builds() {
    let dir = scratch("measure");
    let o = ldh(
        &dir,
        &[
            "measure",
            "game.ldh",
            "--logic-ticks",
            "30",
            "--keys",
            "LEFT@12 RIGHT@12",
        ],
    );
    refused(&o, MESSAGE);
    assert_eq!(out(&o), "");
}

#[test]
fn a_keys_file_is_read_the_same_way() {
    let dir = scratch("file");
    fs::write(dir.join("mash.keys"), "# mash\nLEFT@12\nRIGHT@12\n").unwrap();
    let o = ldh(
        &dir,
        &[
            "trace",
            "game.ldh",
            "--logic-ticks",
            "30",
            "--keys-file",
            "mash.keys",
        ],
    );
    refused(&o, MESSAGE);
}

#[test]
fn a_pair_built_across_two_keys_values_is_refused() {
    let dir = scratch("two-values");
    let o = ldh(
        &dir,
        &[
            "run",
            "game.ldh",
            "--logic-ticks",
            "30",
            "--keys",
            "LEFT@5",
            "--keys",
            "RIGHT@12",
        ],
    );
    refused(&o, MESSAGE);
}

#[test]
fn the_refusal_is_the_envelopes_error_in_json() {
    let dir = scratch("json");
    let o = ldh(
        &dir,
        &[
            "trace",
            "game.ldh",
            "--logic-ticks",
            "30",
            "--keys",
            "LEFT@12 RIGHT@12",
            "--json",
        ],
    );
    exits(&o, 2);
    let v: serde_json::Value = serde_json::from_str(out(&o).trim()).unwrap();
    assert_eq!(v["error"]["code"], "bad_request", "{v}");
    assert!(
        v["error"]["message"].as_str().unwrap().contains(MESSAGE),
        "{v}"
    );
}

#[test]
fn keys_that_share_a_tick_without_opposing_still_run() {
    let dir = scratch("clean");
    for verb in ["trace", "run"] {
        let o = ldh(
            &dir,
            &[
                verb,
                "game.ldh",
                "--logic-ticks",
                "30",
                "--keys",
                "RIGHT@12 A@12 -RIGHT@14 UP@14 LEFT@14 START@14",
            ],
        );
        exits(&o, 0);
        assert!(!err(&o).contains("D-KEYS-OPPOSING"), "{}", err(&o));
    }
}

#[test]
fn releasing_one_before_pressing_the_other_runs() {
    let dir = scratch("released");
    let o = ldh(
        &dir,
        &[
            "run",
            "game.ldh",
            "--logic-ticks",
            "30",
            "--keys",
            "LEFT@12 -LEFT@13 RIGHT@13",
        ],
    );
    exits(&o, 0);
}

#[test]
fn a_pair_that_would_start_past_the_last_tick_is_not_a_refusal() {
    let dir = scratch("past");
    let o = ldh(
        &dir,
        &[
            "run",
            "game.ldh",
            "--logic-ticks",
            "30",
            "--keys",
            "LEFT@40 RIGHT@40",
        ],
    );
    exits(&o, 0);
    assert!(!err(&o).contains("D-KEYS-OPPOSING"), "{}", err(&o));
}

#[test]
fn test_refuses_a_block_that_presses_both_directions_naming_the_tick() {
    let dir = scratch("test");
    let o = ldh(&dir, &["test", "game.ldh"]);
    exits(&o, 2);
    assert!(
        err(&o).contains(
            "test Mash: D-KEYS-OPPOSING: key script holds left and right together at tick 2; phase 1 reads that as neither"
        ),
        "{}",
        err(&o)
    );
    assert!(
        err(&o).contains("remedy: release one before pressing the other"),
        "{}",
        err(&o)
    );
    // The test before it still ran and passed.
    assert!(out(&o).contains("Fine"), "{}", out(&o));
}

/// The ROM never sees the pair: the harness refuses before the tick runs
/// on either side.
#[test]
fn test_on_both_and_on_rom_refuse_it_the_same_way() {
    let Some(bin) = crate::rv102_probes::gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch("test-on");
    for on in ["both", "rom"] {
        let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
            .args(["test", "game.ldh", "--on", on])
            .current_dir(&dir)
            .env("LDH_GBCLI", &bin)
            .output()
            .expect("the ldh binary runs");
        exits(&o, 2);
        assert!(
            err(&o).contains(
                "test Mash: D-KEYS-OPPOSING: key script holds left and right together at tick 2"
            ),
            "--on {on}: {}",
            err(&o)
        );
    }
}

#[test]
fn test_only_a_clean_block_passes_beside_the_refused_one() {
    let dir = scratch("test-only");
    let o = ldh(&dir, &["test", "game.ldh", "--only", "Fine"]);
    exits(&o, 0);
}
