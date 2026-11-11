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

fn outcome(
    body: &str,
    ticks: u32,
    keys: &[(u32, &[Button])],
) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    run(&files, &input(ticks, keys))
}

/// As [`outcome`], for a program `ldh check` refuses with the one error
/// `code`: run past the checker, since the interpreter must not panic on
/// what a caller may hand it unchecked.
fn refused(
    body: &str,
    ticks: u32,
    keys: &[(u32, &[Button])],
    code: &str,
) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    let checked = ldh_check::check(&files);
    let errors: Vec<&str> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert_eq!(errors, [code], "the checker's errors");
    ldh_interp::trace(&checked.program, &input(ticks, keys))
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
