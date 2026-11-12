//! Review rv28's probes of commit 31d41d5 (the rv27 fixes and the
//! Fiftieth round at run time: `Fault::Stopped`, `wait 0`, delayed `every`
//! firings, strict shifts) and of the depth weights after it. A probe
//! marked `#[ignore = "rv28 F<n>: …"]` asserts the behavior 04 or a ruling
//! states and fails today; the rest pin what was checked and found sound.
//! Every program here passes `ldh check` unless its test says otherwise.

mod every;
mod expr_stop;
mod locals;
mod shifts;
mod stack;
mod wait_zero;

use ldh_interp::RunError;
use ldh_ir::{Button, TraceRecord};

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn outcome(
    body: &str,
    ticks: u32,
    keys: &[(u32, &[Button])],
) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    run(&files, &input(ticks, keys))
}

fn records(body: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    outcome(body, ticks, keys).unwrap_or_else(|e| panic!("{e:?}"))
}

/// As [`records`], for a program `ldh check` refuses only with
/// D-FINALLY-EFFECT (support.rs ▸ stopped).
fn stopped(body: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    crate::support::stopped(&format!("{HEAD}{body}"), ticks, keys)
}

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}
