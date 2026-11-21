//! `--only`, `--deny`, a refused program, and the lints the checker emits
//! itself (07 ▸ Verbs; 08 ▸ Style guide 8, Lint catalog).

use ldh_diag::{Code, Severity};
use ldh_lint::{LintOptions, OPT_IN, is_lint};

use crate::support::{GAME, lint, lint_with};

fn two_lints() -> String {
    format!("{GAME}scene S {{\n  var x: u8 = 3\n  let y: u8 = x\n  wait 1\n}}\nstart S\n")
}

#[test]
fn every_lint_is_on_by_default_at_lint_severity() {
    let ds = lint(&two_lints());
    let codes: Vec<&str> = ds.iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, ["L-VAR-NEVER-MUTATED", "L-UNUSED"]);
    assert!(ds.iter().all(|d| d.severity == Severity::Lint));
}

#[test]
fn only_reports_the_named_lints() {
    let only = LintOptions {
        only: vec![Code::Unused],
        ..LintOptions::default()
    };
    let ds = lint_with(&two_lints(), &only);
    let codes: Vec<&str> = ds.iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, ["L-UNUSED"]);
}

#[test]
fn deny_promotes_a_lint_to_an_error_and_leaves_the_others() {
    let deny = LintOptions {
        deny: vec![Code::Unused],
        ..LintOptions::default()
    };
    let ds = lint_with(&two_lints(), &deny);
    let got: Vec<(&str, Severity)> = ds.iter().map(|d| (d.code.name(), d.severity)).collect();
    assert_eq!(
        got,
        [
            ("L-VAR-NEVER-MUTATED", Severity::Lint),
            ("L-UNUSED", Severity::Error)
        ]
    );
}

#[test]
fn a_refused_program_reports_its_errors_and_no_lint() {
    let src = format!("{GAME}scene S {{\n  var x: u8 = 3\n  x = true\n  wait 1\n}}\nstart S\n");
    let ds = lint_with(&src, &LintOptions::default());
    assert!(!ds.is_empty());
    assert!(ds.iter().all(|d| d.severity == Severity::Error), "{ds:#?}");
}

#[test]
fn the_checkers_own_lints_are_reported_too() {
    let src = format!(
        "{GAME}sfx blip: tone E6 to A6 for 4\nscene S {{\n  voices pulse2\n  play blip\n  wait 1\n}}\nstart S\n"
    );
    let codes: Vec<&str> = lint(&src).iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, ["L-SFX-VOICE-OWNED"]);
}

#[test]
fn only_lints_are_lints() {
    assert!(is_lint(Code::Unused));
    assert!(is_lint(Code::NoneTest));
    assert!(!is_lint(Code::from_name("D-WAIT-ZERO").unwrap()));
    assert!(!is_lint(Code::KindNeverSpawned));
}

#[test]
fn each_opt_in_lint_is_a_lint_and_the_lint_help_page_says_it_is_opt_in() {
    let page = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ldh-help/tests/golden/verb-lint.txt"
    ))
    .expect("the lint help page's golden");
    let flat = page.split_whitespace().collect::<Vec<_>>().join(" ");
    for &code in OPT_IN {
        assert!(is_lint(code));
        assert!(
            flat.contains(&format!("{} , which is opt-in", code.name()).replace(" ,", ",")),
            "{} is not named as opt-in on the page",
            code.name()
        );
    }
}
