//! Control flow out of races and procs, `finally` scopes, and handler
//! guards (04 ▸ 3, 04 ▸ 4).

use ldh_ir::Button::{A, B};

use super::{COUNTER, records, var};

/// A `break` in a race branch leaves the loop around the race; the race
/// is aborted on the way out (04 ▸ 4), so `k += 1` never runs.
#[test]
fn a_break_in_a_race_branch_leaves_the_enclosing_loop() {
    let src = "var n: u8 = 0
var k: u8 = 0
scene S {
  loop {
    race {
      wait 2
      break
    } with {
      wait 5
    }
    k += 1
  }
  loop {
    yield
    n += 1
  }
}
start S
";
    let r = records(src, 6, &[]);
    assert_eq!(var(&r, "k"), [0; 6]);
    assert_eq!(var(&r, "n"), [0, 0, 0, 1, 2, 3]);
}

/// 04 ▸ 4: `finally` runs at abort or normal completion; a `return` that
/// leaves the race from a branch aborts it.
#[test]
fn a_return_in_a_race_branch_runs_the_finally() {
    let src = "var f: u8 = 0
var g: u8 = 0
scene S {
  on press a {
    race {
      wait press b
      return
    } with {
      wait 50
    } finally {
      f += 1
    }
    g += 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 5, &[(1, &[A]), (2, &[]), (3, &[B]), (4, &[])]);
    assert_eq!(var(&r, "f"), [0, 0, 0, 1, 1]);
    assert_eq!(var(&r, "g"), [0; 5]);
}

/// 04 ▸ 3: a `when` guard on another trigger is a level test. With `ok`
/// true, `on press a when ok` enters on the press.
#[test]
fn a_guarded_press_handler_enters_when_its_guard_holds() {
    let src = "var n: u8 = 0
var ok: bool = true
scene S {
  on press a when ok {
    n += 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A]), (2, &[])]);
    assert_eq!(var(&r, "n"), [0, 1, 1]);
}

/// 04 ▸ 3: the guard of `on ping(x) when x > 3` is tested at each entry,
/// so of `emit ping(2)` and `emit ping(5)` only the second enters.
#[test]
fn an_emit_tests_the_handlers_guard() {
    let src = "var h: u8 = 0
scene S {
  on ping(x) when x > 3 {
    h += 1
  }
  on press b {
    emit ping(2)
    emit ping(5)
  }
  loop { yield }
}
start S
event ping(x: u8)
";
    let r = records(src, 3, &[(1, &[B]), (2, &[])]);
    assert_eq!(var(&r, "h"), [0, 1, 1]);
}

/// 03 ▸ Callables: a top-level `proc` runs in its caller's owner, so a
/// bare `kill` in it kills the caller's actor, which then runs nothing
/// more (04 ▸ 3).
#[test]
fn a_kill_in_a_proc_kills_the_callers_actor() {
    let src = format!(
        "{COUNTER}proc die() {{
  kill
}}
actor Q 8x8 {{
  on press a {{
    die()
  }}
  loop {{ yield }}
}}
scene S {{
  spawn Q
  loop {{ yield }}
}}
start S
"
    );
    let r = records(&src, 4, &[(2, &[A]), (3, &[])]);
    assert!(r[1].actors.iter().any(|a| a.kind == "Q"));
    assert!(!r[2].actors.iter().any(|a| a.kind == "Q"));
}

/// A `goto` in a `proc` stops the caller's trail at once (the statement
/// after the call never runs) and changes the scene in phase 5.
#[test]
fn a_goto_in_a_proc_stops_the_callers_trail() {
    let src = "var k: u8 = 0
var t: u8 = 0
proc leave() {
  goto T
}
scene S {
  leave()
  k = 1
  loop { yield }
}
scene T {
  t = 1
  loop { yield }
}
start S
";
    let r = records(src, 2, &[]);
    assert_eq!((var(&r, "k"), var(&r, "t")), (vec![0, 0], vec![0, 1]));
}

/// 04 ▸ 4: an aborted statement's `finally` runs; a nested race's
/// `finally` inside the losing branch can read that branch's locals.
#[test]
fn a_lost_branchs_nested_finally_sees_its_locals() {
    let src = "var f: u8 = 0
scene S {
  race {
    let q: u8 = 7
    race {
      wait 50
    } with {
      wait 60
    } finally {
      f = q
    }
  } with {
    wait 3
  }
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 5, &[]), "f"), [0, 0, 0, 7, 7]);
}

/// The same when phase 5 aborts the trails of a killed actor.
#[test]
fn a_killed_actors_nested_finally_sees_its_locals() {
    let src = "var f: u8 = 0
actor K 8x8 {
  on press a { kill }
  race {
    let q: u8 = 7
    race {
      wait 50
    } with {
      wait 60
    } finally {
      f = q
    }
  } with {
    wait 70
  }
}
scene S {
  spawn K
  loop { yield }
}
start S
";
    assert_eq!(
        var(&records(src, 4, &[(2, &[A]), (3, &[])]), "f"),
        [0, 0, 7, 7]
    );
}

/// A `break` in a branch runs the race's `finally` before the loop is
/// left: `g = f` after the loop reads 1.
#[test]
fn a_break_in_a_race_branch_runs_the_finally_first() {
    let src = "var f: u8 = 0
var g: u8 = 0
scene S {
  loop {
    race {
      wait 2
      break
    } with {
      wait 5
    } finally {
      f += 1
    }
  }
  g = f
  loop { yield }
}
start S
";
    let r = records(src, 4, &[]);
    assert_eq!(
        (var(&r, "f"), var(&r, "g")),
        (vec![0, 0, 1, 1], vec![0, 0, 1, 1])
    );
}

/// A `continue` in a branch aborts the race (its `finally` runs) and goes
/// on with the loop's next iteration, skipping the rest of the body.
#[test]
fn a_continue_in_a_race_branch_starts_the_next_iteration() {
    let src = "var f: u8 = 0
var k: u8 = 0
scene S {
  repeat 2 {
    race {
      wait 2
      continue
    } with {
      wait 5
    } finally {
      f += 1
    }
    k += 1
  }
  loop { yield }
}
start S
";
    let r = records(src, 6, &[]);
    assert_eq!(var(&r, "f"), [0, 0, 1, 1, 2, 2]);
    assert_eq!(var(&r, "k"), [0; 6]);
}

/// A nested race's `finally` in a branch that stops its trail with `goto`
/// runs at that statement with the branch's locals (rulings ▸ Forty-eighth
/// round 11).
#[test]
fn a_goto_in_a_branch_runs_its_nested_finally_with_its_locals() {
    let src = "var f: u8 = 0
scene S {
  race {
    let q: u8 = 7
    race {
      wait 2
      goto T
    } with {
      wait 60
    } finally {
      f = q
    }
  } with {
    wait 70
  }
}
scene T {
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 4, &[]), "f"), [0, 0, 7, 7]);
}
