//! Review rv29's probes of the rv28 fixes (leaf TYlzXN): a `finally` that
//! stops its trail wins over the exit it runs for (race.rs ▸ Aborted), a
//! literal shifted by a typed count (whose type is written since rulings ▸
//! Fifty-first round 7, which removed the interpreter's inference of it;
//! written_shifts.rs), and compound assignment on a literal-only local
//! shares the binary operators (arith.rs ▸ operate). Leaf Y9BjfP fixed or
//! routed every finding; a probe still ignored names the open question it
//! waits on. Every program here passes `ldh check` unless its test says
//! otherwise.

mod compound;
mod finally_stop;
mod written_shifts;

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
