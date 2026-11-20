//! A `fn` or `proc` called in an expression whose body stops its caller's
//! trail (review rv27 F3; question 352): the trail stops there, as it does
//! for the same call as a statement, its `finally` bodies running and the
//! statement left unfinished.

use ldh_interp::RunError;
use ldh_ir::Button::A;

use super::{not_run, records, var};

/// The race's `finally` runs; the assignment and the rest do not.
#[test]
fn a_proc_in_an_expression_whose_emit_kills_the_caller_runs_its_finally() {
    let src = "var after: u8 = 0
var v: u8 = 0
var fin: u8 = 0
proc fire() -> u8 {
  emit boom
  return 1
}
actor E 8x8 {
  on press a {
    race {
      v = fire()
      after = 1
      wait 5
    } with {
      wait 9
    } finally {
      fin = v + 1
    }
  }
  on boom {
    kill
  }
  loop { yield }
}
scene S {
  spawn E
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "v"), [0, 0, 0]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    assert_eq!(var(&r, "fin"), [0, 1, 1]);
}

/// A `goto` in a proc called in an assignment stops the trail; the scene
/// changes at phase 5.
#[test]
fn a_goto_in_a_proc_in_an_assignment_stops_the_trail() {
    let src = "var after: u8 = 0
proc go() -> u8 {
  goto T
  return 1
}
scene S {
  on press a {
    after = go()
    after = 2
  }
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    assert_eq!(r[2].scene, "T");
}

/// The stop passes up through a proc called as a statement whose body
/// called the stopping proc in an expression.
#[test]
fn the_stop_passes_through_an_enclosing_proc_body() {
    let src = "var after: u8 = 0
var inner: u8 = 0
var v: u8 = 0
proc fire() -> u8 {
  emit boom
  return 1
}
proc outer() {
  v = fire()
  inner = 1
}
actor E 8x8 {
  on press a {
    outer()
    after = 1
  }
  on boom {
    kill
  }
  loop { yield }
}
scene S {
  spawn E
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "inner"), [0, 0, 0]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    assert_eq!(var(&r, "v"), [0, 0, 0]);
}

/// Unchecked: a stopping proc in a spawn's argument. The slot is reserved
/// and its defaults set by then, so stopping there would leave it half
/// made; still a typed Unsupported.
#[test]
fn unchecked_a_stopping_proc_in_a_spawn_argument_is_typed() {
    let src = "var after: u8 = 0
proc go() -> u8 {
  goto T
  return 1
}
actor E 8x8 {
  k: u8 = 0
  loop { yield }
}
scene S {
  on press a {
    spawn E(k: go())
    after = 1
  }
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";
    not_run(src, "D-PROC-IN-EXPRESSION");
}

fn is_typed_stop(r: Result<Vec<ldh_ir::TraceRecord>, RunError>) {
    match r {
        Err(RunError::Unsupported(u)) => {
            assert_eq!(u.what, "a call in an expression that stops its trail")
        }
        other => panic!("{:?}", other.map(|r| var(&r, "after"))),
    }
}

/// Unchecked: a stopping proc in a handler's guard, which the `emit`
/// tests inside the emitter's statement. The guard's trail has not
/// started, so the emitter must not be stopped in its place.
#[test]
fn unchecked_a_stopping_proc_in_a_guard_is_typed() {
    let src = "var after: u8 = 0
proc go() -> bool {
  goto T
  return true
}
scene S {
  on boom when go() {
    after = 1
  }
  on press a {
    emit boom
    after = 2
  }
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";
    not_run(src, "D-PROC-IN-EXPRESSION");
}

/// Unchecked: a stopping proc in a race branch's `wait until`, reached
/// when the wait is tested again on a later tick, while the race frame is
/// off the trail. (At the statement itself, the first tick, the trail
/// stops as at a statement's call.)
#[test]
fn unchecked_a_stopping_proc_in_a_branchs_wait_until_is_typed() {
    let src = "var after: u8 = 0
proc go() -> bool {
  goto T
  return true
}
scene S {
  race {
    wait until ticks > 1 && go()
  } with {
    wait 5
  } finally {
    after = 1
  }
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";
    not_run(src, "D-PROC-IN-EXPRESSION");
}

/// A field default runs outside any trail, so a proc in it that would stop
/// a trail has none to stop: D-DEFAULT-NEEDS-TRAIL since question 952 (a)
/// (it ran checked clean before). Behind the checker, a tree whose verdict
/// is forced still meets the interpreter's typed Unsupported
/// (lifecycle.rs ▸ start_fields, outside_trail), never the spawner's trail
/// stopped in its place: the guard stays, as defense in depth.
#[test]
fn a_stopping_proc_in_a_spawned_actors_default_is_refused_and_typed() {
    let src = "var after: u8 = 0
proc go() -> u8 {
  goto T
  return 1
}
actor E 8x8 {
  k: u8 = go()
  loop { yield }
}
scene S {
  on press a {
    spawn E
    after = 1
  }
  loop { yield }
}
scene T {
  loop { yield }
}
start S
";
    not_run(src, "D-DEFAULT-NEEDS-TRAIL");
    let files = crate::support::parse_clean("t.ldh", &format!("{}{src}", super::HEAD));
    let mut checked = crate::support::check(&files);
    checked.typed.verdict = ldh_ir::ast::Verdict::Accepted;
    is_typed_stop(ldh_interp::trace(
        &checked,
        &crate::support::input(3, &[(1, &[A])]),
    ));
}
