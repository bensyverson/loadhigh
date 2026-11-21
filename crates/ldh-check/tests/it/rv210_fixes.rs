//! Review rv210's fixes beyond its probes (rv210_probes.rs): what each fix
//! changes in the flow walk D-NO-RETURN and D-ELSE-MUST-LEAVE share
//! (optional_flow.rs), and in the rules beside them (leaf `pidCUv`).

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

fn errors(ds: &[Diagnostic]) -> Vec<&'static str> {
    ds.iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name())
        .collect()
}

#[track_caller]
fn only(src: &str, code: &str) {
    let ds = reported(src);
    assert_eq!(errors(&ds), [code], "{ds:#?}\n{src}");
}

#[track_caller]
fn clean(src: &str) {
    let ds = reported(src);
    assert!(errors(&ds).is_empty(), "want clean: {ds:#?}\n{src}");
}

// ---- F1: a counted loop whose every pass leaves ends its own path ---------

/// D-ELSE-MUST-LEAVE reads the same walk: an `else` ending in such a
/// loop leaves (it was refused while D-NO-RETURN's reading was its own).
#[test]
fn an_else_ending_in_a_counted_loop_that_returns_leaves() {
    clean(
        "var n: u8 = 0\nproc f() {\n  guard n > 0 else {\n    repeat 2 {\n      return\n    }\n  }\n  n = 1\n}\nscene Main {\n  f()\n  loop { yield }\n}\nstart Main\n",
    );
    clean(
        "var n: u8 = 0\nproc f(a: u8[2]) {\n  guard n > 0 else {\n    for v in a {\n      return\n    }\n  }\n  n = 1\n}\nscene Main {\n  f([1, 2])\n  loop { yield }\n}\nstart Main\n",
    );
}

/// What must still be refused: a loop that may run no pass completes.
#[test]
fn an_else_ending_in_a_loop_that_may_run_none_still_must_leave() {
    only(
        "var n: u8 = 0\nproc f(k: u8) {\n  guard n > 0 else {\n    repeat k {\n      return\n    }\n  }\n  n = 1\n}\nscene Main {\n  f(1)\n  loop { yield }\n}\nstart Main\n",
        "D-ELSE-MUST-LEAVE",
    );
    only(
        "var n: u8 = 0\nproc f() {\n  guard n > 0 else {\n    repeat 2 {\n      if n == 0 {\n        break\n      }\n      return\n    }\n  }\n  n = 1\n}\nscene Main {\n  f()\n  loop { yield }\n}\nstart Main\n",
        "D-ELSE-MUST-LEAVE",
    );
}

/// A fall-off past such a loop is no path either.
#[test]
fn a_statement_past_a_counted_loop_that_returns_is_not_a_fall_off() {
    clean(
        "fn f() -> u8 {\n  repeat 3 {\n    return 1\n  }\n  let z: u8 = 0\n}\nscene Main {\n  let x = f()\n}\n",
    );
}

// ---- F3: a match on a bool ------------------------------------------------

#[test]
fn a_bool_match_missing_an_arm_falls_off() {
    only(
        "fn f(b: bool) -> u8 {\n  match b {\n    true => { return 1 }\n  }\n}\nscene Main {\n  let x = f(true)\n}\n",
        "D-NO-RETURN",
    );
}

/// A guarded arm covers nothing, as D-MATCH-NOT-EXHAUSTIVE counts it.
#[test]
fn a_guarded_arm_covers_nothing() {
    only(
        "fn f(n: u8) -> u8 {\n  match n {\n    _ if n > 3 => { return 1 }\n  }\n}\nscene Main {\n  let x = f(1)\n}\n",
        "D-NO-RETURN",
    );
    only(
        "fn f(b: bool, n: u8) -> u8 {\n  match b {\n    true if n > 3 => { return 1 }\n    false => { return 0 }\n  }\n}\nscene Main {\n  let x = f(true, 1)\n}\n",
        "D-NO-RETURN",
    );
    only(
        "fn f(n: u8) -> u8 {\n  match n {\n    k if k > 3 => { return 1 }\n  }\n}\nscene Main {\n  let x = f(1)\n}\n",
        "D-NO-RETURN",
    );
}

#[test]
fn an_else_ending_in_a_bool_match_whose_arms_leave_leaves() {
    clean(
        "var n: u8 = 0\nproc f(c: bool) {\n  guard n > 0 else {\n    match c {\n      true => { return }\n      false => { return }\n    }\n  }\n  n = 1\n}\nscene Main {\n  f(true)\n  loop { yield }\n}\nstart Main\n",
    );
}

#[test]
fn an_else_ending_in_a_guarded_wildcard_arm_must_leave() {
    only(
        "var n: u8 = 0\nproc f() {\n  guard n > 0 else {\n    match n {\n      _ if n > 1 => { return }\n    }\n  }\n  n = 1\n}\nscene Main {\n  f()\n  loop { yield }\n}\nstart Main\n",
        "D-ELSE-MUST-LEAVE",
    );
}

// ---- F4: a constant count and a table -------------------------------------

#[test]
fn a_constant_count_of_zero_falls_off() {
    only(
        "let N: u8 = 0\nfn f() -> u8 {\n  repeat N {\n    return 1\n  }\n}\nscene Main {\n  let x = f()\n}\n",
        "D-NO-RETURN",
    );
}

#[test]
fn an_untyped_constant_and_a_constant_range_end_run_a_pass() {
    clean(
        "let N = 2\nfn f() -> u8 {\n  repeat N {\n    return 1\n  }\n}\nscene Main {\n  let x = f()\n}\n",
    );
    clean(
        "let N: u8 = 4\nfn f() -> u8 {\n  for i in 0..N {\n    return i\n  }\n}\nscene Main {\n  let x = f()\n}\n",
    );
    only(
        "let N: u8 = 0\nfn f() -> u8 {\n  for i in 0..N {\n    return i\n  }\n}\nscene Main {\n  let x = f()\n}\n",
        "D-NO-RETURN",
    );
}

/// A top-level `var` is no constant: its count may be zero.
#[test]
fn a_var_count_may_run_none() {
    only(
        "var N: u8 = 3\nfn f() -> u8 {\n  repeat N {\n    return 1\n  }\n}\nscene Main {\n  let x = f()\n}\n",
        "D-NO-RETURN",
    );
}

// ---- F6: one error for one mistake ---------------------------------------

/// A call of an undeclared name may be a misspelled `return` or `goto`, or
/// a misspelled call of a callable that never returns (question 983 (b)),
/// so it leaves D-NO-RETURN unjudged.
#[test]
fn a_call_of_an_undeclared_name_draws_only_d_unknown_name() {
    only(
        "fn f(x: u8) -> u8 {\n  retrun(x)\n}\nscene Main {\n  let y = f(1)\n}\n",
        "D-UNKNOWN-NAME",
    );
}

/// What must still be refused: an undeclared name that heads no
/// statement is no way out.
#[test]
fn an_undeclared_value_still_draws_d_no_return() {
    let ds = reported("fn f() -> u8 {\n  let z: u8 = nope\n}\nscene Main {\n  let y = f()\n}\n");
    let mut got = errors(&ds);
    got.sort_unstable();
    assert_eq!(got, ["D-NO-RETURN", "D-UNKNOWN-NAME"], "{ds:#?}");
}

/// A syntax error in an `else` is the parser's alone: what it could not
/// read may be the way out.
#[test]
fn a_syntax_error_in_an_else_draws_no_d_else_must_leave() {
    let src = "var n: u8 = 0\nproc f() {\n  guard n > 0 else {\n    retrun\n  }\n  n = 1\n}\nscene Main {\n  f()\n  loop { yield }\n}\nstart Main\n";
    assert!(!errors(&all(src)).contains(&"D-ELSE-MUST-LEAVE"));
}

/// An unknown place written in a fn is D-UNKNOWN-NAME's alone, not also a
/// write the checker cannot place (D-FN-IMPURE).
#[test]
fn a_write_of_an_undeclared_name_in_a_fn_is_only_unknown() {
    only(
        "fn f(x: u8) -> u8 {\n  nope = x\n  return x\n}\nscene Main {\n  let y = f(1)\n}\n",
        "D-UNKNOWN-NAME",
    );
    only(
        "fn f(x: u8) -> u8 {\n  nope.hp = x\n  return x\n}\nscene Main {\n  let y = f(1)\n}\n",
        "D-UNKNOWN-NAME",
    );
}

/// What must still be refused: a fn writing a declared global.
#[test]
fn a_fn_writing_a_global_is_still_impure() {
    only(
        "var g: u8 = 0\nfn f(x: u8) -> u8 {\n  g = x\n  return x\n}\nscene Main {\n  let y = f(1)\n}\n",
        "D-FN-IMPURE",
    );
}

// ---- SUSPECTED: a single kind's field of a refused type -------------------

/// The field is declared, so its unguarded read is a mistake of its own
/// beside the unknown type: both are reported.
#[test]
fn an_unguarded_read_of_a_field_of_a_refused_type_is_still_unguarded() {
    let src = "sprite s 8x8 (a, b)\nactor Walker 8x8 sprite s {\n  hp: Nope\n}\nscene A1 {\n  spawn Walker(pos: (8, 8))\n  goto B\n}\nscene B {\n  let h = Walker.hp\n  loop { yield }\n}\nstart A1\n";
    let ds = reported(src);
    let got = errors(&ds);
    assert!(got.contains(&"D-SINGLE-KIND-UNGUARDED"), "{ds:#?}");
    assert!(got.contains(&"D-UNKNOWN-NAME"), "{ds:#?}");
}
