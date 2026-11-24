//! D-TASK-WITHOUT-AWAIT in a test (leaf `V8LV44`): a task called without
//! `await` in a test is this code, as in a body, wherever it stands, and
//! never the elaborator's D-CHECKER-GAP. A test does not wait (its
//! statements run between ticks, outside every trail, and a wait there is
//! D-TEST-WAITS; the interpreter stops a test body that waits), so no
//! `await` is inserted there: the remedy names the move, as D-PROC-WAITS's
//! does for a call in a test.

use ldh_diag::{Code, Diagnostic, Severity};

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses).diagnostics
}

fn errors(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// A task that waits and gives nothing, one that waits and gives a `u8`,
/// and a scene for a test to run in.
const GAME: &str = "var n: u8 = 0\n\
                    task step() {\n  wait 1\n  n = 1\n}\n\
                    task pick() -> u8 {\n  wait 1\n  return 2\n}\n\
                    scene S {\n  loop { yield }\n}\nstart S\n";

fn with_test(body: &str) -> String {
    format!("{GAME}test T \"x\" in S {{\n{body}}}\n")
}

/// The one error of `src`, which must be D-TASK-WITHOUT-AWAIT.
fn one_refusal(src: &str) -> Diagnostic {
    let diags = diagnostics(src);
    let errs: Vec<&Diagnostic> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert_eq!(errs.len(), 1, "{src}\n{diags:#?}");
    assert_eq!(errs[0].code, Code::TaskWithoutAwait, "{src}\n{diags:#?}");
    errs[0].clone()
}

#[test]
fn a_task_called_as_a_tests_statement_is_refused_without_a_fix() {
    let d = one_refusal(&with_test("  step()\n  expect n == 1\n"));
    assert_eq!(
        d.message,
        "step is a task; calling it without await discards its waits"
    );
    assert!(d.fixes.is_empty(), "{d:#?}");
    assert_eq!(
        d.remedy.as_deref(),
        Some("move the call out of the test, or make step a proc")
    );
    assert_eq!((d.primary.line, d.primary.col), (15, 3), "{d:#?}");
}

#[test]
fn a_task_as_a_lets_whole_value_in_a_test_is_refused() {
    let d = one_refusal(&with_test("  let v = pick()\n  expect v == 2\n"));
    assert!(d.fixes.is_empty(), "{d:#?}");
    assert_eq!(
        d.remedy.as_deref(),
        Some("move the call out of the test, or make pick a proc")
    );
}

/// Inside a test's expression, where `await` could not stand even in a
/// body: the same code, the test's remedy, no fix.
#[test]
fn a_task_inside_a_tests_expression_is_refused() {
    for body in [
        "  expect pick() == 2\n",
        "  let v = 1 + pick()\n  expect v == 3\n",
        "  tick pick()\n",
        "  expect within 10: pick() == 2\n",
    ] {
        let src = with_test(body);
        let d = one_refusal(&src);
        assert!(d.fixes.is_empty(), "{src}\n{d:#?}");
        assert_eq!(
            d.remedy.as_deref(),
            Some("move the call out of the test, or make pick a proc"),
            "{src}"
        );
    }
}

#[test]
fn a_task_as_a_match_arm_in_a_test_is_refused() {
    let d = one_refusal(&with_test("  match n {\n    _ => step()\n  }\n"));
    assert!(d.fixes.is_empty(), "{d:#?}");
}

/// Each bare call is reported once, at its own place.
#[test]
fn each_bare_call_in_a_test_is_reported() {
    let src = with_test("  step()\n  let v = pick()\n  expect v + pick() == 4\n");
    let errs = errors(&src);
    assert_eq!(errs.len(), 3, "{errs:#?}");
    assert!(
        errs.iter().all(|e| e.starts_with("D-TASK-WITHOUT-AWAIT ")),
        "{errs:#?}"
    );
}

/// What must still hold: an awaited task in a test is never this code (it
/// was held clean here until leaf `OQYSd0`; a test's statements run between
/// ticks, outside every trail, so an `await` that waits there is
/// D-TEST-WAITS, test_waits.rs), a task that never waits is
/// D-TASK-NEVER-WAITS's alone (its fix makes it a proc, after which the
/// bare call is right), and a task with no result where a value stands is
/// D-NO-RESULT's alone, as in a body.
#[test]
fn the_neighbors_of_the_rule_stay_as_they_were() {
    let awaited = with_test("  await step()\n  let v = await pick()\n  expect v == 2\n");
    let codes: Vec<&str> = diagnostics(&awaited)
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert_eq!(
        codes,
        ["D-TEST-WAITS", "D-TEST-WAITS"],
        "{:?}",
        errors(&awaited)
    );

    let never = diagnostics(&format!(
        "task now() -> u8 {{\n  return 3\n}}\n{}",
        with_test("  let v = now()\n  expect v == 3\n")
    ));
    let codes: Vec<&str> = never
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert_eq!(codes, ["D-TASK-NEVER-WAITS"], "{never:#?}");

    let unit = diagnostics(&with_test("  let v = step()\n"));
    let codes: Vec<&str> = unit
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name())
        .collect();
    assert_eq!(codes, ["D-NO-RESULT"], "{unit:#?}");
}

/// The control: the same calls in a body keep the body's fix.
#[test]
fn a_bare_task_call_in_a_body_keeps_its_fix() {
    let src = "var n: u8 = 0\n\
               task step() {\n  wait 1\n  n = 1\n}\n\
               scene S {\n  step()\n  loop { yield }\n}\nstart S\n";
    let d = one_refusal(src);
    assert!(!d.fixes.is_empty(), "{d:#?}");
    assert_eq!(
        d.remedy.as_deref(),
        Some("write await step(), or make step a proc")
    );
}
