//! Rulings ▸ Forty-eighth round 18: a task with no result, called without
//! `await` where a value stands, reports once, as D-NO-RESULT (Forty-seventh
//! round 1 extended to tasks); the missing `await` is reported once that is
//! fixed. A task with a result there, and a bare call statement, keep
//! D-TASK-WITHOUT-AWAIT.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

/// A task with no result, one with a result, and a global (lines 1 to 8).
const DECLS: &str = "var g: u8 = 0
task t() {
  wait 1
}
task r() -> u8 {
  wait 1
  return 1
}
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

fn no_result(at: &str, call: &str) -> String {
    format!("{at} D-NO-RESULT: {call} has no result, so it is no value")
}

#[test]
fn an_operand_is_d_no_result_alone() {
    assert_eq!(
        all(&with("scene Main {\n  g = 1 + t()\n}\n")),
        [no_result("10:11", "t()")]
    );
}

#[test]
fn a_let_operand_and_an_argument_are_d_no_result_alone() {
    assert_eq!(
        all(&with(
            "fn f(n: u8) -> u8 {\n  return n\n}\nscene Main {\n  let v = t() + 2\n  g = f(t())\n  g = v\n}\n"
        )),
        [no_result("13:11", "t()"), no_result("14:9", "t()")]
    );
}

#[test]
fn a_whole_right_hand_side_is_d_no_result_alone() {
    // Where a value stands, as D-NO-RESULT's row says (08): `call it as a
    // statement` leads to `t()`, whose missing await is then fixable.
    assert_eq!(
        all(&with("scene Main {\n  g = t()\n  let v = t()\n}\n")),
        [no_result("10:7", "t()"), no_result("11:11", "t()")]
    );
}

#[test]
fn a_hole_of_a_shown_template_is_d_no_result_alone() {
    assert_eq!(
        all(&with("scene Main {\n  await say \"{t()}\"\n}\n")),
        [no_result("10:15", "t()")]
    );
}

#[test]
fn a_hole_of_a_top_level_template_is_d_no_result_alone() {
    let got = all(&with("let T = \"{t()}\"\n"));
    assert_eq!(got, [no_result("9:11", "t()")], "{got:#?}");
}

#[test]
fn pin_a_task_with_a_result_inside_an_expression_keeps_task_without_await() {
    let got = all(&with("scene Main {\n  g = r() + 1\n}\n"));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("10:7 D-TASK-WITHOUT-AWAIT: r is a task"),
        "{got:#?}"
    );
}

#[test]
fn pin_a_bare_call_statement_keeps_task_without_await() {
    let got = all(&with("scene Main {\n  t()\n}\n"));
    assert_eq!(
        got,
        ["10:3 D-TASK-WITHOUT-AWAIT: t is a task; calling it without await discards its waits"]
    );
}

#[test]
fn pin_an_awaited_task_with_no_result_is_d_no_result() {
    assert_eq!(
        all(&with("scene Main {\n  g = await t()\n}\n")),
        [no_result("10:7", "await t()")]
    );
}

#[test]
fn pin_a_match_arms_whole_call_keeps_task_without_await() {
    // An arm's whole expression stands as a statement (03 ▸ Callables).
    let got = all(&with(
        "scene Main {\n  match g {\n    0 => t()\n    _ => {}\n  }\n}\n",
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("11:10 D-TASK-WITHOUT-AWAIT: t is a task"),
        "{got:#?}"
    );
}
