//! rv28 F1: a `finally` whose proc stops its trail (a bare `kill`, or an
//! `emit` whose handler kills the slot) while its race is left by `break`,
//! `continue` or `return`, or while a losing branch is aborted. 04 ▸ 3: "A
//! slot killed this tick stops running for the rest of the tick", and a
//! proc that stops its caller "stops that trail at the statement" (question
//! 352). The stop wins over the pending exit, and every enclosing `finally`
//! still runs on the way out, innermost first, each once. `ord` records the
//! order: each `finally` appends its digit (`ord = ord * 10 + d`), and a
//! 9 marks code that must not run.

use ldh_ir::Button::A;

use super::{records, stopped, var};

/// Globals and procs every program here shares: `die` kills its caller's
/// actor through a proc, `fire` does it through an `emit`'s handler.
const PRELUDE: &str = "var after: u8 = 0
var n: u8 = 0
var ord: u32 = 0
var v: u8 = 0
proc die() {
  kill
}
proc fire() -> u8 {
  emit boom
  return 1
}
";

/// `PRELUDE`, then actor `E` with `body` as its main script (and a handler
/// for `boom` that kills it), spawned by scene `S`.
fn program(body: &str) -> String {
    format!(
        "{PRELUDE}actor E 8x8 {{
  on boom {{
    kill
  }}
{body}
}}
scene S {{
  spawn E
  loop {{ yield }}
}}
start S
"
    )
}

/// The inner race's `finally` kills the trail through a proc as `break`
/// leaves it; the outer race's `finally` runs once, after the inner one,
/// and neither the rest of the inner `finally` nor anything after the
/// loops runs.
#[test]
fn nested_races_run_each_outer_finally_once_after_an_inner_finallys_kill() {
    let body = "  loop {
    race {
      loop {
        race {
          wait 1
          break
        } with {
          wait 9
        } finally {
          ord = ord * 10 + 1
          die()
          ord = ord * 10 + 9
        }
      }
      ord = ord * 10 + 9
      wait 5
    } with {
      wait 9
    } finally {
      ord = ord * 10 + 2
    }
  }
  after = 1
  loop { yield }";
    let r = stopped(&program(body), 4, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 12, 12]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
    assert!(r[3].actors.is_empty(), "{:?}", r[3].actors);
}

/// `continue` leaves the race; its `finally` kills the trail through an
/// `emit`'s handler, so the loop does not go round again.
#[test]
fn a_finally_at_continue_whose_emit_kills_stops_the_loop() {
    let body = "  loop {
    n += 1
    race {
      wait 1
      continue
    } with {
      wait 9
    } finally {
      ord = ord * 10 + 1
      v = fire()
      ord = ord * 10 + 9
    }
  }
  after = 1
  loop { yield }";
    let r = stopped(&program(body), 4, &[]);
    assert_eq!(var(&r, "n"), [0, 1, 1, 1]);
    assert_eq!(var(&r, "ord"), [0, 0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
}

/// The same with `par`, which a branch's `break` also leaves.
#[test]
fn a_par_left_by_break_whose_finally_kills_stops_the_trail() {
    let body = "  loop {
    par {
      wait 1
      break
    } with {
      wait 9
    } finally {
      ord = ord * 10 + 1
      die()
      ord = ord * 10 + 9
    }
  }
  after = 1
  loop { yield }";
    let r = stopped(&program(body), 4, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
}

/// A losing branch's inner `finally` kills the trail as the winner's
/// `break` aborts it: the trail stops, and the race's own `finally` runs
/// once, after the loser's.
#[test]
fn a_losers_finally_that_kills_at_a_break_stops_the_trail() {
    let body = "  loop {
    race {
      wait 1
      break
    } with {
      race {
        wait 9
      } with {
        wait 9
      } finally {
        ord = ord * 10 + 1
        die()
        ord = ord * 10 + 9
      }
    } finally {
      ord = ord * 10 + 2
    }
  }
  after = 1
  loop { yield }";
    let r = stopped(&program(body), 4, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 12, 12]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
}

/// A loser's `finally` that kills as the winner completes (no exit): the
/// race's own `finally` runs once, and the trail stops instead of going on
/// past the race.
#[test]
fn a_losers_finally_that_kills_as_the_race_ends_stops_the_trail() {
    let body = "  race {
    wait 1
  } with {
    race {
      wait 9
    } with {
      wait 9
    } finally {
      ord = ord * 10 + 1
      die()
    }
  } finally {
    ord = ord * 10 + 2
  }
  after = 1
  loop { yield }";
    let r = stopped(&program(body), 4, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 12, 12]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
}

/// In a handler: the handler's trail stops at its `finally`'s kill.
#[test]
fn a_handlers_finally_at_break_that_kills_stops_the_handler() {
    let src = format!(
        "{PRELUDE}actor E 8x8 {{
  on press a {{
    loop {{
      race {{
        wait 1
        break
      }} with {{
        wait 9
      }} finally {{
        ord = ord * 10 + 1
        die()
        ord = ord * 10 + 9
      }}
    }}
    after = 1
  }}
  loop {{ yield }}
}}
scene S {{
  spawn E
  loop {{ yield }}
}}
start S
"
    );
    let r = stopped(&src, 5, &[(1, &[A])]);
    assert_eq!(var(&r, "ord"), [0, 0, 1, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0, 0]);
}

/// In a proc: a race whose first branch breaks at once, its `finally`
/// killing the trail; the proc's caller stops at the call.
#[test]
fn a_procs_finally_at_break_that_kills_stops_its_caller() {
    let src = format!(
        "{PRELUDE}proc leave() {{
  repeat 2 {{
    race {{
      break
    }} with {{
      n = 7
    }} finally {{
      ord = ord * 10 + 1
      die()
      ord = ord * 10 + 9
    }}
  }}
  ord = ord * 10 + 9
}}
actor E 8x8 {{
  on press a {{
    leave()
    after = 1
  }}
  loop {{ yield }}
}}
scene S {{
  spawn E
  loop {{ yield }}
}}
start S
"
    );
    let r = stopped(&src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "ord"), [0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// `return` leaves a proc's race; the `finally` kills the caller's actor
/// through a proc, so the caller's assignment is not made.
#[test]
fn a_finally_at_return_that_kills_stops_the_caller() {
    let src = format!(
        "{PRELUDE}proc ret() -> u8 {{
  race {{
    return 3
  }} with {{
    n = 7
  }} finally {{
    ord = ord * 10 + 1
    die()
    ord = ord * 10 + 9
  }}
  return 4
}}
actor E 8x8 {{
  on press a {{
    v = ret()
    after = 1
  }}
  loop {{ yield }}
}}
scene S {{
  spawn E
  loop {{ yield }}
}}
start S
"
    );
    let r = stopped(&src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "ord"), [0, 1, 1]);
    assert_eq!(var(&r, "v"), [0, 0, 0]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// The same `finally` with no stop in it: `break` still leaves the race
/// and the loop, and the trail goes on (the fix must not stop a trail
/// whose `finally` ends normally).
#[test]
fn a_finally_at_break_with_no_stop_lets_the_trail_go_on() {
    let body = "  loop {
    race {
      wait 1
      break
    } with {
      wait 9
    } finally {
      ord = ord * 10 + 1
    }
  }
  after = 1
  loop { yield }";
    let r = records(&program(body), 4, &[]);
    assert_eq!(var(&r, "ord"), [0, 0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 1, 1]);
}
