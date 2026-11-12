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

fn outcome(
    body: &str,
    ticks: u32,
    keys: &[(u32, &[Button])],
) -> Result<Vec<TraceRecord>, RunError> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    run(&files, &input(ticks, keys))
}

/// As [`outcome`], for a program `ldh check` refuses with the one error
/// `code`, run past the checker (rv22/mod.rs ▸ refused).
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

/// As [`records`], for a program `ldh check` refuses only with
/// D-FINALLY-EFFECT (support.rs ▸ stopped).
fn stopped(body: &str, ticks: u32, keys: &[(u32, &[Button])]) -> Vec<TraceRecord> {
    crate::support::stopped(&format!("{HEAD}{body}"), ticks, keys)
}

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}
