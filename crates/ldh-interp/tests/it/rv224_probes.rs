//! Review rv224 of 63f81108: the interpreter's side of a call that never
//! returns (question 983 (b)), the tail shape no_return_stop.rs leaves
//! untested. The checker ends the caller's path at the call; the
//! interpreter agrees by running the callee and never coming back (the
//! callee's `goto` moves the scene), while the path that returns first
//! keeps every statement after the call.

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

const CALLER: &str = "var got: u8 = 0\nvar after: u8 = 0\nproc fail() {\n  goto Over\n}\nproc f(c: bool) -> u8 {\n  if c {\n    return 1\n  }\n  fail()\n}\nscene S {\n  got = {CALL}\n  after = 1\n  loop { yield }\n}\nscene Over {\n  loop { yield }\n}\nstart S\n";

/// The returning path runs the caller's statements after the call: the
/// checker keeps them live (the callee may return), and the interpreter
/// reaches them.
#[test]
fn a_returning_path_runs_the_callers_statements_after_the_call() {
    let files = parse_clean(
        "t.ldh",
        &format!("{HEAD}{}", CALLER.replace("{CALL}", "f(true)")),
    );
    let records = run(&files, &input(2, &[])).expect("runs");
    let last = records.last().expect("a record");
    assert_eq!(last.vars["got"], 1);
    assert_eq!(last.vars["after"], 1);
    assert_eq!(last.scene, "S");
}

/// The tail call runs its callee and never comes back: the scene the
/// callee `goto`s is the run's last, and the caller's rest never runs.
#[test]
fn a_tail_call_that_never_returns_leaves_the_callers_rest_unrun() {
    let files = parse_clean(
        "t.ldh",
        &format!("{HEAD}{}", CALLER.replace("{CALL}", "f(false)")),
    );
    let records = run(&files, &input(2, &[])).expect("runs");
    let last = records.last().expect("a record");
    assert_eq!(last.scene, "Over");
    assert_eq!(last.vars["got"], 0);
    assert_eq!(last.vars["after"], 0);
}
