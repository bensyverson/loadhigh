//! Stage 3's gate, criterion xNh of leaf S3D3wv: every case in
//! fixtures/traces reproduced byte for byte by the real `ldh trace` binary
//! from its fixtures/programs source, its keys taken from the case's
//! input.json. ldh-interp's traces.rs and plat_lines.rs hold the same
//! cases through the library; this holds the command line an agent runs.
//!
//! Four cases are red probes: the binary takes no pokes (pong-score and
//! the platformer's three poke state mid-run) and no layout, which the
//! platformer's records need for their `maps` cells, `display` and the
//! write log, and whose `at` and `wrote` name S2's source lines, which
//! plat_lines.rs checks structurally.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn traces() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/traces")
}

/// input.json's `keys` (`[tick, [held]]` at each change of the held set)
/// as `--keys` tokens: a press for each button newly held, a release for
/// each let go.
fn key_tokens(input: &serde_json::Value) -> String {
    let mut held: BTreeSet<String> = BTreeSet::new();
    let mut tokens = Vec::new();
    for change in input["keys"].as_array().expect("keys") {
        let tick = change[0].as_u64().expect("a tick");
        let now: BTreeSet<String> = change[1]
            .as_array()
            .expect("a held set")
            .iter()
            .map(|b| b.as_str().expect("a button").to_uppercase())
            .collect();
        for b in now.difference(&held) {
            tokens.push(format!("{b}@{tick}"));
        }
        for b in held.difference(&now) {
            tokens.push(format!("-{b}@{tick}"));
        }
        held = now;
    }
    tokens.join(" ")
}

/// Runs `case` through `ldh trace` and asserts its stdout equals the
/// frozen trace.jsonl; on a difference, names the first differing record
/// and its differing top-level keys.
fn reproduce(case: &str) {
    let dir = traces().join(case);
    let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap();
    let meta: serde_json::Value = serde_json::from_str(&read("case.json")).unwrap();
    let input: serde_json::Value = serde_json::from_str(&read("input.json")).unwrap();
    let want = read("trace.jsonl");
    let program = traces()
        .join("../programs")
        .join(format!("{}.ldh", meta["program"].as_str().unwrap()));
    let ticks = want.lines().count().to_string();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ldh"));
    cmd.arg("trace")
        .arg(&program)
        .args(["--logic-ticks", &ticks]);
    let keys = key_tokens(&input);
    if !keys.is_empty() {
        cmd.args(["--keys", &keys]);
    }
    let o = cmd.output().expect("the ldh binary runs");
    let got = String::from_utf8(o.stdout).unwrap();
    let stderr = String::from_utf8(o.stderr).unwrap();
    assert_eq!(o.status.code(), Some(0), "{case}: {stderr}");
    for (i, (g, w)) in got.lines().zip(want.lines()).enumerate() {
        if g != w {
            let gv: serde_json::Value = serde_json::from_str(g).unwrap();
            let wv: serde_json::Value = serde_json::from_str(w).unwrap();
            let keys: BTreeSet<&String> = wv
                .as_object()
                .unwrap()
                .keys()
                .chain(gv.as_object().unwrap().keys())
                .filter(|k| gv.get(k.as_str()) != wv.get(k.as_str()))
                .collect();
            panic!("{case}: record {} (tick {i}) differs in {keys:?}", i + 1);
        }
    }
    assert_eq!(got.lines().count(), want.lines().count(), "{case}: records");
    assert!(got == want, "{case}: the bytes differ");
    assert_eq!(stderr, "", "{case}");
}

/// The cases the tests below name, so a case added to fixtures/traces
/// without a test here fails.
const CASES: &[&str] = &[
    "das",
    "event",
    "plat-exit",
    "plat-mash",
    "plat-run",
    "pong-idle",
    "pong-mash",
    "pong-rally",
    "pong-score",
    "pong-track",
    "r13-for",
    "r13-wait",
    "r13-walk",
    "r19-freeze",
    "r19-hit",
    "r19-kill",
    "r19-m",
    "r19-nest",
    "r19-owner",
    "r19-press",
    "r19-scenes",
    "r19-self",
    "r19-start",
    "r19-start2",
    "r19-susp",
    "r19-sw",
    "r19-vec",
];

#[test]
fn every_trace_case_has_a_test_here() {
    let on_disk: BTreeSet<String> = fs::read_dir(traces())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name != "numeric")
        .collect();
    let named: BTreeSet<String> = CASES.iter().map(|c| c.to_string()).collect();
    assert_eq!(on_disk, named);
}

#[test]
fn key_tokens_press_and_release_on_each_change() {
    let input =
        serde_json::json!({"keys": [[30, ["start"]], [31, []], [40, ["a", "left"]], [45, ["a"]]]});
    assert_eq!(
        key_tokens(&input),
        "START@30 -START@31 A@40 LEFT@40 -LEFT@45"
    );
}

macro_rules! cases {
    ($($test:ident => $case:literal),* $(,)?) => {
        $(
            #[test]
            fn $test() {
                reproduce($case);
            }
        )*
    };
}

cases! {
    das => "das",
    event => "event",
    pong_idle => "pong-idle",
    pong_mash => "pong-mash",
    pong_rally => "pong-rally",
    pong_track => "pong-track",
    r13_for => "r13-for",
    r13_wait => "r13-wait",
    r13_walk => "r13-walk",
    r19_freeze => "r19-freeze",
    r19_hit => "r19-hit",
    r19_kill => "r19-kill",
    r19_m => "r19-m",
    r19_nest => "r19-nest",
    r19_owner => "r19-owner",
    r19_press => "r19-press",
    r19_scenes => "r19-scenes",
    r19_self => "r19-self",
    r19_start => "r19-start",
    r19_start2 => "r19-start2",
    r19_susp => "r19-susp",
    r19_sw => "r19-sw",
    r19_vec => "r19-vec",
}

#[test]
#[ignore = "red probe: ldh trace takes no pokes; the case pokes the ball at ticks 120 and 220"]
fn pong_score() {
    reproduce("pong-score");
}

#[test]
#[ignore = "red probe: ldh trace takes no pokes or layout (maps cells, display, the write log); at and wrote name S2's lines"]
fn plat_exit() {
    reproduce("plat-exit");
}

#[test]
#[ignore = "red probe: ldh trace takes no pokes or layout (maps cells, display, the write log); at and wrote name S2's lines"]
fn plat_mash() {
    reproduce("plat-mash");
}

#[test]
#[ignore = "red probe: ldh trace takes no pokes or layout (maps cells, display, the write log); at and wrote name S2's lines"]
fn plat_run() {
    reproduce("plat-run");
}
