//! Review rv224 of 63f81108 (question 983 (b)): the shapes a call that
//! ends its caller's path could over-reach. A default's call (a field's or
//! a parameter's) is `Inner` to the effect pass and so ends no path; a
//! handler's is its own trail; a match arm's ends that arm alone; a callee
//! that may return keeps every caller's path live; and no dead-code
//! warning names the statements after such a call (08 Revision 1260).

use ldh_diag::Diagnostic;

fn reported(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:#?}\n{src}", parse.errors());
    ldh_check::check(std::slice::from_ref(&parse)).diagnostics
}

/// Every code `src` reports, errors and warnings alike, in order.
fn codes(src: &str) -> Vec<&'static str> {
    reported(src).iter().map(|d| d.code.name()).collect()
}

#[track_caller]
fn only(src: &str, code: &str) {
    assert_eq!(codes(src), vec![code], "{src}");
}

#[track_caller]
fn has(src: &str, code: &str) {
    let got = codes(src);
    assert!(got.contains(&code), "want {code} among {got:?}\n{src}");
}

#[track_caller]
fn has_not(src: &str, code: &str) {
    let got = codes(src);
    assert!(!got.contains(&code), "want no {code} among {got:?}\n{src}");
}

const OVER: &str = "scene Over {\n  loop { yield }\n}\n";

// ---- what a default's call must not end -------------------------------------

/// A field's default may be a whole proc call (03 ▸ Where a proc may be
/// called, Revision 92), and it runs at each spawn that leaves the field
/// out, not in the owner's script: it must not end the owner item's walk,
/// or every diagnostic after the field would go quiet.
#[test]
fn an_actor_field_default_calling_a_proc_that_never_returns_leaves_the_script_live() {
    has(
        &format!(
            "var g: u8 = 0\nproc fail() -> u8 {{\n  goto Over\n}}\nactor Ball 8x8 {{\n  hp: u8 = fail()\n  guard g > 0 else {{\n  }}\n}}\nscene Main {{\n  spawn Ball\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
        ),
        "D-ELSE-MUST-LEAVE",
    );
}

/// A parameter's default runs only where a call leaves it out, so a
/// callable with such a default may still return: a caller that falls off
/// behind a call that binds the parameter is refused, not excused.
#[test]
fn a_parameter_default_calling_a_fn_that_never_returns_leaves_the_callable_able_to_return() {
    only(
        &format!(
            "fn never() -> u8 {{\n  while true max 8 {{\n  }}\n}}\nproc p(n: u8 = never()) -> u8 {{\n  return n\n}}\nproc caller() -> u8 {{\n  let x = p(3)\n}}\nscene Main {{\n  let x = caller()\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
        ),
        "D-NO-RETURN",
    );
}

// ---- what a call that may return must not end --------------------------------

/// A callee that falls off its end (so its caller's path goes on) keeps
/// the caller's script live: a guard after the call is still judged.
#[test]
fn a_call_of_a_callee_that_may_fall_off_keeps_a_scene_script_live() {
    only(
        &format!(
            "var n: u8 = 0\nproc maybe(c: bool) {{\n  if c {{\n    goto Over\n  }}\n}}\nscene Main {{\n  maybe(false)\n  guard n > 0 else {{\n  }}\n  n = 1\n}}\n{OVER}start Main\n"
        ),
        "D-ELSE-MUST-LEAVE",
    );
}

/// One match arm's whole expression ending does not end the match: the
/// callable falls off through the other arm and is refused.
#[test]
fn a_match_arm_calling_a_proc_that_never_returns_ends_that_arm_only() {
    only(
        &format!(
            "enum Mood {{ idle, walk }}\nvar n: u8 = 0\nproc fail() {{\n  goto Over\n}}\nproc f(m: Mood) -> u8 {{\n  match m {{\n    .idle => fail()\n    .walk => {{\n    }}\n  }}\n}}\nscene Main {{\n  let x = f(.idle)\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
        ),
        "D-NO-RETURN",
    );
}

/// A handler is its own trail: a call in it that never returns ends the
/// handler's path, not the owner's script walk after it.
#[test]
fn a_handler_calling_a_proc_that_never_returns_leaves_the_owners_script_live() {
    has(
        &format!(
            "var g: u8 = 0\nproc fail() {{\n  goto Over\n}}\nactor Ball 8x8 {{\n  on press a {{\n    fail()\n  }}\n  guard g > 0 else {{\n  }}\n}}\nscene Main {{\n  spawn Ball\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
        ),
        "D-ELSE-MUST-LEAVE",
    );
}

// ---- what no warning names ---------------------------------------------------

/// W-UNREACHABLE names the statements after a `goto`, not those after a
/// call that never returns (08 Revision 1260), and code after the call
/// draws no error either: the walk has ended the path there.
#[test]
fn no_dead_code_warning_names_the_statements_after_a_call_that_never_returns() {
    let after_call = format!(
        "var n: u8 = 0\nproc fail() {{\n  goto Over\n}}\nscene Main {{\n  fail()\n  n = 1\n}}\n{OVER}start Main\n"
    );
    let after_goto =
        format!("var n: u8 = 0\nscene Main {{\n  goto Over\n  n = 1\n}}\n{OVER}start Main\n");
    assert_eq!(
        codes(&after_call),
        Vec::<&'static str>::new(),
        "{after_call}"
    );
    has_not(&after_call, "W-UNREACHABLE");
    has(&after_goto, "W-UNREACHABLE");
}

// ---- scale -------------------------------------------------------------------

/// `n` procs, each `goto`ing and called once from a scene: as many
/// callables as the chain test's, each its own DFS start, so the
/// callees-first order and the `cannot_return` set stay linear in width.
fn wide_of_calls_that_never_return(n: usize) -> String {
    let mut s = String::from("scene Main {\n");
    for i in 0..n {
        s.push_str(&format!("  p{i}()\n"));
    }
    s.push_str("  loop { yield }\n}\n");
    for i in 0..n {
        s.push_str(&format!("proc p{i}() {{\n  goto Over\n}}\n"));
    }
    s.push_str(OVER);
    s.push_str("start Main\n");
    s
}

#[test]
fn a_wide_program_of_calls_that_never_return_leaves_no_error() {
    let src = wide_of_calls_that_never_return(1000);
    assert_eq!(codes(&src), Vec::<&'static str>::new());
}
