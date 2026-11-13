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
    ldh_interp::trace(&checked, input)
}

/// Asserts that `ldh check` refuses `files`, every error `code`, and that
/// the interpreter does not run them: it runs only the typed AST, which a
/// refused program does not have (design part 12 ▸ The typed AST 1). A
/// probe that ran such a program past the checker keeps this half (leaf
/// 52Pfen).
pub fn not_run(files: &[Parse], code: &str) {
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
    assert!(checked.typed.is_none(), "a refused program has a typed AST");
    match ldh_interp::trace(&checked, &input(1, &[])) {
        Err(ldh_interp::RunError::Unsupported(u)) if u.what == ldh_interp::REFUSED => {}
        other => panic!("expected the interpreter to refuse it, got {other:?}"),
    }
}

/// The elaborator's diagnostics for `files` (`CODE [text] message |
/// remedy`), a program with no typed AST: the interpreter does not run it.
/// Today's checker may still accept it until the cut-over (leaf `kVipam`)
/// makes the elaborator's verdict the checker's; shadow mode shows only a
/// judge's code, so a refusal such as D-ANNOTATION-NEEDED is visible here
/// and not there.
pub fn no_typed_ast(files: &[Parse]) -> Vec<String> {
    let checked = ldh_check::check(files);
    assert!(checked.typed.is_none(), "it has a typed AST");
    match ldh_interp::trace(&checked, &input(1, &[])) {
        Err(ldh_interp::RunError::Unsupported(u)) if u.what == ldh_interp::REFUSED => {}
        other => panic!("expected the interpreter to refuse it, got {other:?}"),
    }
    ldh_check::core_lang::debug::elaborated(files).diags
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
