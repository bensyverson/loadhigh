//! The leaf's first criterion: each case in fixtures/traces is
//! reproduced byte for byte from its fixtures/programs source and its
//! input.json, one case per test so progress shows case by case. Pong's
//! five cases reproduce (leaf qNbiK8). The record carries what the case's
//! layout lists (`TraceShape::from_layout`: the `ram` map cells, and
//! `display` where it lists `$display`), and statements named by line with
//! the write log where it lists `$display` too: the S2 prototype set its
//! `lines` and `display` flags together, for S0 and the platformer only.
//! The platformer's `at` and `wrote` name statements by the S2
//! prototype's source lines (`@L`, `@K`), which no interpreter of
//! fixtures/programs can give byte for byte (06 ▸ Trace format: neither is
//! compared), so plat_lines.rs checks them structurally (leaf JOXGM2).

use std::fs;

use ldh_interp::TraceShape;
use ldh_ir::{Input, Layout, TraceRecord};

use crate::support::{fixtures, parse_clean, run_shaped};

/// A case's records and the frozen trace's lines.
pub(crate) fn case_records(case: &str) -> (Vec<TraceRecord>, String) {
    let dir = fixtures().join("traces").join(case);
    let meta: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("case.json")).unwrap()).unwrap();
    let program = meta["program"].as_str().unwrap();
    let path = fixtures().join("programs").join(format!("{program}.ldh"));
    let source = fs::read_to_string(&path).unwrap();
    let files = parse_clean(&format!("{program}.ldh"), &source);
    let input = Input::from_json(&fs::read_to_string(dir.join("input.json")).unwrap()).unwrap();
    let shape = match fs::read_to_string(dir.join("layout.json")) {
        Ok(text) => {
            let mut shape = TraceShape::from_layout(&Layout::from_json(&text).unwrap());
            shape.lines = shape.display;
            shape
        }
        Err(_) => TraceShape::default(),
    };
    let records = run_shaped(&files, &input, shape).unwrap_or_else(|e| panic!("{case}: {e:?}"));
    (
        records,
        fs::read_to_string(dir.join("trace.jsonl")).unwrap(),
    )
}

/// Runs `case` and asserts its trace equals the frozen one byte for byte;
/// on a difference, names the first differing tick and its top-level keys.
fn reproduce(case: &str) {
    let (records, want_text) = case_records(case);
    let got: Vec<String> = records.iter().map(|r| r.to_json_line()).collect();
    let want: Vec<&str> = want_text.lines().collect();
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        if g != w {
            let gv: serde_json::Value = serde_json::from_str(g).unwrap();
            let wv: serde_json::Value = serde_json::from_str(w).unwrap();
            let keys: Vec<&String> = wv
                .as_object()
                .unwrap()
                .keys()
                .filter(|k| gv.get(k.as_str()) != wv.get(k.as_str()))
                .collect();
            panic!(
                "{case}: record {} (tick {}) differs in {keys:?}\n got: {g}\nwant: {w}",
                i + 1,
                i
            );
        }
    }
    assert_eq!(got.len(), want.len(), "{case}: record count");
    let joined: String = got.iter().map(|l| format!("{l}\n")).collect();
    assert_eq!(joined, want_text, "{case}: bytes");
}

#[test]
fn das() {
    reproduce("das");
}

#[test]
fn event() {
    reproduce("event");
}

#[test]
fn r13_for() {
    reproduce("r13-for");
}

#[test]
fn r13_wait() {
    reproduce("r13-wait");
}

#[test]
fn r13_walk() {
    reproduce("r13-walk");
}

#[test]
fn r19_freeze() {
    reproduce("r19-freeze");
}

#[test]
fn r19_hit() {
    reproduce("r19-hit");
}

#[test]
fn r19_kill() {
    reproduce("r19-kill");
}

#[test]
fn r19_m() {
    reproduce("r19-m");
}

#[test]
fn r19_nest() {
    reproduce("r19-nest");
}

#[test]
fn r19_owner() {
    reproduce("r19-owner");
}

#[test]
fn r19_press() {
    reproduce("r19-press");
}

#[test]
fn r19_scenes() {
    reproduce("r19-scenes");
}

#[test]
fn r19_self() {
    reproduce("r19-self");
}

#[test]
fn r19_start() {
    reproduce("r19-start");
}

#[test]
fn r19_start2() {
    reproduce("r19-start2");
}

#[test]
fn r19_susp() {
    reproduce("r19-susp");
}

#[test]
fn r19_sw() {
    reproduce("r19-sw");
}

#[test]
fn r19_vec() {
    reproduce("r19-vec");
}

#[test]
fn pong_idle() {
    reproduce("pong-idle");
}

#[test]
fn pong_mash() {
    reproduce("pong-mash");
}

#[test]
fn pong_rally() {
    reproduce("pong-rally");
}

#[test]
fn pong_score() {
    reproduce("pong-score");
}

#[test]
fn pong_track() {
    reproduce("pong-track");
}

#[test]
#[ignore = "red probe: `at` and `wrote` name the S2 prototype's source lines, which plat_lines.rs checks structurally"]
fn plat_exit() {
    reproduce("plat-exit");
}

#[test]
#[ignore = "red probe: `at` and `wrote` name the S2 prototype's source lines, which plat_lines.rs checks structurally"]
fn plat_mash() {
    reproduce("plat-mash");
}

#[test]
#[ignore = "red probe: `at` and `wrote` name the S2 prototype's source lines, which plat_lines.rs checks structurally"]
fn plat_run() {
    reproduce("plat-run");
}
