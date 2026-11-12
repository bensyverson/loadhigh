//! Review rv29's probes of the rv28 fixes (leaf TYlzXN): a `finally` that
//! stops its trail wins over the exit it runs for (race.rs ▸ Aborted), a
//! literal shifted by a typed count waits for its context's type
//! (contextual.rs), and compound assignment on a literal-only local shares
//! the binary operators (arith.rs ▸ operate). A probe marked
//! `#[ignore = "rv29 F<n>: …"]` asserts the behavior 04 or a ruling states
//! and fails today; the rest pin what was checked and found sound. Every
//! program here passes `ldh check` unless its test says otherwise.

mod compound;
mod contextual;
mod finally_stop;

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

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}
