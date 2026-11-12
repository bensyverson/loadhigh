//! The fixes of review rv28's findings in ldh-interp (leaf TYlzXN), past
//! the reviewer's own probes in rv28/: a `finally` whose proc stops its
//! trail while a `break`, `continue` or `return` leaves its race (F1); a
//! literal shifted by a typed count taking its context's type before more
//! arithmetic or a comparison (F2, question 367); every compound operator
//! on a literal-only local (F3). Every program here passes `ldh check`,
//! except those run through `stopped`, refused with D-FINALLY-EFFECT since
//! question 365 was built (leaf `ItxAsF`).

mod compound;
mod finally_stop;
mod shifts;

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
