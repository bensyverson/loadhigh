//! `ldh_check::parse_game` and `ParsedGame::check`: `check_sources` with
//! its parses and its typed AST kept, so a caller above the checker (the
//! constant pass, `ldh check`) reads them without parsing or checking the
//! game again.

use ldh_check::{CheckOptions, SourceFile, check_sources, parse_game};
use ldh_target::Target;

const CLEAN: &str = "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\nscene Play {\n  wait press a\n  count = count + 1\n  goto Play\n}\nstart Play\n";
const WARNING: &str = "game Demo { target: dmg, edition: 1 }\nvar count: u8 = 0\nscene Play {\n  wait press a\n  goto Play\n  count = 1\n}\nstart Play\n";

fn src(name: &str, text: &str) -> SourceFile {
    SourceFile {
        name: name.into(),
        text: text.into(),
    }
}

fn codes(ds: &[ldh_diag::Diagnostic]) -> Vec<(&'static str, ldh_diag::Severity)> {
    ds.iter().map(|d| (d.code.name(), d.severity)).collect()
}

#[test]
fn a_game_that_parses_keeps_its_parses_and_its_typed_ast() {
    let sources = [src("g.ldh", CLEAN)];
    let game = parse_game(&sources, &CheckOptions::default()).unwrap();
    assert_eq!(game.parses.len(), 1);
    assert_eq!(game.target, Target::Dmg);
    let check = game.check();
    assert!(check.report.diagnostics.is_empty());
    let checked = check.checked.expect("the checker ran");
    assert!(checked.runnable().is_some());
}

#[test]
fn a_syntax_error_has_no_checked_program() {
    let sources = [src("g.ldh", CLEAN), src("b.ldh", "var = \n")];
    let game = parse_game(&sources, &CheckOptions::default()).unwrap();
    let check = game.check();
    assert!(check.checked.is_none());
    assert!(check.report.has_errors());
    assert!(
        check
            .report
            .diagnostics
            .iter()
            .all(|d| d.primary.file == "b.ldh")
    );
}

/// The report is `check_sources`', denied warnings included; the checked
/// program keeps the checker's own severities.
#[test]
fn the_report_is_check_sources_and_the_checked_program_the_checkers() {
    let sources = [src("g.ldh", WARNING)];
    let denied = CheckOptions {
        deny_warnings: true,
        ..CheckOptions::default()
    };
    let expected = check_sources(&sources, &denied).unwrap();
    let game = parse_game(&sources, &denied).unwrap();
    let check = game.check();
    assert_eq!(
        codes(&check.report.diagnostics),
        codes(&expected.diagnostics)
    );
    assert_eq!(
        codes(&check.report.diagnostics),
        [("W-UNREACHABLE", ldh_diag::Severity::Error)]
    );
    let checked = check.checked.expect("the checker ran");
    assert_eq!(
        codes(&checked.diagnostics),
        [("W-UNREACHABLE", ldh_diag::Severity::Warning)]
    );
}
