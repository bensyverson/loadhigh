//! A call that never returns ends the caller's path (rulings ▸
//! Hundred-twenty-fourth round 2, question 983 (b)), as Swift's `Never`:
//! a callable cannot return when every path of it ends in a `goto`, its
//! trail's own `kill`, a loop with no exit, or another such call, closed
//! over the call graph, callees first. Such a call ends the path for
//! D-NO-RETURN and D-ELSE-MUST-LEAVE alike, and an `await` of a task that
//! never ends does too. A call that only may stop excuses nothing.

use ldh_diag::{Diagnostic, Severity};

fn reported(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:#?}\n{src}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

/// The error codes of `src`, in order.
fn errors(src: &str) -> Vec<&'static str> {
    reported(src)
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name())
        .collect()
}

/// No diagnostic of any kind (D-CHECKER-GAP and warnings included), and a
/// program the interpreter may run.
#[track_caller]
fn clean(src: &str) {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:#?}\n{src}", parse.errors());
    let checked = ldh_check::check(std::slice::from_ref(&parse));
    assert!(
        checked.diagnostics.is_empty(),
        "want clean: {:#?}\n{src}",
        checked.diagnostics
    );
    assert!(checked.runnable().is_some(), "no runnable program:\n{src}");
}

#[track_caller]
fn only(src: &str, code: &str) {
    assert_eq!(errors(src), [code], "{src}");
}

const OVER: &str = "scene Over {\n  loop { yield }\n}\n";

// ---- a call that never returns ends the path ---------------------------------

/// A `guard`'s `else` that calls a proc every path of which `goto`s leaves,
/// as a `goto` there does; the narrowing after it holds.
#[test]
fn an_else_ending_in_a_call_that_never_returns_leaves() {
    clean(&format!(
        "var n: u8 = 0\nproc fail() {{\n  goto Over\n}}\nproc f() {{\n  guard n > 0 else {{\n    fail()\n  }}\n  n = 1\n}}\nscene Main {{\n  f()\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
    ));
    clean(&format!(
        "actor Ball 8x8 {{\n  hp: u8 = 1\n}}\nproc fail() {{\n  goto Over\n}}\nproc f(b: Ball?) {{\n  guard let b else {{\n    fail()\n  }}\n  b.hp = 2\n}}\nscene Main {{\n  f(none)\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
    ));
}

/// The trail's own `kill` in the callee, and a callee of a callee, end the
/// path too; callers come before their callees in the source, so the
/// order of the walk is the call graph's, not the file's.
#[test]
fn a_kill_and_a_chain_of_calls_that_never_return_leave() {
    clean(
        "var g: u8 = 0\nactor Ball 8x8 {\n  hp: u8 = 1\n  f()\n  loop { yield }\n}\nproc f() {\n  guard g > 0 else {\n    outer()\n  }\n  g = 1\n}\nproc outer() {\n  inner()\n}\nproc inner() {\n  kill\n}\nscene Main {\n  spawn Ball\n  loop { yield }\n}\nstart Main\n",
    );
}

/// A match arm's whole expression that never returns ends that arm's path.
#[test]
fn a_match_arm_calling_a_proc_that_never_returns_leaves() {
    clean(&format!(
        "enum Mood {{ idle, walk }}\nvar n: u8 = 0\nproc fail() {{\n  goto Over\n}}\nproc f(m: Mood) {{\n  guard n > 0 else {{\n    match m {{\n      .idle => fail()\n      .walk => {{ return }}\n    }}\n  }}\n  n = 1\n}}\nscene Main {{\n  f(.idle)\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
    ));
}

/// D-NO-RETURN: a callable whose last path ends in a never-returning call
/// needs no `return` after it, a task's `await` of a task that never ends
/// included (review rv210 F7).
#[test]
fn a_result_callable_ending_in_a_call_that_never_returns_is_clean() {
    clean(&format!(
        "proc fail() -> u8 {{\n  goto Over\n}}\nproc f(c: bool) -> u8 {{\n  if c {{\n    return 1\n  }}\n  let z = fail()\n}}\nscene Main {{\n  let x = f(true)\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
    ));
    clean(
        "task forever() {\n  loop { wait 1 }\n}\ntask t() -> u8 {\n  par {\n    await forever()\n  } with {\n    wait 1\n  }\n}\nscene Main {\n  let x = await t()\n  loop { yield }\n}\nstart Main\n",
    );
}

/// What follows a never-returning call no path reaches, but an unchecked
/// access there is still reported, as one after a `goto` is (the
/// elaborator judges it, whatever the flow walk reaches).
#[test]
fn an_unchecked_access_after_a_call_that_never_returns_is_still_reported() {
    let src = |stop: &str| {
        format!(
            "actor Ball 8x8 {{\n  hp: u8 = 1\n}}\nproc fail() {{\n  goto Over\n}}\nproc f(b: Ball?) {{\n  {stop}\n  b.hp = 2\n}}\nscene Main {{\n  f(none)\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
        )
    };
    assert_eq!(errors(&src("fail()")), ["D-OPTIONAL-UNCHECKED"]);
    assert_eq!(errors(&src("goto Over")), ["D-OPTIONAL-UNCHECKED"]);
}

// ---- what may stop excuses nothing ------------------------------------------

/// A callable that calls a may-stop helper and then falls off its end is
/// refused: the helper's `goto` is conditional (the job's criterion).
#[test]
fn a_fall_off_behind_a_call_that_may_stop_is_refused() {
    only(
        &format!(
            "proc maybe(c: bool) {{\n  if c {{\n    goto Over\n  }}\n}}\nproc f(c: bool) -> u8 {{\n  maybe(c)\n}}\nscene Main {{\n  let x = f(true)\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
        ),
        "D-NO-RETURN",
    );
    // A callee that may `return` before its `goto` may return.
    only(
        &format!(
            "proc g(c: bool) {{\n  if c {{\n    return\n  }}\n  goto Over\n}}\nproc f(c: bool) -> u8 {{\n  g(c)\n}}\nscene Main {{\n  let x = f(true)\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
        ),
        "D-NO-RETURN",
    );
}

/// A never-returning call on one path ends that path only.
#[test]
fn a_call_that_never_returns_on_one_branch_excuses_no_other() {
    only(
        &format!(
            "proc fail() {{\n  goto Over\n}}\nproc f(c: bool) -> u8 {{\n  if c {{\n    fail()\n  }}\n}}\nscene Main {{\n  let x = f(true)\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
        ),
        "D-NO-RETURN",
    );
    // Inside an expression a call may be skipped: `c && spin()` runs
    // `spin` only where `c` holds.
    only(
        "fn spin() -> bool {\n  while true max 8 {\n  }\n}\nfn f(c: bool) -> u8 {\n  let z = c && spin()\n}\nscene Main {\n  let x = f(true)\n  loop { yield }\n}\nstart Main\n",
        "D-NO-RETURN",
    );
}

/// An `emit` some handler of which kills may stop the trail; it excuses
/// nothing.
#[test]
fn an_emit_whose_handler_may_kill_excuses_nothing() {
    only(
        "actor Hunter 8x8 {\n  hp: u8 = 0\n  on ping {\n    kill\n  }\n  yield\n}\nproc f() -> u8 {\n  emit ping\n}\nscene Main {\n  let x = f()\n  loop { yield }\n}\nstart Main\n",
        "D-NO-RETURN",
    );
}

/// An `else` whose call may stop, but may not, must still leave.
#[test]
fn an_else_ending_in_a_call_that_may_stop_must_leave() {
    let src = format!(
        "var n: u8 = 0\nproc maybe() {{\n  if n > 1 {{\n    goto Over\n  }}\n}}\nproc f() {{\n  guard n > 0 else {{\n    maybe()\n  }}\n  n = 1\n}}\nscene Main {{\n  f()\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
    );
    only(&src, "D-ELSE-MUST-LEAVE");
    // A `race` ends with whichever branch ends first: a branch that never
    // ends does not end it.
    only(
        "task forever() {\n  loop { wait 1 }\n}\ntask t() -> u8 {\n  race {\n    await forever()\n  } with {\n    wait 1\n  }\n}\nscene Main {\n  let x = await t()\n  loop { yield }\n}\nstart Main\n",
        "D-NO-RETURN",
    );
}

// ---- scale --------------------------------------------------------------------

/// `n` procs, each calling the next and the last `goto`ing, declared
/// callers first, and an `else` ending in a call of the first.
fn chain_that_never_returns(n: usize) -> String {
    let mut s = format!(
        "var g: u8 = 0\nproc f() {{\n  guard g > 0 else {{\n    p0()\n  }}\n  g = 1\n}}\nscene Main {{\n  f()\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
    );
    for i in 0..n {
        let next = if i + 1 < n {
            format!("p{}()", i + 1)
        } else {
            "goto Over".to_owned()
        };
        s.push_str(&format!("proc p{i}() {{\n  {next}\n}}\n"));
    }
    s
}

/// A long chain is judged whole, within the stack.
#[test]
fn a_long_chain_of_calls_that_never_return_leaves() {
    clean(&chain_that_never_returns(2000));
}

/// A cycle of calls (D-RECURSION's) is judged once and ends: no member is
/// known not to return, so the `else` calling it must still leave.
#[test]
fn a_cycle_of_calls_is_cut_where_it_closes() {
    let got = errors(&format!(
        "var g: u8 = 0\nproc a() {{\n  if g > 1 {{\n    goto Over\n  }}\n  b()\n}}\nproc b() {{\n  a()\n}}\nproc f() {{\n  guard g > 0 else {{\n    a()\n  }}\n  g = 1\n}}\nscene Main {{\n  f()\n  loop {{ yield }}\n}}\n{OVER}start Main\n"
    ));
    assert!(got.contains(&"D-RECURSION"), "{got:?}");
    assert!(got.contains(&"D-ELSE-MUST-LEAVE"), "{got:?}");
}

fn best(src: &str) -> std::time::Duration {
    let parse = ldh_syntax::check("t.ldh", src);
    (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            let _ = ldh_check::check(std::slice::from_ref(&parse));
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_a_long_chain_of_calls_that_never_return_is_linear() {
    let a = best(&chain_that_never_returns(500)).max(std::time::Duration::from_millis(2));
    let b = best(&chain_that_never_returns(2000));
    eprintln!("small {a:?} large {b:?}");
    assert!(b.as_secs_f64() <= a.as_secs_f64() * 8.0, "{a:?} then {b:?}");
}
