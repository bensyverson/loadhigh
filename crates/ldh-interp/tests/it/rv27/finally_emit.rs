//! An `emit` in a `finally` body (review rv27 F1): a trail stops after an
//! `emit` only when that `emit` killed its own slot (question 320 (b);
//! rulings ▸ Fiftieth round 1). A `finally` run for a slot killed before
//! the `emit` runs to its end (04 ▸ 4).

use ldh_ir::Button::A;

use super::{stopped, var};

/// Two `emit`s in the `finally` of an actor stopped by its own `kill
/// self`: both enter their handlers, and the statement after them runs.
#[test]
fn a_finally_with_two_emits_after_kill_self_runs_whole() {
    let src = "var fin: u8 = 0
var pinged: u8 = 0
actor E 8x8 {
  race {
    yield
    kill self
  } with {
    wait 9
  } finally {
    emit ping
    emit ping
    fin = 1
  }
}
scene S {
  on ping {
    pinged += 1
  }
  spawn E
  loop { yield }
}
start S
";
    let r = stopped(src, 4, &[]);
    assert_eq!(var(&r, "pinged"), [0, 0, 2, 2]);
    assert_eq!(var(&r, "fin"), [0, 0, 1, 1]);
}

/// The `finally` of an already-killed actor whose `emit` kills a different
/// actor goes on past the `emit`.
#[test]
fn a_finally_whose_emit_kills_another_actor_goes_on() {
    let src = "var fin: u8 = 0
var gone: u8 = 0
actor V 8x8 {
  on boom {
    gone = 1
    kill
  }
  loop { yield }
}
actor E 8x8 {
  race {
    yield
    kill self
  } with {
    wait 9
  } finally {
    emit boom
    fin = 1
  }
}
scene S {
  spawn V
  spawn E
  loop { yield }
}
start S
";
    let r = stopped(src, 4, &[]);
    assert_eq!(var(&r, "gone"), [0, 0, 1, 1]);
    assert_eq!(var(&r, "fin"), [0, 0, 1, 1]);
}

/// The scene's own `finally`, run when a branch's `goto` stops its trail:
/// a scene is never killed, so its `emit` stops nothing.
#[test]
fn the_scenes_finally_on_goto_runs_past_its_emit() {
    let src = "var fin: u8 = 0
var pinged: u8 = 0
scene S {
  on ping {
    pinged += 1
  }
  race {
    wait 9
  } with {
    wait 1
    goto T
  } finally {
    emit ping
    fin = 1
  }
}
scene T {
  loop { yield }
}
start S
";
    let r = stopped(src, 3, &[]);
    assert_eq!(var(&r, "pinged"), [0, 1, 1]);
    assert_eq!(var(&r, "fin"), [0, 1, 1]);
}

/// The rule itself inside a `finally`: a live actor's `finally` (its race
/// ended by a branch) whose `emit` enters its own `on boom { kill }` stops
/// when that `emit` returns.
#[test]
fn a_live_actors_finally_whose_emit_kills_it_stops_there() {
    let src = "var fin: u8 = 0
actor E 8x8 {
  on press a {
    race {
      yield
    } with {
      wait 9
    } finally {
      emit boom
      fin = 1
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
    let r = stopped(src, 4, &[(1, &[A])]);
    assert_eq!(var(&r, "fin"), [0, 0, 0, 0]);
}
