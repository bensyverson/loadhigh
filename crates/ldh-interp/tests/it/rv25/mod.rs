//! Tests written with the fixes of review rv25's findings, beyond its
//! probes (rv25_probes.rs). Every program here passes `ldh check`, except
//! those run through `refused`, which it refuses since leaf `RZoSi3`.

mod constants;
mod flow;
mod limits;
mod self_kill;
mod stack;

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

/// As [`outcome`], for a program `ldh check` now refuses with the one
/// error `code` (leaf `RZoSi3`).
fn refused(body: &str, ticks: u32, code: &str) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    crate::support::run_refused(&files, &input(ticks, &[]), code)
}

fn records(body: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    outcome(body, ticks, keys).unwrap_or_else(|e| panic!("{e:?}"))
}

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}
