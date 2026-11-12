//! A trail whose slot is killed mid-statement by other code the statement
//! ran stops at the end of that statement, its `finally` bodies running
//! there (04 ▸ 3; rulings ▸ Fifty-first round 5, question 366 (a), one rule
//! with question 320's `emit`). One probe per way other code runs inside a
//! statement and can kill the slot: a spawned actor's field default (by a
//! `kill` through a pool, by an `emit` whose handler kills, by a nested
//! spawn), reached from a trail's statement, a proc's body, a proc on a
//! right-hand side, a race branch, a `finally` run at the race's normal
//! end and an entered handler. Review rv28's S3 is the first.

use ldh_interp::RunError;
use ldh_ir::Button::{self, A};
use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run, run_refused_all};

/// `E`, the one actor of pool `es`, runs `BODY` when A is pressed (tick 1),
/// and `PING` on `ping`. Spawning `K` kills it through the pool in `K`'s
/// field default;
/// spawning `L` emits `boom` from its default, whose scene handler kills
/// it; spawning `M` spawns `K` from its default. `mk()` spawns `K`, then
/// sets `g` to 9.
const PROGRAM: &str = "game T { target: dmg, edition: 1 }
var after: u8 = 0
var fin: u8 = 0
var g: u8 = 5
var v: u8 = 0
var other: u8 = 0
var seen: u8 = 0
pool es: E[1]
proc doom() -> u8 {
  for e in es {
    kill e
  }
  return 1
}
proc shout() -> u8 {
  emit boom
  return 1
}
proc mk() -> u8 {
  spawn K
  g = 9
  return 1
}
actor K 8x8 {
  x: u8 = doom()
  loop { yield }
}
actor L 8x8 {
  x: u8 = shout()
  loop { yield }
}
actor M 8x8 {
  x: u8 = mk()
  loop { yield }
}
actor E 8x8 {
  on press a {
    BODY
  }
  on ping {
    PING
  }
  loop { yield }
}
scene S {
  on boom {
    for e in es {
      kill e
    }
  }
  on press b {
    emit ping
    seen = 1
  }
  spawn E in es
  loop { yield }
}
start S
";

fn program(body: &str, ping: &str) -> String {
    PROGRAM.replace("BODY", body).replace("PING", ping)
}

fn outcome(src: &str, keys: &[(u32, &[Button])]) -> Result<Vec<TraceRecord>, RunError> {
    run(&parse_clean("t.ldh", src), &input(3, keys))
}

/// The run of `E`'s `on press a` running `body`, pressed in tick 1.
fn pressed(body: &str) -> Vec<TraceRecord> {
    outcome(&program(body, "yield"), &[(1, &[A])]).unwrap_or_else(|e| panic!("{body}: {e:?}"))
}

fn var(records: &[TraceRecord], name: &str) -> Vec<i64> {
    records.iter().map(|r| r.vars[name]).collect()
}

/// Review rv28's S3: a spawned actor's field default calls a proc that
/// kills the spawner through a pool. The spawn completes and the trail
/// stops there, its race's `finally` running, the other branch never
/// started.
#[test]
fn a_spawn_whose_default_kills_the_spawner_stops_it_with_its_finally() {
    let r = pressed(
        "race {
      spawn K
      after = 1
      wait 5
    } with {
      other = 1
      wait 9
    } finally {
      fin = after + 1
    }",
    );
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    assert_eq!(var(&r, "other"), [0, 0, 0]);
    assert_eq!(var(&r, "fin"), [0, 1, 1]);
}

/// The default's proc `emit`s, and the handler it enters kills the
/// spawner.
#[test]
fn a_spawn_whose_default_emits_a_killing_event_stops_the_spawner() {
    let r = pressed("spawn L\n    after = 1");
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// The default spawns again, and that actor's default kills the spawner.
#[test]
fn a_spawn_whose_default_spawns_a_killer_stops_the_spawner() {
    let r = pressed("spawn M\n    after = 1");
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// A proc called as a statement spawns the killer: the proc's body stops
/// at its spawn, as at its own `kill`, and so does its caller.
#[test]
fn a_proc_statement_whose_spawn_kills_its_caller_stops_both() {
    let r = pressed("mk()\n    after = 1");
    assert_eq!(var(&r, "g"), [5, 5, 5]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// The same proc on a right-hand side: the assignment is not made, as when
/// such a proc stops its caller by `kill` (question 352).
#[test]
fn a_proc_on_a_right_hand_side_whose_spawn_kills_its_caller_is_not_assigned() {
    for stmt in ["v = mk()", "let w = mk()\n    v = w"] {
        let r = pressed(&format!("{stmt}\n    after = 1"));
        assert_eq!(var(&r, "v"), [0, 0, 0], "{stmt}");
        assert_eq!(var(&r, "g"), [5, 5, 5], "{stmt}");
        assert_eq!(var(&r, "after"), [0, 0, 0], "{stmt}");
    }
}

/// A race branch's spawn kills the slot after the other branch has
/// started: the race stops and its `finally` runs in the same tick.
#[test]
fn a_race_branch_whose_spawn_kills_its_slot_stops_the_race() {
    let r = pressed(
        "race {
      yield
      other = 1
      wait 9
    } with {
      yield
      spawn K
      after = 1
      wait 5
    } finally {
      fin = other + after + 1
    }",
    );
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    assert_eq!(var(&r, "fin"), [0, 0, 2]);
}

/// An entered handler's spawn kills its own slot: the handler stops, and
/// the scene that emitted goes on.
#[test]
fn an_entered_handler_whose_spawn_kills_its_slot_stops() {
    let src = program("yield", "spawn K\n    after = 1");
    let r = outcome(&src, &[(1, &[Button::B])]).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "after"), [0, 0, 0]);
    assert_eq!(var(&r, "seen"), [0, 1, 1]);
}

/// A `finally` run as its race's normal end calls a proc whose spawn kills
/// the slot (refused, D-FINALLY-EFFECT): the `finally` stops there and the
/// trail with it.
#[test]
fn a_finally_at_its_races_end_whose_spawn_kills_its_slot_stops() {
    let src = program(
        "race {
      yield
    } with {
      wait 9
    } finally {
      fin = 1
      mk()
      fin = 2
    }
    after = 1",
        "yield",
    );
    let r = run_refused_all(
        &parse_clean("t.ldh", &src),
        &input(4, &[(1, &[A])]),
        "D-FINALLY-EFFECT",
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "fin"), [0, 0, 1, 1]);
    assert_eq!(var(&r, "after"), [0, 0, 0, 0]);
}

/// A proc called from the trail `emit`s, and another owner's handler
/// kills the caller: the proc's `emit` stops it and its caller (question
/// 320, built before question 366).
#[test]
fn a_proc_whose_emit_kills_its_caller_stops_the_caller() {
    let r = pressed("v = shout()\n    after = 1");
    assert_eq!(var(&r, "v"), [0, 0, 0]);
    assert_eq!(var(&r, "after"), [0, 0, 0]);
}

/// A slot already killed before the statement goes on: a `finally` run as
/// its slot is freed in phase 5 runs to its end (review rv27 F1's rule,
/// kept by question 366's "during which").
#[test]
fn a_finally_of_a_slot_killed_before_it_runs_to_its_end() {
    let src = program(
        "race {
      kill self
    } with {
      wait 9
    } finally {
      fin = 1
      mk()
      fin = 2
    }",
        "yield",
    );
    let r = run_refused_all(
        &parse_clean("t.ldh", &src),
        &input(3, &[(1, &[A])]),
        "D-FINALLY-EFFECT",
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(var(&r, "fin"), [0, 2, 2]);
}
