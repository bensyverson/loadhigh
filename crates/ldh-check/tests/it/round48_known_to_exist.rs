//! Rulings ▸ Forty-eighth round 26: testing or unwrapping a value already
//! known to exist is refused (D-NEVER-NONE): `b != none`, `b == none`,
//! `let b`, `let s = b` and `let s = b else` on a name the flow walk has
//! narrowed or whose type is a reference that is not optional. Legal again
//! after a wait, an assignment that ends the narrowing, and at a loop's top
//! when the body can end it; a field or top-level `var` is narrowed only
//! within one statement, so its test in a later one is legal.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .into_iter()
        // Part 12 Revision 65: D-CHECKER-GAP refuses a program the elaborator
        // cannot type yet (fail closed); these tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .collect::<Vec<_>>()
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

/// Each diagnostic as `CODE: message | remedy :line`, counted from the
/// body's first line.
fn all(body: &str) -> Vec<String> {
    checked(&with(body))
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line - 5
            )
        })
        .collect()
}

fn clean(body: &str) {
    assert_eq!(all(body), Vec::<String>::new(), "{body}");
}

#[test]
fn a_test_of_a_narrowed_name_is_refused() {
    assert_eq!(
        all("proc a(b: Ball?) {
  guard let b else { return }
  if b != none {
    b.vx = 1
  }
  if flag || b == none {
    g = 1
  }
}
"),
        [
            "D-NEVER-NONE: b cannot be none here (already checked), so b != none is always true | drop the test; b is already known to exist :3",
            "D-NEVER-NONE: b cannot be none here (already checked), so b == none is always false | drop the test and what runs only when it holds :6",
        ]
    );
}

#[test]
fn a_test_of_a_reference_that_is_not_optional_is_refused() {
    assert_eq!(
        all("proc a(b: Ball) {\n  if b != none {\n    b.vx = 1\n  }\n}\n"),
        [
            "D-NEVER-NONE: b cannot be none here (its type is Ball), so b != none is always true | drop the test; b is already known to exist :2"
        ]
    );
}

#[test]
fn a_test_after_an_unwrap_in_one_condition_is_refused() {
    let got = all("proc a(b: Ball?) {\n  if let b, b != none {\n    b.vx = 1\n  }\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "D-NEVER-NONE: b cannot be none here (already checked), so b != none is always true"
        ),
        "{got:#?}"
    );
}

#[test]
fn unwrapping_a_value_known_to_exist_is_refused() {
    assert_eq!(
        all("proc a(b: Ball, c: Ball?) {
  if let b {
    g = 1
  }
  guard let c else { return }
  if let c {
    g = 2
  }
  if let s = c {
    s.vx = 3
  }
  if flag, let s = b {
    s.vx = 4
  }
  let t = c else { return }
  t.vx = 5
}
"),
        [
            "D-NEVER-NONE: b cannot be none here (its type is Ball), so let b always holds | drop let b; b is already known to exist :2",
            "D-NEVER-NONE: c cannot be none here (already checked), so let c always holds | drop let c; c is already known to exist :6",
            "D-NEVER-NONE: c cannot be none here (already checked), so let s = c always holds | drop let s = c and write c for s :9",
            "D-NEVER-NONE: b cannot be none here (its type is Ball), so let s = b always holds | drop let s = b and write b for s :12",
            "D-NEVER-NONE: c cannot be none here (already checked), so let t = c never runs its else | drop the else: let t = c :15",
        ]
    );
}

#[test]
fn a_recheck_after_a_wait_is_legal() {
    // `kb` makes Ball killable: a wait keeps the narrowing of a kind
    // nothing kills (question 282), and a recheck there is D-NEVER-NONE.
    clean(
        "task t(b: Ball?) {
  if let b {
    wait 1
    if let b {
      b.vx = 1
    }
    guard let b else { return }
    wait 1
    if let s = b {
      s.vx = 2
    }
  }
}
proc kb(b: Ball) {
  kill b
}
",
    );
}

#[test]
/// An assignment ended the narrowing here until rulings ▸ Seventy-sixth
/// round 1; assigning a name `let d` unwrapped is a `let`'s write to the
/// elaborator (an open question, leaf `HiNeS6`'s report), so the recheck
/// follows the assignment to the `var` outside the unwrapping.
fn a_recheck_after_an_assignment_that_ends_the_narrowing_is_legal() {
    clean(
        "proc a(p: Ball?, q: Ball?) {
  var d: Ball? = p
  if let d {
    d.vx = 1
  }
  d = q
  if let d {
    d.vx = 1
  }
}
",
    );
}

#[test]
/// Written with `if d == none { return }` and an assignment in the body
/// until rulings ▸ Seventy-sixth round 1; a wait of a kind some `kill` can
/// kill ends the unwrapping now, since an unwrapped name is a `let` to the
/// elaborator (binders.rs ▸ narrow).
fn a_loop_whose_body_ends_the_narrowing_may_test_at_its_top() {
    clean(
        "task a(p: Ball?) {
  guard let p else { return }
  loop {
    if let p {
      p.vx = 1
    }
    wait 1
  }
}
proc kb(b: Ball) { kill b }
",
    );
}

#[test]
fn a_field_or_top_level_var_is_tested_again_in_a_later_statement() {
    let src = "actor Ball 8x8 {
  vx: i8 = 0
}
var target: Ball? = none
actor Seeker 8x8 {
  prey: Ball? = none
  every frame {
    if prey != none {
      if prey != none {
        prey.vx = 1
      }
    }
  }
  yield
}
proc a() {
  if target == none { return }
  if target != none {
    target.vx = 1
  }
}
";
    // The accesses are D-OPTIONAL-UNCHECKED (a field's narrowing ends with
    // its statement); neither second test is D-NEVER-NONE.
    let got: Vec<String> = checked(src)
        .iter()
        .map(|d| format!("{} :{}", d.code.name(), d.primary.line))
        .collect();
    assert_eq!(
        got,
        ["D-OPTIONAL-UNCHECKED :10", "D-OPTIONAL-UNCHECKED :19"]
    );
}

// A `match` with a `none =>` arm on a narrowed value was not refused
// here until question 311 was ruled (leaf `RZoSi3`): round49_flow.rs ▸
// a_none_arm_on_a_narrowed_local_never_matches.
