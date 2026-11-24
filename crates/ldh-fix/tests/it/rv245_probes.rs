//! Review rv245's probes of 764f7427: a test's statements walked as a
//! body's for D-PROC-IN-EXPRESSION and D-AWAIT-NOT-TASK, and the fixes
//! `ldh fix` applies there. Each fix must leave a program that checks
//! clean (`fixed_clean`); each legal test must stay clean.

use ldh_diag::{Code, Diagnostic};

use crate::support::fixed_clean;

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let sources = [crate::support::file("a.ldh", src)];
    ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics
}

fn errors(src: &str) -> Vec<String> {
    diagnostics(src)
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

const GAME: &str = "var n: u8 = 0\n\
                    proc roll() -> u8 {\n  n = 1\n  return 1\n}\n\
                    task arrive() -> u8 {\n  wait 1\n  return 3\n}\n\
                    scene S {\n  let w = await arrive()\n  loop { yield }\n}\nstart S\n";

fn with_test(body: &str) -> String {
    format!("{GAME}test T \"x\" in S {{\n{body}}}\n")
}

/// A test's `set` is an assignment: a proc as its whole right-hand side
/// stands, as in a body. 764f7427 refuses it (its message: before it, no
/// pass judged a test's calls).
/// rv245 F3 asked whether a test's `set n = roll()` should stand; Ben ruled
/// it refused (03 Revision 1369: a test's `set` is not an assignment).
#[test]
fn rv245_a_proc_as_a_sets_whole_value_is_refused() {
    let src = with_test("  set n = roll()\n  expect n == 1\n");
    assert!(!errors(&src).is_empty(), "{src}");
}

/// Each hoist `ldh fix` makes in a test leaves a program that checks.
#[test]
fn rv245_each_hoist_in_a_test_checks_clean() {
    for body in [
        "  tick roll() + 1\n",
        "  hold a for roll() + 1\n",
        "  set n = 1 + roll()\n",
        "  if roll() == 1 {\n    n = 2\n  }\n",
        "  for i in 0..2 {\n    n = roll() + i\n  }\n",
        "  press a\n  expect roll() + 1 == 2\n",
    ] {
        eprintln!("rv245 hoist case: {body:?}");
        let src = with_test(body);
        fixed_clean(Code::ProcInExpression, &src);
    }
}

/// The task conversion drops an `await` nested in a test's block.
#[test]
fn rv245_the_task_conversion_drops_a_nested_test_await() {
    let src = format!(
        "{GAME}task soon() -> u8 {{\n  return 3\n}}\n\
         test T \"x\" in S {{\n  if n == 0 {{\n    let v = await soon()\n    n = v\n  }}\n}}\n"
    );
    let fixed = fixed_clean(Code::TaskNeverWaits, &src);
    assert!(!fixed.contains("await soon"), "{fixed}");
}

/// An `await` on a built-in in a test is refused and fixed, as in a body.
#[test]
fn rv245_an_await_on_a_builtin_in_a_test_is_fixed() {
    let src = with_test("  let v = await rand(0, 1)\n  expect v < 2\n");
    fixed_clean(Code::AwaitNotTask, &src);
}

/// A real task awaited in a test is neither of the walked codes. It stayed
/// clean here until leaf `OQYSd0`: a test's statements run between ticks,
/// outside every trail, so an `await` that waits there is D-TEST-WAITS
/// alone, which `ldh test` stopped at as "a test body that waits".
#[test]
fn rv245_awaiting_a_task_in_a_test_is_test_waits_alone() {
    let src = format!(
        "{}test T \"x\" in S {{\n  let v = await arrive()\n  expect v == 3\n}}\n",
        GAME
    );
    let got = errors(&src);
    assert_eq!(got.len(), 1, "{src}\n{got:?}");
    assert!(got[0].starts_with("D-TEST-WAITS "), "{src}\n{got:?}");
}
