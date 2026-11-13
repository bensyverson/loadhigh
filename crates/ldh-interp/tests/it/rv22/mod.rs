//! Review rv22's probes of ldh-interp's first half (8a7e1b3), and the tests
//! written with their fixes. Each asserts what design part 04 says should
//! happen; every program here passes `ldh check`, except those run through
//! [`refused`], which the checker now refuses (leaf `1RMWGH`) and which the
//! interpreter must still run without a panic.

mod flow;
mod limits;
mod suspend;
mod values;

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

/// An actor that counts its unfrozen ticks in `n`.
const COUNTER: &str = "var n: u8 = 0
actor P 8x8 {
  loop {
    yield
    n += 1
  }
}
";
