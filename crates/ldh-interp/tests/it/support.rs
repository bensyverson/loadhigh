//! Shared by the integration tests: check a program from source and run it.

use std::path::PathBuf;

use ldh_ir::{Input, TraceRecord};
use ldh_syntax::Parse;

/// The repo's fixtures directory.
pub fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// Parses `source` as one file and asserts it parses and checks without an
/// error, so a test never runs a program the checker refuses.
pub fn parse_clean(name: &str, source: &str) -> Vec<Parse> {
    let parse = ldh_syntax::check(name, source);
    assert!(parse.errors().is_empty(), "{name}: {:?}", parse.errors());
    vec![parse]
}

/// Runs `files` (one checked-clean program) for `input`.
pub fn run(files: &[Parse], input: &Input) -> Result<Vec<TraceRecord>, ldh_interp::RunError> {
    let checked = ldh_check::check(files);
    let errors: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code)
        .collect();
    assert!(errors.is_empty(), "checker errors: {errors:?}");
    ldh_interp::trace(&checked.program, input)
}

/// As [`run`], for a program `ldh check` refuses with the one error `code`:
/// run past the checker, since the interpreter must not panic on what a
/// caller may hand it unchecked (as rv22/mod.rs ▸ refused does).
pub fn run_refused(
    files: &[Parse],
    input: &Input,
    code: &str,
) -> Result<Vec<TraceRecord>, ldh_interp::RunError> {
    let checked = ldh_check::check(files);
    let errors: Vec<&str> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert_eq!(errors, [code], "the checker's errors");
    ldh_interp::trace(&checked.program, input)
}

/// As [`run_refused`], for a program whose every checker error, one or
/// more, is `code`: a program with several `finally` bodies that stop the
/// trail draws D-FINALLY-EFFECT at each (question 365, leaf `ItxAsF`).
pub fn run_refused_all(
    files: &[Parse],
    input: &Input,
    code: &str,
) -> Result<Vec<TraceRecord>, ldh_interp::RunError> {
    let checked = ldh_check::check(files);
    let errors: Vec<&str> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert!(
        !errors.is_empty() && errors.iter().all(|e| *e == code),
        "the checker's errors: {errors:?}"
    );
    ldh_interp::trace(&checked.program, input)
}

/// The run of `source`, which `ldh check` refuses only with
/// D-FINALLY-EFFECT: a `finally` that stops its trail through a proc or an
/// `emit`, which 04 §3 (Revisions 72 and 78) describes for unchecked
/// programs since question 365 was built (leaf `ItxAsF`).
pub fn stopped(source: &str, ticks: u32, keys: &[(u32, &[ldh_ir::Button])]) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", source);
    run_refused_all(&files, &input(ticks, keys), "D-FINALLY-EFFECT")
        .unwrap_or_else(|e| panic!("{e:?}"))
}

/// An input of `ticks` ticks with `keys` (tick, held) and no pokes.
pub fn input(ticks: u32, keys: &[(u32, &[ldh_ir::Button])]) -> Input {
    Input {
        ticks,
        keys: keys
            .iter()
            .map(|(tick, held)| ldh_ir::KeyChange {
                tick: *tick,
                held: held.to_vec(),
            })
            .collect(),
        pokes: Vec::new(),
    }
}
