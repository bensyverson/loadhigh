//! D-NO-RETURN (rulings ▸ Hundred-twenty-first round 5; 08 Revision 1215):
//! a `fn`, `proc` or `task` with a result returns a value of it on every
//! path that reaches its end, an optional result `none` explicitly; a path
//! that cannot reach the end (a `goto`, the trail's own `kill`, a loop with
//! no exit) needs no `return`. What leaves is what the flow walk counts, as
//! for D-ELSE-MUST-LEAVE, so the two rules are one judgment.

use ldh_diag::Diagnostic;

fn reported(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:#?}\n{src}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

fn of(src: &str, code: &str) -> Vec<Diagnostic> {
    reported(src)
        .into_iter()
        .filter(|d| d.code.name() == code)
        .collect()
}

/// The one D-NO-RETURN in `src`.
#[track_caller]
fn one(src: &str) -> Diagnostic {
    let ds = of(src, "D-NO-RETURN");
    assert_eq!(
        ds.len(),
        1,
        "want one D-NO-RETURN:\n{:#?}\n{src}",
        reported(src)
    );
    ds[0].clone()
}

/// No D-NO-RETURN, and no error at all, in `src`.
#[track_caller]
fn clean(src: &str) {
    let errors: Vec<Diagnostic> = reported(src)
        .into_iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .collect();
    assert!(errors.is_empty(), "want no error:\n{errors:#?}\n{src}");
}

const BALL: &str = "actor Ball 8x8 {\n  hp: u8 = 1\n}\n";

// ---- refused ----------------------------------------------------------------

#[test]
fn an_empty_proc_with_a_result_is_refused_at_its_closing_brace() {
    let src = "proc f() -> u8 {\n}\nscene Main {\n  let x = f()\n}\n";
    let d = one(src);
    assert_eq!(
        d.message,
        "proc f returns u8 but can reach its end at :2 without return"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("end every path with a return of type u8")
    );
    assert_eq!(d.item.as_deref(), Some("proc f"));
    let brace = src.find("}\nscene").expect("the body's brace");
    assert_eq!((d.primary.start, d.primary.end), (brace, brace + 1));
    assert_eq!(d.primary.line, 2);
}

#[test]
fn an_if_with_no_else_lets_a_fn_reach_its_end() {
    let src = "fn g(x: u8) -> u8 {\n  if x > 2 {\n    return 1\n  }\n}\nscene Main {\n  let y = g(2)\n}\n";
    let d = one(src);
    assert_eq!(
        d.message,
        "fn g returns u8 but can reach its end at :5 without return"
    );
}

#[test]
fn an_else_branch_that_falls_through_is_refused() {
    let src = "fn g(x: u8) -> u8 {\n  if x > 2 {\n    return 1\n  } else {\n    let z = x\n  }\n}\nscene Main {\n  let y = g(2)\n}\n";
    one(src);
}

#[test]
fn an_optional_result_gets_no_implicit_none() {
    let src = format!(
        "{BALL}proc h(c: bool) -> Ball? {{\n  if c {{\n    return none\n  }}\n}}\nscene Main {{\n  let z = h(true)\n}}\n"
    );
    let d = one(&src);
    assert_eq!(
        d.message,
        "proc h returns Ball? but can reach its end at :8 without return"
    );
    assert_eq!(
        d.remedy.as_deref(),
        Some("end every path with a return of type Ball, or return none")
    );
}

#[test]
fn a_value_match_as_the_last_statement_returns_nothing() {
    let src = "enum Mood { idle, walk }\nfn m(d: Mood) -> u8 {\n  match d {\n    .idle => 1\n    .walk => { }\n  }\n}\nscene Main {\n  let y = m(.idle)\n}\n";
    one(src);
}

#[test]
fn a_task_with_a_result_that_falls_off_is_refused() {
    let src = "task t() -> u8 {\n  wait 1\n}\nscene Main {\n  let x = await t()\n}\n";
    let d = one(src);
    assert_eq!(
        d.message,
        "task t returns u8 but can reach its end at :3 without return"
    );
}

#[test]
fn a_bounded_while_whose_condition_can_fail_exits() {
    let src = "fn f(n: u8) -> u8 {\n  var i: u8 = 0\n  while i < n max 8 {\n    return i\n  }\n}\nscene Main {\n  let y = f(2)\n}\n";
    one(src);
}

#[test]
fn a_loop_with_a_break_exits() {
    let src = "task t() -> u8 {\n  loop {\n    wait 1\n    if pressed.a {\n      break\n    }\n  }\n}\nscene Main {\n  let x = await t()\n}\n";
    one(src);
}

#[test]
fn a_for_over_a_pool_may_run_no_pass() {
    let src = "pool balls: Ball[4]\nactor Ball 8x8 {\n  hp: u8 = 1\n}\nfn first_hp() -> u8 {\n  for b in balls {\n    return b.hp\n  }\n}\nscene Main {\n  let y = first_hp()\n}\n";
    one(src);
}

#[test]
fn each_callable_is_judged_once() {
    let src = "fn a() -> u8 {\n}\nfn b() -> u8 {\n}\nscene Main {\n  let x = a() + b()\n}\n";
    let ds = of(src, "D-NO-RETURN");
    let items: Vec<Option<&str>> = ds.iter().map(|d| d.item.as_deref()).collect();
    assert_eq!(items, [Some("fn a"), Some("fn b")]);
}

/// The refusal reaches the verdict: the typed AST of such a program is
/// never run.
#[test]
fn the_typed_ast_of_a_refused_program_is_refused() {
    let src = "proc f() -> u8 {\n}\nscene Main {\n  let x = f()\n}\n";
    let parse = ldh_syntax::check("t.ldh", src);
    let checked = ldh_check::check(std::slice::from_ref(&parse));
    assert!(checked.runnable().is_none());
    assert!(
        !checked
            .diagnostics
            .iter()
            .any(|d| d.code.name() == "D-CHECKER-GAP"),
        "{:#?}",
        checked.diagnostics
    );
}

// ---- accepted ---------------------------------------------------------------

#[test]
fn every_branch_returning_is_clean() {
    clean(
        "fn g(x: u8) -> u8 {\n  if x > 2 {\n    return 1\n  } else {\n    return 2\n  }\n}\nscene Main {\n  let y = g(2)\n}\n",
    );
}

#[test]
fn a_last_return_after_a_conditional_one_is_clean() {
    clean(
        "fn g(x: u8) -> u8 {\n  if x > 2 {\n    return 1\n  }\n  return 0\n}\nscene Main {\n  let y = g(2)\n}\n",
    );
}

#[test]
fn an_optional_result_ending_in_return_none_is_clean() {
    clean(&format!(
        "{BALL}proc h(c: bool) -> Ball? {{\n  if c {{\n    return none\n  }}\n  return none\n}}\nscene Main {{\n  let z = h(true)\n}}\n"
    ));
}

#[test]
fn a_goto_ends_the_path() {
    clean(
        "proc f(c: bool) -> u8 {\n  if c {\n    return 1\n  }\n  goto T\n}\nscene Main {\n  let x = f(true)\n}\nscene T {\n  loop { yield }\n}\n",
    );
}

#[test]
fn a_bare_kill_ends_the_path() {
    clean(&format!(
        "{BALL}proc f(c: bool) -> u8 {{\n  if c {{\n    return 1\n  }}\n  kill\n}}\nscene Main {{\n  let x = f(true)\n}}\n"
    ));
}

#[test]
fn a_while_true_with_no_break_has_no_exit() {
    clean(
        "fn f(n: u8) -> u8 {\n  var i: u8 = 0\n  while true max 8 {\n    if i == n {\n      return i\n    }\n    i += 1\n  }\n}\nscene Main {\n  let y = f(2)\n}\n",
    );
}

#[test]
fn a_task_loop_with_no_break_has_no_exit() {
    clean(
        "task t() -> u8 {\n  loop {\n    wait 1\n    if pressed.a {\n      return 1\n    }\n  }\n}\nscene Main {\n  let x = await t()\n}\n",
    );
}

#[test]
fn a_match_whose_every_arm_returns_is_clean() {
    clean(
        "enum Mood { idle, walk }\nfn m(d: Mood) -> u8 {\n  match d {\n    .idle => { return 1 }\n    .walk => { return 2 }\n  }\n}\nscene Main {\n  let y = m(.idle)\n}\n",
    );
}

#[test]
fn a_guard_whose_else_returns_then_a_return_is_clean() {
    clean(
        "fn f(c: bool) -> u8 {\n  guard c else {\n    return 0\n  }\n  return 1\n}\nscene Main {\n  let y = f(true)\n}\n",
    );
}

#[test]
fn a_callable_with_no_result_may_reach_its_end() {
    clean("proc f(c: bool) {\n  if c {\n    return\n  }\n}\nscene Main {\n  f(true)\n}\n");
}

/// A call of a callable that may stop the trail, by a `goto` or its own
/// `kill`, may be how a path ends, so the caller is not judged
/// (question 983, the conservative reading).
#[test]
fn a_call_that_may_stop_the_trail_may_end_the_path() {
    clean(
        "proc fail() {\n  goto T\n}\nproc f(c: bool) -> u8 {\n  if c {\n    return 1\n  }\n  fail()\n}\nscene Main {\n  let x = f(true)\n}\nscene T {\n  loop { yield }\n}\n",
    );
}

/// A `repeat` or `for` that surely runs a pass, every pass of which
/// leaves, is no way to the end (question 983, the conservative reading).
#[test]
fn a_loop_that_runs_a_pass_and_always_leaves_ends_the_path() {
    clean("fn f() -> u8 {\n  repeat 3 {\n    return 1\n  }\n}\nscene Main {\n  let x = f()\n}\n");
    clean(
        "fn f() -> u8 {\n  for i in 0..4 {\n    return i\n  }\n}\nscene Main {\n  let x = f()\n}\n",
    );
    clean(
        "fn f(a: u8[4]) -> u8 {\n  for v in a {\n    return v\n  }\n}\nscene Main {\n  let x = f([1, 2, 3, 4])\n}\n",
    );
}

/// What may run no pass, or goes on to another, still reaches the end.
#[test]
fn a_loop_that_may_run_no_pass_or_continues_reaches_the_end() {
    one(
        "fn f(n: u8) -> u8 {\n  repeat n {\n    return 1\n  }\n}\nscene Main {\n  let x = f(2)\n}\n",
    );
    one(
        "fn f(n: u8) -> u8 {\n  for i in 0..n {\n    return i\n  }\n}\nscene Main {\n  let x = f(2)\n}\n",
    );
    one(
        "fn f() -> u8 {\n  for i in 4..4 {\n    return i\n  }\n}\nscene Main {\n  let x = f()\n}\n",
    );
    one(
        "fn f(c: bool) -> u8 {\n  repeat 3 {\n    if c {\n      continue\n    }\n    return 1\n  }\n}\nscene Main {\n  let x = f(true)\n}\n",
    );
    one(
        "fn f(c: bool) -> u8 {\n  repeat 3 {\n    if c {\n      break\n    }\n    return 1\n  }\n}\nscene Main {\n  let x = f(true)\n}\n",
    );
}

/// A result type refused for itself is that error's alone: the fix may be
/// to drop the result (one diagnostic per cause).
#[test]
fn a_refused_result_type_draws_only_its_own_code() {
    for (src, code) in [
        (
            "actor Rock 8x8 {\n  hp: u8 = 1\n}\nproc f() -> pool Rock {\n}\nscene Main {\n  f()\n}\n",
            "D-POOL-TYPE-PLACE",
        ),
        (
            "proc f() -> u8? {\n}\nscene Main {\n  let x = f()\n}\n",
            "D-OPTIONAL-VALUE",
        ),
        (
            "proc f() -> Nope {\n}\nscene Main {\n  let x = f()\n}\n",
            "D-UNKNOWN-NAME",
        ),
    ] {
        let codes: Vec<&str> = reported(src).iter().map(|d| d.code.name()).collect();
        assert_eq!(codes, [code], "{src}");
    }
}

/// A `loop` in a proc is D-LOOP-UNBOUNDED; it has no exit, so it draws no
/// D-NO-RETURN beside it (one diagnostic per cause).
#[test]
fn an_unbounded_loop_draws_only_its_own_code() {
    let src = "proc f() -> u8 {\n  loop { }\n}\nscene Main {\n  let x = f()\n}\n";
    let codes: Vec<&str> = reported(src).iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, ["D-LOOP-UNBOUNDED"]);
}
