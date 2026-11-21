//! Review rv210's probes of D-NO-RETURN (53d36b0e) and the clause-less
//! text's single refusal (21d64b7e). A red probe is `#[ignore]`d with its
//! finding's number.

use ldh_diag::{Diagnostic, Severity};

fn all(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    ldh_check::check(&[parse]).diagnostics
}

fn reported(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:#?}\n{src}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

fn names(ds: &[Diagnostic]) -> Vec<&'static str> {
    ds.iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name())
        .collect()
}

#[track_caller]
fn refused_once(src: &str) {
    let ds = reported(src);
    let n = ds.iter().filter(|d| d.code.name() == "D-NO-RETURN").count();
    assert_eq!(n, 1, "want one D-NO-RETURN:\n{:#?}\n{src}", names(&ds));
}

/// No error of any kind (D-CHECKER-GAP included).
#[track_caller]
fn clean(src: &str) {
    let ds = reported(src);
    assert!(names(&ds).is_empty(), "want clean: {:#?}\n{src}", ds);
}

// ---- F1: a counted loop that leaves exempts the whole callable ------------

/// Question 983 and 08's row say a `repeat 3` whose every pass leaves
/// "ends the path"; the code instead stops judging the callable, so a
/// fall-off on another path checks clean.
#[test]
#[ignore = "red probe: rv210 F1"]
fn a_counted_loop_in_one_branch_does_not_excuse_the_other() {
    refused_once(
        "fn f(x: bool) -> u8 {\n  if x {\n    repeat 3 {\n      return 1\n    }\n  }\n}\nscene Main {\n  let y = f(false)\n}\n",
    );
}

#[test]
#[ignore = "red probe: rv210 F1"]
fn a_counted_loop_before_a_fall_off_does_not_excuse_it() {
    refused_once(
        "fn f(x: bool, a: u8[2]) -> u8 {\n  if x {\n    for v in a {\n      return v\n    }\n  }\n  var z: u8 = 0\n}\nscene Main {\n  let y = f(false, [1, 2])\n}\n",
    );
}

// ---- shapes that hold ------------------------------------------------------

#[test]
fn nested_ifs_that_all_return_are_clean() {
    clean(
        "fn f(a: bool, b: bool) -> u8 {\n  if a {\n    if b {\n      return 1\n    } else {\n      return 2\n    }\n  } else if b {\n    return 3\n  } else {\n    return 4\n  }\n}\nscene Main {\n  let y = f(true, false)\n}\n",
    );
}

#[test]
fn a_break_of_an_inner_loop_does_not_exit_the_outer() {
    clean(
        "task t() -> u8 {\n  loop {\n    loop {\n      wait 1\n      break\n    }\n    if pressed.a {\n      return 1\n    }\n  }\n}\nscene Main {\n  let x = await t()\n}\n",
    );
}

#[test]
fn a_break_in_a_match_arm_exits_a_while_true() {
    refused_once(
        "enum Mood { idle, walk }\ntask t(m: Mood) -> u8 {\n  while true {\n    wait 1\n    match m {\n      .idle => { break }\n      .walk => { return 1 }\n    }\n  }\n}\nscene Main {\n  let x = await t(.idle)\n}\n",
    );
}

#[test]
fn a_match_on_an_enum_whose_arms_return_or_goto_is_clean() {
    clean(
        "enum Mood { idle, walk }\nproc f(m: Mood) -> u8 {\n  match m {\n    .idle => { return 1 }\n    .walk => { goto T }\n  }\n}\nscene Main {\n  let x = f(.idle)\n}\nscene T {\n  loop { yield }\n}\n",
    );
}

#[test]
fn a_match_with_a_wildcard_arm_returning_is_clean() {
    clean(
        "fn f(n: u8) -> u8 {\n  match n {\n    0 => { return 1 }\n    _ => { return 2 }\n  }\n}\nscene Main {\n  let x = f(1)\n}\n",
    );
}

#[test]
fn a_match_of_numbers_without_a_wildcard_falls_off() {
    refused_once(
        "fn f(n: u8) -> u8 {\n  match n {\n    0 => { return 1 }\n    1 => { return 2 }\n  }\n}\nscene Main {\n  let x = f(1)\n}\n",
    );
}

#[test]
fn repeat_zero_and_an_empty_range_fall_off() {
    refused_once(
        "fn f() -> u8 {\n  repeat 0 {\n    return 1\n  }\n}\nscene Main {\n  let x = f()\n}\n",
    );
    refused_once(
        "fn f() -> u8 {\n  for i in 0..0 {\n    return i\n  }\n}\nscene Main {\n  let x = f()\n}\n",
    );
}

#[test]
fn an_inclusive_one_value_range_runs_a_pass() {
    clean(
        "fn f() -> u8 {\n  for i in 0..=0 {\n    return i\n  }\n}\nscene Main {\n  let x = f()\n}\n",
    );
}

/// A const count is "may run none" under the built reading: a program
/// that cannot fall off is refused (LOW: a loop every pass of which
/// returns is an odd thing to write).
#[test]
#[ignore = "red probe: rv210 F4"]
fn repeat_of_a_positive_const_runs_a_pass() {
    clean(
        "let N: u8 = 3\nfn f() -> u8 {\n  repeat N {\n    return 1\n  }\n}\nscene Main {\n  let x = f()\n}\n",
    );
}

#[test]
fn a_continue_in_a_nested_loop_is_not_the_outer_loops() {
    clean(
        "fn f(c: bool) -> u8 {\n  repeat 3 {\n    repeat 2 {\n      if c {\n        continue\n      }\n    }\n    return 1\n  }\n}\nscene Main {\n  let x = f(true)\n}\n",
    );
}

#[test]
fn a_kill_of_another_actor_does_not_end_the_path() {
    refused_once(
        "actor Ball 8x8 {\n  hp: u8 = 1\n}\nproc f(b: Ball, c: bool) -> u8 {\n  if c {\n    return 1\n  }\n  kill b\n}\nscene Main {\n  loop { yield }\n}\n",
    );
}

#[test]
fn a_dropped_task_result_still_needs_a_return() {
    refused_once("task t() -> u8 {\n  wait 1\n}\nscene Main {\n  await t()\n}\n");
}

#[test]
fn an_optional_fn_result_returning_none_on_the_last_path_is_clean() {
    clean(
        "actor Ball 8x8 {\n  hp: u8 = 1\n}\nproc f(b: Ball, c: bool) -> Ball? {\n  if c {\n    return b\n  }\n  return none\n}\nscene Main {\n  loop { yield }\n}\n",
    );
}

/// A `return` in each arm of a task's race leaves on both.
#[test]
fn a_return_inside_each_race_arm_of_a_task_is_clean() {
    clean(
        "task t() -> u8 {\n  race {\n    wait 1\n    return 1\n  } with {\n    wait 2\n    return 2\n  }\n}\nscene Main {\n  let x = await t()\n}\n",
    );
}

// ---- recovery --------------------------------------------------------------

/// A syntax error inside the last `return` must not draw a second error
/// that the body can reach its end (08 ▸ Style guide 3).
#[test]
fn a_syntax_error_in_the_return_draws_no_d_no_return() {
    let src = "fn f(x: u8) -> u8 {\n  return x +\n}\nscene Main {\n  let y = f(1)\n}\n";
    let errs = names(&all(src));
    assert!(!errs.contains(&"D-NO-RETURN"), "{errs:?}");
}

#[test]
#[ignore = "red probe: rv210 F6"]
fn a_misspelled_return_keyword_draws_one_error() {
    let src = "fn f(x: u8) -> u8 {\n  retrun x\n}\nscene Main {\n  let y = f(1)\n}\n";
    let errs = names(&all(src));
    assert!(errs.len() <= 1, "{errs:?}");
}

#[test]
fn an_unclosed_body_draws_no_d_no_return() {
    let src =
        "fn f(x: u8) -> u8 {\n  if x > 1 {\n    return 1\n  \n}\nscene Main {\n  let y = f(1)\n}\n";
    let errs = names(&all(src));
    assert!(!errs.contains(&"D-NO-RETURN"), "{errs:?}");
}

/// A return whose value the elaborator refuses still leaves.
#[test]
fn a_mistyped_return_value_draws_only_its_own_code() {
    let src = "fn f(x: u8) -> u8 {\n  return \"hi\"\n}\nscene Main {\n  let y = f(1)\n}\n";
    let errs = names(&reported(src));
    assert!(!errs.contains(&"D-NO-RETURN"), "{errs:?}");
    assert!(!errs.is_empty(), "the mistyped value is refused");
}

/// An undeclared name in the result type: its own error only.
#[test]
fn an_undeclared_result_type_draws_only_its_own_code() {
    let src = "fn f() -> Nope {\n}\nscene Main {\n  loop { yield }\n}\n";
    let errs = names(&reported(src));
    assert!(!errs.contains(&"D-NO-RETURN"), "{errs:?}");
}

// ---- more shapes -----------------------------------------------------------

/// The recovery probes above are not vacuous: D-NO-RETURN is judged in
/// a file with a syntax error elsewhere.
#[test]
fn d_no_return_is_judged_beside_an_unrelated_syntax_error() {
    let src = "fn f() -> u8 {\n}\nscene Main {\n  let y = (1 +\n  loop { yield }\n}\n";
    assert!(names(&all(src)).contains(&"D-NO-RETURN"));
}

/// The walk counts a match total only on a union, an enum or a row, or
/// with `_` or a binder; `true` and `false` cover a bool too.
#[test]
#[ignore = "red probe: rv210 F3"]
fn a_match_on_a_bool_whose_arms_both_return() {
    clean(
        "fn f(b: bool) -> u8 {\n  match b {\n    true => { return 1 }\n    false => { return 0 }\n  }\n}\nscene Main {\n  let x = f(true)\n}\n",
    );
}

/// A table's row count is fixed and positive; the built reading counts
/// it as may-run-none (F4's class).
#[test]
#[ignore = "red probe: rv210 F4"]
fn a_for_over_a_table_every_pass_returning() {
    clean(
        "record Stats { hp: u8 }\ntable foes: Stats (hp) {\n  SLIME: 12\n}\nfn f() -> u8 {\n  for r in foes {\n    return r.hp\n  }\n}\nscene Main {\n  let x = f()\n}\n",
    );
}

/// A task awaiting a task that never ends cannot reach its own end.
#[test]
#[ignore = "red probe: rv210 F7"]
fn a_task_awaiting_a_task_that_never_returns() {
    clean(
        "task forever() {\n  loop { wait 1 }\n}\ntask t() -> u8 {\n  if pressed.a {\n    return 1\n  }\n  await forever()\n}\nscene Main {\n  let x = await t()\n}\n",
    );
}

/// D-NO-RETURN is judged under deep nesting short of the walk's depth.
#[test]
fn deep_nesting_short_of_the_walk_depth_is_judged() {
    let mut body = String::new();
    for _ in 0..200 {
        body.push_str("if true {\n");
    }
    for _ in 0..200 {
        body.push_str("}\n");
    }
    let src = format!("fn f() -> u8 {{\n{body}}}\nscene Main {{\n  let x = f()\n}}\n");
    refused_once(&src);
}
