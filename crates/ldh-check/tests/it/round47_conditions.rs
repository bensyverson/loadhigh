//! Rulings ▸ Forty-seventh round 8, 9 and 13 in the checker (leaf
//! `VFAGKn`'s checker half): a guard's and a `let … else`'s `else` must
//! leave (D-ELSE-MUST-LEAVE); `let b` unwraps `b` under its own name; a
//! guard's tests guard what follows; a chain is `&&`; the clauses' scopes;
//! the CFG's guard arm; a call in a later clause runs conditionally.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// A kind Ball that nothing kills, a flag and a number (lines 1 to 5).
const DECLS: &str = "actor Ball 8x8 {
  vx: i8 = 0
}
var flag: bool = false
var g: i8 = 0
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

/// Each diagnostic of `body` as `CODE: message :line`, the line counted
/// from the body's first.
fn all(body: &str) -> Vec<String> {
    checked(&with(body))
        .iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line - 5))
        .collect()
}

/// Each diagnostic of `body` as `CODE :line`.
fn codes(body: &str) -> Vec<String> {
    checked(&with(body))
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line - 5))
        .collect()
}

fn clean(body: &str) {
    assert_eq!(all(body), Vec::<String>::new(), "{body}");
}

// ---- an else must leave -----------------------------------------------------

#[test]
fn a_guards_else_that_falls_through_is_refused() {
    let got = checked(&with(
        "proc a(b: Ball?) {\n  guard let s = b else { g = 1 }\n  s.vx = 1\n}\n",
    ));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(got[0].code.name(), "D-ELSE-MUST-LEAVE");
    assert_eq!(
        got[0].message,
        "the else block of guard let s = b reaches its end; it must leave"
    );
    assert_eq!(
        got[0].remedy.as_deref(),
        Some("end it with return, break, continue or goto")
    );
    assert_eq!(got[0].primary.line, 7);
}

#[test]
fn a_let_elses_else_that_falls_through_is_refused() {
    assert_eq!(
        all("proc a(b: Ball?) {\n  let s = b else { g = 1 }\n  s.vx = 1\n}\n"),
        ["D-ELSE-MUST-LEAVE: the else block of let s = b reaches its end; it must leave :2"]
    );
}

#[test]
fn a_guard_with_tests_only_must_leave_too() {
    assert_eq!(
        codes("proc a() {\n  guard flag, g > 0 else {\n    g = 1\n  }\n  g = 2\n}\n"),
        ["D-ELSE-MUST-LEAVE :2"]
    );
}

#[test]
fn an_else_that_leaves_on_one_path_only_is_refused() {
    assert_eq!(
        codes(
            "proc a(b: Ball?) {\n  guard let s = b else {\n    if flag { return }\n  }\n  s.vx = 1\n}\n"
        ),
        ["D-ELSE-MUST-LEAVE :2"]
    );
}

#[test]
fn return_break_continue_and_goto_each_leave() {
    clean(
        "proc r(b: Ball?, c: Ball?) {
  guard let s = b else { return }
  s.vx = 1
  let t = c else { return }
  t.vx = 1
}
proc k(b: Ball?) {
  repeat 3 {
    guard let s = b else { break }
    s.vx = 1
  }
}
proc c(b: Ball?) {
  repeat 3 {
    guard let s = b else { continue }
    s.vx = 1
  }
}
scene Play {
  guard flag else { goto Play }
  g = 1
}
",
    );
}

#[test]
fn an_else_whose_every_path_leaves_leaves() {
    clean(
        "proc a(b: Ball?) {
  guard let s = b else {
    if flag {
      return
    } else {
      return
    }
  }
  s.vx = 1
}
task t(b: Ball?) {
  guard let s = b else {
    loop {
      wait 1
    }
  }
  s.vx = 1
}
",
    );
}

// ---- let b --------------------------------------------------------------------

#[test]
fn let_b_unwraps_b_under_its_own_name() {
    clean(
        "proc a(b: Ball?) {
  if let b {
    b.vx = 1
  }
}
proc c(p: Ball?) {
  var d: Ball? = p
  if let d, d.vx > 0 {
    d.vx = 2
  }
}
proc e(b: Ball?) {
  guard let b else { return }
  b.vx = 3
}
proc f(b: Ball?, c: Ball?) {
  if flag, let b, let c {
    b.vx = c.vx
  }
}
",
    );
}

#[test]
fn let_b_leaves_b_optional_where_it_failed() {
    let got = codes(
        "proc a(b: Ball?) {
  if let b {
    g = 1
  } else {
    b.vx = 1
  }
  b.vx = 2
}
proc c(b: Ball?) {
  guard let b else {
    b.vx = 3
    return
  }
}
",
    );
    assert_eq!(
        got,
        [
            "D-OPTIONAL-UNCHECKED :5",
            "D-OPTIONAL-UNCHECKED :7",
            "D-OPTIONAL-UNCHECKED :11"
        ]
    );
}

/// Decided (leaf `VFAGKn`): the unwrapped `b` is the optional narrowed, as
/// after `if b != none`, so a wait ends it and the flow rule alone reports
/// the access after it; D-REF-ACROSS-WAIT, which judges a reference that
/// is not optional, does not.
#[test]
fn an_unwrapped_b_held_across_a_wait_is_checked_again() {
    let body = "proc k(b: Ball) {
  kill b
}
task t(b: Ball?) {
  if let b {
    wait 1
    b.vx = 1
  }
}
task u(b: Ball?) {
  guard let b else { return }
  wait 1
  if let b {
    b.vx = 2
  }
}
";
    assert_eq!(
        all(body),
        // The wait's line in the message counts from the file's first line.
        ["D-OPTIONAL-UNCHECKED: b may be none here (checked before wait 1 (:11)) :7"]
    );
}

#[test]
fn let_b_of_a_field_or_a_top_level_var_is_refused() {
    let got = checked(
        "actor Ball 8x8 {
  vx: i8 = 0
}
var target: Ball? = none
actor Seeker 8x8 {
  prey: Ball? = none
  every frame {
    if let prey {
      g = 1
    }
  }
  yield
}
var g: i8 = 0
proc a() {
  guard let target else { return }
  target.vx = 1
}
",
    );
    let got: Vec<String> = got
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line
            )
        })
        .collect();
    assert_eq!(
        got,
        [
            "D-UNWRAP-NOT-LOCAL: let prey unwraps a field, which anything may write between statements | bind a new name: if let t = prey { … } :8",
            "D-UNWRAP-NOT-LOCAL: let target unwraps a top-level var, which anything may write between statements | bind a new name: guard let t = target else { … } :16",
        ]
    );
}

#[test]
fn let_b_of_an_undeclared_name_is_unknown() {
    let got = codes("proc a() {\n  if let q {\n    g = 1\n  }\n}\n");
    assert_eq!(got, ["D-UNKNOWN-NAME :2"]);
}

// ---- a guard's tests guard what follows -------------------------------------

#[test]
fn a_guards_alive_test_guards_the_rest_of_the_block() {
    let src = "actor B 8x8 {\n  hp: u8 = 0\n}\nproc f() {\n  guard B.alive else { return }\n  let h = B.hp\n}\n";
    let p = ldh_syntax::check("t.ldh", src);
    assert_eq!(ldh_check::check(&[p]).diagnostics.len(), 0);
}

#[test]
fn a_guards_alive_test_does_not_guard_its_else() {
    let src = "actor B 8x8 {\n  hp: u8 = 0\n}\nproc f() {\n  guard B.alive else {\n    let h = B.hp\n    return\n  }\n}\n";
    let p = ldh_syntax::check("t.ldh", src);
    let got: Vec<&str> = ldh_check::check(&[p])
        .diagnostics
        .iter()
        .map(|d| d.code.name())
        .collect();
    assert_eq!(got, ["D-SINGLE-KIND-UNGUARDED"]);
}

// ---- a chain is && ------------------------------------------------------------

#[test]
fn a_chain_of_clauses_unwraps_by_its_lets_only() {
    let got = codes(
        "proc a(b: Ball?, c: Ball?) {
  if let b, let c {
    b.vx = c.vx
  } else {
    b.vx = 1
  }
  if let b, c != none {
    b.vx = c.vx
  } else {
    c.vx = 1
  }
}
",
    );
    // A test clause unwraps nothing (rulings ▸ Seventy-sixth round 1):
    // `c` at 8 is unchecked, as `b` and `c` in the else branches are.
    assert_eq!(
        got,
        [
            "D-OPTIONAL-UNCHECKED :5",
            "D-OPTIONAL-UNCHECKED :8",
            "D-OPTIONAL-UNCHECKED :10"
        ]
    );
}

// ---- scopes -------------------------------------------------------------------

#[test]
fn an_else_ifs_binding_ends_with_its_branch() {
    let got = codes(
        "proc a(b: Ball?) {
  if flag {
    g = 1
  } else if let s = b, s.vx > 0 {
    s.vx = 1
  }
  s.vx = 2
}
",
    );
    assert_eq!(got, ["D-UNKNOWN-NAME :7"]);
}

#[test]
fn a_guards_else_sees_none_of_its_bindings() {
    let got = codes(
        "proc a(b: Ball?) {
  guard let s = b, s.vx > 0 else {
    s.vx = 1
    return
  }
  s.vx = 2
}
",
    );
    assert_eq!(got, ["D-UNKNOWN-NAME :3"]);
}

// ---- the CFG's guard arm ------------------------------------------------------

#[test]
fn a_loop_through_a_guard_needs_a_wait_on_both_paths() {
    let got = codes(
        "task w() {
  loop {
    guard flag else {
      wait 1
      continue
    }
  }
}
task x() {
  loop {
    guard flag else { continue }
    wait 1
  }
}
task y() {
  loop {
    guard flag else {
      wait 1
      continue
    }
    wait 1
  }
}
",
    );
    assert_eq!(got, ["D-LOOP-WITHOUT-WAIT :2", "D-LOOP-WITHOUT-WAIT :10"]);
}

// ---- a later clause runs conditionally ----------------------------------------

#[test]
fn a_proc_call_in_a_later_clause_is_not_hoisted() {
    let src = "proc hit() -> u8 {\n  g = 1\n  return 1\n}\nproc a() {\n  if hit() > 0, flag {\n    g = 2\n  }\n  if flag, hit() > 0 {\n    g = 3\n  }\n  guard flag, hit() > 0 else { return }\n}\n";
    let got: Vec<(String, u32, bool)> = checked(&with(src))
        .iter()
        .map(|d| {
            (
                d.code.name().to_owned(),
                d.primary.line - 5,
                !d.fixes.is_empty(),
            )
        })
        .collect();
    let p = "D-PROC-IN-EXPRESSION".to_owned();
    assert_eq!(
        got,
        [(p.clone(), 6, true), (p.clone(), 9, false), (p, 12, false)]
    );
}
