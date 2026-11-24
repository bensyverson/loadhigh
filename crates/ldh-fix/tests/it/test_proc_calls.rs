//! D-PROC-IN-EXPRESSION and D-AWAIT-NOT-TASK in a test (leaves `yTKvcN`
//! and `cJQGyT`, review rv242 F3 and F1): 03 ▸ Where a proc may be called
//! has no exception for tests, so a proc inside a larger expression of a
//! test is refused as in a body, and hoisted into a `let` on the line
//! before where the move keeps meaning; an `await` on a proc or fn is
//! refused as in a body, with the fix that drops it. A test's statement or
//! whole right-hand side still holds a proc.

use ldh_diag::{Code, Diagnostic};
use ldh_fix::FixOptions;

use crate::support::fixed_clean;

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let sources = [crate::support::file("a.ldh", src)];
    ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics
}

fn of(diags: &[Diagnostic], code: Code) -> Vec<&Diagnostic> {
    diags.iter().filter(|d| d.code == code).collect()
}

fn errors(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// A proc that writes `n` and gives 1, and a scene for a test to run in.
const GAME: &str = "var n: u8 = 0\n\
                    proc roll() -> u8 {\n  n = 1\n  return 1\n}\n\
                    proc done() -> bool {\n  n = 2\n  return true\n}\n\
                    scene S {\n  loop { yield }\n}\nstart S\n";

fn with_test(body: &str) -> String {
    format!("{GAME}test T \"x\" in S {{\n{body}}}\n")
}

/// The one D-PROC-IN-EXPRESSION of `src`.
fn one_refusal(src: &str) -> Diagnostic {
    let diags = diagnostics(src);
    let d = of(&diags, Code::ProcInExpression);
    assert_eq!(d.len(), 1, "{src}\n{diags:#?}");
    d[0].clone()
}

#[test]
fn a_proc_inside_an_expect_is_refused_and_hoisted() {
    let src = with_test("  expect roll() + 1 == 2\n");
    let d = one_refusal(&src);
    assert!(!d.fixes.is_empty(), "{d:#?}");
    let fixed = fixed_clean(Code::ProcInExpression, &src);
    assert!(
        fixed.contains("  let r = roll()\n  expect r + 1 == 2\n"),
        "{fixed}"
    );
}

/// `expect` is no statement call and no right-hand side: a proc that is
/// its whole expression is still inside the expect's expression.
#[test]
fn a_proc_that_is_an_expects_whole_expression_is_refused() {
    let src = with_test("  expect done()\n");
    let d = one_refusal(&src);
    assert!(!d.fixes.is_empty(), "{d:#?}");
    let fixed = fixed_clean(Code::ProcInExpression, &src);
    assert!(fixed.contains("  let d = done()\n  expect d\n"), "{fixed}");
}

#[test]
fn a_proc_inside_a_lets_value_in_a_test_is_refused_and_hoisted() {
    let src = with_test("  let v = 1 + roll()\n  expect v == 2\n");
    one_refusal(&src);
    let fixed = fixed_clean(Code::ProcInExpression, &src);
    assert!(
        fixed.contains("  let r = roll()\n  let v = 1 + r\n"),
        "{fixed}"
    );
}

#[test]
fn a_proc_inside_a_tick_count_is_refused() {
    let src = with_test("  tick roll() + 1\n");
    one_refusal(&src);
}

/// `rand` follows the rule with no exception (03 ▸ Where a proc may be
/// called), in a test as in a body.
#[test]
fn rand_inside_a_tests_expression_is_refused() {
    let src = with_test("  expect rand(0, 1) < 2\n");
    one_refusal(&src);
}

/// A proc at a test's statement, its whole right-hand side or a match
/// arm's whole expression stands, as in a body.
#[test]
fn a_proc_standing_whole_in_a_test_stays_clean() {
    for body in [
        "  let v = roll()\n  expect v == 1\n",
        "  roll()\n  expect n == 1\n",
        "  match n {\n    _ => roll()\n  }\n  expect n == 1\n",
    ] {
        let src = with_test(body);
        assert!(errors(&src).is_empty(), "{src}\n{:?}", errors(&src));
    }
}

/// `expect within N: E` tests `E` each tick until it holds, and `hold b
/// until E within N` likewise, so a call there runs more than once: the
/// hoist would run it once, and is withheld, its remedy promising none.
#[test]
fn a_proc_in_a_repeated_test_condition_is_refused_without_a_fix() {
    for body in [
        "  expect within 10: roll() == 1\n",
        "  hold a until roll() == 1 within 10\n",
    ] {
        let src = with_test(body);
        let d = one_refusal(&src);
        assert!(d.fixes.is_empty(), "{src}\n{d:#?}");
        let remedy = d.remedy.as_deref().unwrap_or_default();
        assert!(!remedy.contains("fix hoists it"), "{remedy}");
    }
}

/// Moving `roll()` ahead of the read of `n` it writes would change what
/// the expect reads: refused, never hoisted.
#[test]
fn a_hoist_that_would_reorder_a_read_is_withheld_in_a_test() {
    let src = with_test("  expect n + roll() == 1\n");
    let d = one_refusal(&src);
    assert!(d.fixes.is_empty(), "{d:#?}");
}

/// An `await` on a fn in a test is D-AWAIT-NOT-TASK, as in a body, and
/// its fix drops the `await`.
#[test]
fn an_await_on_a_fn_in_a_test_is_refused_and_fixed() {
    let src = "fn three() -> u8 {\n  return 3\n}\n\
               scene S {\n  loop { yield }\n}\n\
               test T \"x\" in S {\n  let v = await three()\n  expect v == 3\n}\nstart S\n";
    let diags = diagnostics(src);
    let d = of(&diags, Code::AwaitNotTask);
    assert_eq!(d.len(), 1, "{diags:#?}");
    let fixed = fixed_clean(Code::AwaitNotTask, src);
    assert!(fixed.contains("  let v = three()\n"), "{fixed}");
}

/// The task conversion drops a test's `await` with the body's, and the
/// converted program checks clean (review rv242 F1).
#[test]
fn the_task_conversion_drops_the_awaits_of_a_body_and_a_test() {
    let src = "task arrive() -> u8 {\n  return 3\n}\n\
               scene S {\n  let w = await arrive()\n  loop { yield }\n}\n\
               test T \"x\" in S {\n  let v = await arrive()\n  expect v == 3\n}\nstart S\n";
    let fixed = fixed_clean(Code::TaskNeverWaits, src);
    assert!(!fixed.contains("await"), "{fixed}");
    assert!(fixed.contains("proc arrive"), "{fixed}");
}

/// A proc in a test's expression is refused at its own test only: a
/// second test's whole call stays clean, and each test is judged once.
#[test]
fn each_test_is_judged_once() {
    let src = format!(
        "{GAME}test A \"a\" in S {{\n  expect roll() + 1 == 2\n}}\n\
         test B \"b\" in S {{\n  let v = roll()\n  expect v == 1\n}}\n"
    );
    one_refusal(&src);
    let r = crate::support::fix_one(&src, &FixOptions::default());
    assert_eq!(r.applied.len(), 1, "{:?}", r.applied);
}
