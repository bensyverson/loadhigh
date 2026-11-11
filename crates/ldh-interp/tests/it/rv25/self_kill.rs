//! A trail whose own slot is killed stops: at its own `kill self`
//! (rulings ▸ Forty-ninth round 8), and, provisionally, when an `emit`
//! whose handler killed it returns (question 320, option (b); review rv25
//! S1). Its `finally` bodies run there, innermost first (Forty-eighth
//! round 11).

use ldh_ir::Button::A;

use super::{records, var};

/// The emitter's own `on boom` kills it: the emitter stops when `emit`
/// returns, so `after = 1` never runs, and its race's `finally` runs then.
#[test]
fn an_emitter_whose_slot_its_emit_killed_stops_with_its_finally() {
    let src = "var after: u8 = 0
var fin: u8 = 0
actor E 8x8 {
  on press a {
    race {
      emit boom
      after = 1
      wait 5
    } with {
      wait 9
    } finally {
      fin = after + 1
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
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    assert_eq!(var(&r, "fin"), [0, 1, 1]);
}

/// Another owner's handler kills the emitter by reference: the same.
#[test]
fn an_emitter_killed_by_another_owners_handler_stops() {
    let src = "var after: u8 = 0
pool es: E[1]
actor E 8x8 {
  on press a {
    emit boom
    after = 1
  }
  loop { yield }
}
scene S {
  on boom {
    for e in es {
      kill e
    }
  }
  spawn E in es
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// An emitter whose `emit` killed another actor goes on.
#[test]
fn an_emitter_that_kills_another_actor_goes_on() {
    let src = "var after: u8 = 0
actor V 8x8 {
  on boom {
    kill
  }
  loop { yield }
}
scene S {
  on press a {
    emit boom
    after = 1
  }
  spawn V
  loop { yield }
}
start S
";
    let r = records(src, 3, &[(1, &[A])]);
    assert_eq!(var(&r, "after"), [0, 1, 1]);
}

/// Forty-ninth round 8, as built before this change: a trail stops at its
/// own `kill self`, its `finally` running there.
#[test]
fn a_trail_stops_at_its_own_kill_self_with_its_finally() {
    let src = "var after: u8 = 0
var fin: u8 = 0
actor E 8x8 {
  race {
    yield
    kill self
    after = 1
    wait 5
  } with {
    wait 9
  } finally {
    fin = after + 1
  }
}
scene S {
  spawn E
  loop { yield }
}
start S
";
    let r = records(src, 4, &[]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
    assert_eq!(var(&r, "fin"), [0, 0, 1, 1]);
}
