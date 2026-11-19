//! `ldh_interp::check_game`: `ldh check`'s whole answer in a library (07 ▸
//! Verbs ▸ `ldh check`). The sources are parsed and checked once; when the
//! checker found no error of its own (a warning `--deny-warnings` promoted
//! is none), every top-level constant is evaluated and each fault joins the
//! other diagnostics as D-LET-FAULTS, in file order and then source order.

use ldh_check::{CheckOptions, SourceFile, SourcesReport};
use ldh_diag::Severity;
use ldh_interp::check_game;

const ZERO: &str = "fn zero() -> u8 {\n  return 0\n}\n";
/// A scene whose fourth line is unreachable (W-UNREACHABLE at 4:3 when the
/// scene starts the file).
const UNREACHABLE: &str =
    "var count: u8 = 0\nscene Play {\n  goto Play\n  count = 1\n}\nstart Play\n";

fn src(name: &str, text: &str) -> SourceFile {
    SourceFile {
        name: name.into(),
        text: text.into(),
    }
}

fn check(sources: &[SourceFile], options: CheckOptions) -> SourcesReport {
    check_game(sources, &options).expect("a target")
}

/// Each diagnostic as `FILE:LINE:COL CODE SEVERITY`.
fn described(r: &SourcesReport) -> Vec<String> {
    r.diagnostics
        .iter()
        .map(|d| {
            let p = &d.primary;
            let severity = match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Lint => "lint",
            };
            format!(
                "{}:{}:{} {} {severity}",
                p.file,
                p.line,
                p.col,
                d.code.name()
            )
        })
        .collect()
}

#[test]
fn a_clean_game_has_its_faulting_constant_reported() {
    let text = format!("{ZERO}let B: u8 = 10 / zero()\n");
    let r = check(&[src("g.ldh", &text)], CheckOptions::default());
    assert_eq!(described(&r), ["g.ldh:4:5 D-LET-FAULTS error"]);
    assert!(r.has_errors());
}

#[test]
fn a_game_with_no_faulting_constant_has_no_diagnostics() {
    let text = format!("{ZERO}let B: u8 = 10 / (zero() + 2)\n");
    let r = check(&[src("g.ldh", &text)], CheckOptions::default());
    assert_eq!(described(&r), Vec::<String>::new());
}

/// The checker refused the game, so no constant is evaluated.
#[test]
fn a_game_the_checker_refuses_has_no_constant_evaluated() {
    let text = format!(
        "{ZERO}let B: u8 = 10 / zero()\nvar hp: u8 = 30\nproc f(t: u16) {{\n  hp = t\n}}\n"
    );
    let r = check(&[src("g.ldh", &text)], CheckOptions::default());
    assert_eq!(described(&r), ["g.ldh:7:3 D-NARROWING error"]);
}

/// A syntax error reports alone: nothing is checked or evaluated.
#[test]
fn a_syntax_error_reports_alone() {
    let text = format!("{ZERO}let B: u8 = 10 / zero()\n");
    let r = check(
        &[src("a.ldh", &text), src("b.ldh", "var = \n")],
        CheckOptions::default(),
    );
    assert!(!r.diagnostics.is_empty());
    assert!(r.diagnostics.iter().all(|d| d.primary.file == "b.ldh"));
}

/// A warning `--deny-warnings` makes an error is no error of the
/// checker's: the constants are still evaluated.
#[test]
fn a_denied_warning_still_has_the_constants_evaluated() {
    let text = format!("{ZERO}let B: u8 = 10 / zero()\n{UNREACHABLE}");
    let denied = CheckOptions {
        deny_warnings: true,
        ..CheckOptions::default()
    };
    let r = check(&[src("g.ldh", &text)], denied);
    assert_eq!(
        described(&r),
        [
            "g.ldh:4:5 D-LET-FAULTS error",
            "g.ldh:8:3 W-UNREACHABLE error"
        ]
    );
}

/// The fault, line 4, comes before the checker's warning, line 8, though
/// the constant pass runs after the checker (review rv125: removing the
/// sort left every test passing).
#[test]
fn a_fault_joins_the_warnings_in_source_order() {
    let text = format!("{ZERO}let B: u8 = 10 / zero()\n{UNREACHABLE}");
    let r = check(&[src("g.ldh", &text)], CheckOptions::default());
    assert_eq!(
        described(&r),
        [
            "g.ldh:4:5 D-LET-FAULTS error",
            "g.ldh:8:3 W-UNREACHABLE warning"
        ]
    );
}

/// File order is the order the sources are given, not their names': the
/// fault in the first file, `z.ldh`, comes before the warning in the
/// second, `a.ldh`, and a later fault in `a.ldh` follows its warning.
#[test]
fn faults_join_the_warnings_in_file_order_then_source_order() {
    let first = format!("{ZERO}let B: u8 = 10 / zero()\n");
    let second = format!("{UNREACHABLE}let C: u8 = 20 / zero()\n");
    let r = check(
        &[src("z.ldh", &first), src("a.ldh", &second)],
        CheckOptions::default(),
    );
    assert_eq!(
        described(&r),
        [
            "z.ldh:4:5 D-LET-FAULTS error",
            "a.ldh:4:3 W-UNREACHABLE warning",
            "a.ldh:7:5 D-LET-FAULTS error"
        ]
    );
}
