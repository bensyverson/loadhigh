//! Tests written with the fixes of review rv27's findings, beyond its
//! probes (rv27_probes.rs). Every program here passes `ldh check`, except
//! those run through `stopped`, refused with D-FINALLY-EFFECT since
//! question 365 was built (leaf `ItxAsF`).

mod constants;
mod expr_stop;
mod finally_emit;

use ldh_interp::RunError;
use ldh_ir::{Button, TraceRecord};

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// Asserts that `ldh check` refuses `body` with `code` alone and that the
/// interpreter does not run it (support.rs ▸ not_run).
fn not_run(body: &str, code: &str) {
    crate::support::not_run(&parse_clean("t.ldh", &format!("{HEAD}{body}")), code);
}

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

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}
