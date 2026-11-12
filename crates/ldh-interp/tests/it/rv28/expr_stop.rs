//! `Fault::Stopped` (question 352; 04 ▸ 3, "a proc called in an expression
//! … stops that trail at the statement, the assignment not made") in the
//! positions the checker accepts a proc call in (a statement, or a whole
//! right-hand side), and the constructs between the call and the trail
//! that must neither swallow the stop nor make a stop of their own.

use ldh_ir::Button::A;

use super::{records, var};

/// The actor whose `on press a` handler runs `stmt` (which may call
/// `fire`, `die` or `go`), then `after = 1`; `on boom` kills it. `g` starts
/// at 5; the scene copies `arr[1]` into `a1` every tick.
fn press_program(stmt: &str) -> String {
    format!(
        "var after: u8 = 0
var g: u8 = 5
var v: u8 = 0
var a1: u8 = 0
var k: u8 = 1
var arr: u8[3]
proc fire() -> u8 {{
  emit boom
  return 1
}}
proc die() -> u8 {{
  kill
  return 1
}}
proc go() -> u8 {{
  goto U
  return 1
}}
proc outer() -> u8 {{
  v = fire()
  g = 9
  return 2
}}
actor E 8x8 {{
  on press a {{
    {stmt}
    after = 1
  }}
  on boom {{
    kill
  }}
  loop {{ yield }}
}}
scene S {{
  spawn E
  loop {{
    a1 = arr[1]
    yield
  }}
}}
scene U {{
  loop {{ yield }}
}}
start S
"
    )
}

/// The trail stopped at the statement: nothing after it ran, in the tick
/// of the press or later, and `g` and `arr[1]` are as they started.
fn stopped_at_the_statement(stmt: &str) {
    let r = records(&press_program(stmt), 4, &[(1, &[A])]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0], "{stmt}");
    assert_eq!(var(&r, "g"), [5, 5, 5, 5], "{stmt}");
    assert_eq!(var(&r, "a1"), [0, 0, 0, 0], "{stmt}");
}

#[test]
fn a_compound_assignment_whose_proc_stops_is_not_made() {
    stopped_at_the_statement("g += fire()");
    stopped_at_the_statement("g -= die()");
}

#[test]
fn an_indexed_assignment_whose_proc_stops_is_not_made() {
    stopped_at_the_statement("arr[k] = fire()");
    stopped_at_the_statement("arr[k] += die()");
}

#[test]
fn a_local_whose_initializer_stops_is_never_bound() {
    stopped_at_the_statement("var w: u8 = fire()\n    g = w");
    stopped_at_the_statement("let w = die()\n    g = w");
}

/// `outer`'s `v = fire()` stops it in its body, so `g = 9` there never
/// runs, and the caller's `v = outer()` is not made either.
#[test]
fn a_stop_two_expression_calls_deep_stops_the_trail() {
    stopped_at_the_statement("v = outer()");
}

/// Unchecked (`return fire()` is D-PROC-IN-EXPRESSION): a proc called in
/// an expression whose `return`'s value stops the trail; the stop passes
/// through the `return`, and nothing after the call runs.
#[test]
fn unchecked_a_return_of_a_stopping_proc_stops_the_trail() {
    let src = press_program("v = ret()").replace(
        "actor E 8x8",
        "proc ret() -> u8 {\n  return fire()\n}\nactor E 8x8",
    );
    let files = crate::support::parse_clean("t.ldh", &format!("{}{src}", super::HEAD));
    let r = crate::support::run_refused(
        &files,
        &crate::support::input(4, &[(1, &[A])]),
        "D-PROC-IN-EXPRESSION",
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
    assert_eq!(var(&r, "v"), [0, 0, 0, 0]);
}

/// A `goto` in a proc called in a handler entered by an `emit` stops only
/// that handler's trail: the emitter, whose slot is not killed, goes on
/// past its `emit` (04 ▸ 3: the issuing trail stops).
#[test]
fn a_stop_in_an_entered_handler_does_not_stop_the_emitter() {
    let src = "var after: u8 = 0
var v: u8 = 0
var h: u8 = 0
proc go() -> u8 {
  goto U
  return 1
}
scene S {
  on press a {
    emit ping
    after = 1
  }
  on ping {
    v = go()
    h = 1
  }
  loop { yield }
}
scene U {
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "after"), [0, 1, 1]);
    assert_eq!(var(&r, "h"), [0, 0, 0]);
    assert_eq!(var(&r, "v"), [0, 0, 0]);
    assert_eq!(r[2].scene, "U");
}

/// The actor whose main script ends a race by `break` in tick 2, its
/// `finally` running `stmt` (after `fin = 1`), then `fin = 2`; after the
/// loop, `after = 1`. `ldh check` accepts a `finally` that calls a proc
/// which kills or leaves (D-FINALLY-EFFECT names only a direct `goto`,
/// `emit`, `spawn` or `kill`).
fn finally_program(stmt: &str) -> String {
    format!(
        "var after: u8 = 0
var fin: u8 = 0
var v: u8 = 0
proc die() -> u8 {{
  kill
  return 1
}}
proc die2() {{
  kill
}}
proc go() -> u8 {{
  goto U
  return 1
}}
proc fire() -> u8 {{
  emit boom
  return 1
}}
actor E 8x8 {{
  on boom {{
    kill
  }}
  loop {{
    race {{
      wait 1
      break
    }} with {{
      wait 9
    }} finally {{
      fin = 1
      {stmt}
      fin = 2
    }}
  }}
  after = 1
  loop {{ yield }}
}}
scene S {{
  spawn E
  loop {{ yield }}
}}
scene U {{
  loop {{ yield }}
}}
start S
"
    )
}

/// 04 ▸ 3: "A trail stops at its own `kill self`", and a proc whose body
/// stops its caller's trail by a bare `kill` or a `goto` "stops that trail
/// at the statement" (question 352), wherever the call is. A `finally` run
/// as its race is aborted by `break` is that trail's code (04 ▸ 4: it runs
/// "before the aborting code continues"), so the trail must stop: the
/// killed actor must not go on to `after = 1`. Today `run_finally`'s own
/// `run` takes the stop as the end of the `finally` body, and the `break`
/// goes on (race.rs ▸ race_turn, `RaceTurn::Exit`).
#[test]
#[ignore = "rv28 F1: a kill or goto in a proc called from a finally run at a break is absorbed; the dead trail goes on past the loop"]
fn a_finally_that_kills_its_trail_through_a_proc_stops_the_trail() {
    let got: Vec<_> = ["v = die()", "die2()", "v = fire()"]
        .into_iter()
        .map(|stmt| {
            let r = records(&finally_program(stmt), 4, &[]);
            (stmt, var(&r, "fin"), var(&r, "after"))
        })
        .collect();
    for (stmt, fin, after) in &got {
        assert!(
            *fin == [0, 0, 1, 1] && *after == [0, 0, 0, 0],
            "{got:?} ({stmt})"
        );
    }
}

#[test]
#[ignore = "rv28 F1: a goto in a proc called in an expression in a finally run at a break is absorbed; the trail goes on"]
fn a_finally_whose_proc_goes_to_a_scene_stops_the_trail() {
    let r = records(&finally_program("v = go()"), 4, &[]);
    assert_eq!(var(&r, "fin"), [0, 0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
    assert_eq!(r[3].scene, "U");
}

/// The same `finally` reached by the trail's own `kill` in the branch (no
/// `break`): the trail is stopping already, so the `finally` ends at the
/// proc's `kill`, and nothing after the loop runs. Sound today.
#[test]
fn a_finally_run_at_a_stop_ends_at_its_procs_kill() {
    let src = finally_program("v = die()")
        .replace("      wait 1\n      break", "      wait 1\n      kill");
    let r = records(&src, 4, &[]);
    assert_eq!(var(&r, "fin"), [0, 0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
}

/// `kill e` with `e` the caller itself, through a proc called in an
/// expression: the caller's trail stops, as at a bare `kill`.
#[test]
fn a_kill_of_self_by_reference_in_an_expression_proc_stops_the_trail() {
    let src = "var after: u8 = 0
var v: u8 = 0
proc zap(e: E) -> u8 {
  kill e
  return 1
}
actor E 8x8 {
  on press a {
    v = zap(self)
    after = 1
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
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    assert_eq!(var(&r, "v"), [0, 0, 0]);
    assert!(r[2].actors.is_empty(), "{:?}", r[2].actors);
}

/// A kill of another actor through a proc in an expression is no stop:
/// the assignment is made and the trail goes on.
#[test]
fn a_kill_of_another_actor_in_an_expression_proc_is_no_stop() {
    let src = "var after: u8 = 0
var v: u8 = 0
proc zap(e: F) -> u8 {
  kill e
  return 3
}
actor F 8x8 {
  loop { yield }
}
pool fs: F[1]
actor E 8x8 {
  on press a {
    for f in fs {
      v = zap(f)
    }
    after = 1
  }
  loop { yield }
}
scene S {
  spawn F in fs
  spawn E
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "after"), [0, 1, 1]);
    assert_eq!(var(&r, "v"), [0, 3, 3]);
}
