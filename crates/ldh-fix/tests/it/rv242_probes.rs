//! Review rv242's probes of 95263ded and ff56942e (the conversions a call
//! in no body withholds).
//!
//! Each probe that passes is a regression test for behavior found sound. A
//! probe that fails is marked `#[ignore = "red probe: rv242 F<n>"]` and
//! asserts the correct behavior; run it with `--ignored` to see the finding.
//!
//! F1: a task whose only call is `await arrive()` in a test keeps its
//! `task` → `proc` fix since ff56942e (a test's statement may hold a
//! proc), but the fix drops the `await` only at calls a body holds, so the
//! test keeps `await arrive()` on a proc. `ldh check` passes that (no
//! D-AWAIT-NOT-TASK in a test) and `ldh test` stops it as "a checker
//! defect".
//!
//! F3: a fn whose only call is `expect score() == 2` in a test is withheld
//! its `fn` → `proc` fix as "a test's expression", but the converted
//! program checks clean (no D-PROC-IN-EXPRESSION in a test) and its test
//! passes, so the withholding and the checker disagree about one program.

use ldh_check::{CheckOptions, SourceFile};
use ldh_diag::{Code, Diagnostic, Severity};
use ldh_fix::FixOptions;

fn diagnostics(text: &str) -> Vec<Diagnostic> {
    let sources = [SourceFile {
        name: "a.ldh".to_owned(),
        text: text.to_owned(),
    }];
    ldh_check::check_sources(&sources, &CheckOptions::default())
        .expect("the target settles")
        .diagnostics
}

fn of(diags: &[Diagnostic], code: Code) -> Vec<&Diagnostic> {
    diags.iter().filter(|d| d.code == code).collect()
}

fn errors(text: &str) -> Vec<String> {
    diagnostics(text)
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// `src` after `ldh fix`, and the codes applied.
fn fixed(src: &str) -> (String, Vec<String>) {
    let r = crate::support::fix_one(src, &FixOptions::default());
    let after = crate::support::after(&r, "a.ldh").to_owned();
    let applied = r.applied.iter().map(|c| c.code.name().to_owned()).collect();
    (after, applied)
}

const IMPURE: &str = "var n: u8 = 0\nfn roll() -> u8 {\n  n = 1\n  return 1\n}\n";

const SHELL: &str = "scene S {\n  loop { yield }\n}\n";

// ---- F1: a test's `await` survives the task conversion ------------------

const AWAITED_IN_TEST: &str = "task arrive() -> u8 {\n  return 3\n}\n\
                               scene S {\n  loop { yield }\n}\n\
                               test T \"x\" in S {\n  let v = await arrive()\n  expect v == 3\n}\nstart S\n";

/// The conversion `ldh fix` makes must not leave an `await` before what is
/// now a proc: either it drops the test's `await` too, or it is withheld.
#[test]
#[ignore = "red probe: rv242 F1"]
fn f1_the_task_conversion_leaves_no_await_on_a_proc_in_a_test() {
    let (after, applied) = fixed(AWAITED_IN_TEST);
    if applied.contains(&"D-TASK-NEVER-WAITS".to_owned()) {
        assert!(
            !after.contains("await arrive"),
            "the fix made arrive a proc and kept the test's await:\n{after}"
        );
    }
}

/// The edit F1's fix leaves behind, written by hand: an `await` on a proc in
/// a test is D-AWAIT-NOT-TASK, as it is in a body; it checks clean, and the
/// interpreter stops it as a checker defect (`ldh test`: "the interpreter
/// stopped at a value of another type than its place, which the typed AST
/// never holds (a checker defect), at `await arrive()`").
#[test]
#[ignore = "red probe: rv242 F1"]
fn f1_an_await_on_a_proc_in_a_test_is_refused() {
    let src = "proc arrive() -> u8 {\n  return 3\n}\n\
               scene S {\n  loop { yield }\n}\n\
               test T \"x\" in S {\n  let v = await arrive()\n  expect v == 3\n}\nstart S\n";
    let diags = diagnostics(src);
    assert!(
        !of(&diags, Code::AwaitNotTask).is_empty(),
        "an await on a proc in a test checks: {diags:#?}"
    );
}

/// The same `await` in a body is refused: the rule F1's probe holds a test
/// to.
#[test]
fn an_await_on_a_proc_in_a_body_is_refused() {
    let src = "proc arrive() -> u8 {\n  return 3\n}\n\
               scene S {\n  let v = await arrive()\n  loop { yield }\n}\nstart S\n";
    let diags = diagnostics(src);
    assert_eq!(of(&diags, Code::AwaitNotTask).len(), 1, "{diags:#?}");
}

/// A test's call with no `await` is converted and checks clean.
#[test]
fn a_task_called_plainly_in_a_test_is_converted_clean() {
    let src = "task arrive() -> u8 {\n  return 3\n}\n\
               scene S {\n  loop { yield }\n}\n\
               test T \"x\" in S {\n  let v = arrive()\n  expect v == 3\n}\nstart S\n";
    let (after, applied) = fixed(src);
    assert_eq!(applied, vec!["D-TASK-NEVER-WAITS".to_owned()], "{after}");
    assert!(errors(&after).is_empty(), "{after}\n{:?}", errors(&after));
}

// ---- F3: a test's expression ---------------------------------------------

/// stray_conversions.rs's own test case: withheld as "a test's expression".
const EXPECT_IN_TEST: &str = "var msg: u8 = 0\n\
                              fn score() -> u8 {\n  msg = 1\n  return 2\n}\n\
                              test T \"a score\" {\n  expect score() == 2\n}\n\
                              scene S {\n  wait 1\n}\n\
                              start S\n";

/// The withholding claims the proc would be refused there; the checker must
/// agree, or the conversion must be offered.
#[test]
#[ignore = "red probe: rv242 F3"]
fn f3_a_withheld_test_conversion_is_one_the_checker_refuses() {
    let diags = diagnostics(EXPECT_IN_TEST);
    let d = of(&diags, Code::FnImpure);
    assert_eq!(d.len(), 1, "{diags:#?}");
    let withheld = d[0].fixes.is_empty();
    let converted = EXPECT_IN_TEST.replace("fn score", "proc score");
    let refused = !of(&diagnostics(&converted), Code::ProcInExpression).is_empty();
    assert_eq!(
        withheld,
        refused,
        "withheld={withheld}, but the converted program gives {:?}",
        errors(&converted)
    );
}

// ---- positions found sound ------------------------------------------------

/// A match arm's whole expression in a test stands as a statement, as in a
/// body: the fn → proc fix is offered and the result checks clean.
#[test]
fn a_match_arm_in_a_test_takes_the_fn_conversion() {
    let src = format!(
        "{IMPURE}{SHELL}test T \"x\" in S {{\n  match n {{\n    _ => roll()\n  }}\n  expect n == 1\n}}\nstart S\n"
    );
    let (after, applied) = fixed(&src);
    assert_eq!(applied, vec!["D-FN-IMPURE".to_owned()], "{after}");
    assert!(errors(&after).is_empty(), "{after}\n{:?}", errors(&after));
}

/// An `if` expression in a scene's field default is no whole value
/// (decl_calls.rs ▸ stands_whole), and the strays walk agrees: withheld.
#[test]
fn an_if_expression_in_a_scene_field_default_withholds_the_fn_conversion() {
    let src = format!(
        "{IMPURE}scene S {{\n  x: u8 = if n == 0 {{ roll() }} else {{ 2 }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let diags = diagnostics(&src);
    let d = of(&diags, Code::FnImpure);
    assert_eq!(d.len(), 1, "{diags:#?}");
    assert!(d[0].fixes.is_empty(), "{:#?}", d[0]);
    // And the conversion, made by hand, is refused there.
    let converted = src.replace("fn roll", "proc roll");
    assert!(
        !of(&diagnostics(&converted), Code::ProcInExpression).is_empty(),
        "{:?}",
        errors(&converted)
    );
}

/// A fn reached only through another fn that a band calls: its own
/// conversion is offered (its call stands in a body) and leaves only the
/// band's fn refused, as it already was.
#[test]
fn a_fn_reached_through_a_band_fn_keeps_its_own_conversion() {
    let src = format!(
        "{IMPURE}fn wrap() -> u8 {{\n  let k = roll()\n  return k\n}}\n\
         raster wave scroll.y {{\n  lines 0..8: wrap() as u8\n}}\n\
         scene S {{\n  raster wave\n  wait 1\n}}\nstart S\n"
    );
    let (after, applied) = fixed(&src);
    assert_eq!(applied, vec!["D-FN-IMPURE".to_owned()], "{after}");
    let left = errors(&after);
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(left[0].contains("fn wrap"), "{left:?}");
    assert!(left[0].contains("not fixable"), "{left:?}");
}
