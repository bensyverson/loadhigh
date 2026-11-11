//! Rulings ▸ Fiftieth round items 2, 3 and 9 as the interpreter runs them.
//! Every program here passes `ldh check`.

mod every_frozen;
mod shifts;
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

/// The run of `body` whether or not the checker refuses it: for programs
/// the checker's leaf is to refuse (question 343 (a)), whose run must
/// still have a typed outcome.
fn unchecked(body: &str, ticks: u32) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    let checked = ldh_check::check(&files);
    ldh_interp::trace(&checked.program, &input(ticks, &[]))
}

fn records(body: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    outcome(body, ticks, keys).unwrap_or_else(|e| panic!("{e:?}"))
}

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}
