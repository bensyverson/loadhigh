//! `for` over arrays, scene starts, `suspend` in callables (rv25 F4, F5,
//! F6), beyond the probes.

use super::{records, var};

/// F5: a `for` over an array of references visits a freed element too,
/// and it reads as `none` there (04 ▸ 3's skip is `for s in pool`'s).
#[test]
#[ignore = "red probe: no typed AST until the elaborator narrows an optional reference by flow (its defect: flow narrowing is not elaborated); the interpreter runs only the typed AST (leaf 52Pfen)"]
fn a_for_over_references_visits_a_freed_element_as_none() {
    let src = "var visits: u8 = 0
var nones: u8 = 0
pool fs: F[2]
actor F 8x8 {
  loop { yield }
}
scene S {
  list: F?[2]
  list[0] = spawn F in fs
  list[1] = spawn F in fs
  let a = list[0]
  if a != none {
    kill a
  }
  yield
  for t in list {
    visits += 1
    if t == none {
      nones += 1
    }
  }
  loop { yield }
}
start S
";
    let r = records(src, 2, &[]);
    assert_eq!(var(&r, "visits"), [0, 2]);
    assert_eq!(var(&r, "nones"), [0, 1]);
}

/// F6 beyond its probe: the new scene's pools are emptied before its
/// defaults run, so an actor a default spawns (through a proc) is the new
/// scene's, not wiped with the old scene's.
#[test]
fn an_actor_spawned_by_a_scene_default_lives_in_that_scene() {
    let src = "actor H 8x8 {
  loop { yield }
}
proc mk() -> u8 {
  spawn H
  return 1
}
scene S {
  spawn H
  yield
  goto T
}
scene T {
  w: u8 = mk()
  loop { yield }
}
start S
";
    let r = records(src, 3, &[]);
    let counts: Vec<usize> = r.iter().map(|t| t.actors.len()).collect();
    // The trace lists live actors. The goto is phase 5's last step, after
    // this tick's spawns went live, so T's H goes live in tick 2's phase 5
    // (open question 325).
    assert_eq!(counts, [1, 0, 1]);
}

/// The same for the start scene, whose defaults run at power-on.
#[test]
fn an_actor_spawned_by_the_start_scenes_default_lives() {
    let src = "actor H 8x8 {
  loop { yield }
}
proc mk() -> u8 {
  spawn H
  return 1
}
scene S {
  w: u8 = mk()
  loop { yield }
}
start S
";
    let r = records(src, 1, &[]);
    assert_eq!(r[0].actors.len(), 1);
}

/// F4 beyond its probe: a proc's `suspend others` issues as the calling
/// trail, and a `return` out of its body ends the suspension, so P (live
/// from tick 1) is never frozen at its turn.
#[test]
fn a_return_out_of_a_procs_suspend_body_ends_the_suspension() {
    let src = "var n: u8 = 0
actor P 8x8 {
  loop {
    yield
    n += 1
  }
}
proc hold() {
  suspend others {
    return
  }
}
scene S {
  spawn P
  yield
  hold()
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 4, &[]), "n"), [0, 0, 1, 2]);
}

/// F11 beyond its probe: `b.alive` reads false once `b`'s actor is killed
/// (in that tick) and once its slot is freed (later ticks), never a debug
/// check.
#[test]
#[ignore = "red probe: no typed AST until the elaborator narrows an optional reference by flow (its defect: flow narrowing is not elaborated); the interpreter runs only the typed AST (leaf 52Pfen)"]
fn alive_on_a_reference_reads_false_once_killed_and_once_freed() {
    // `if b != none`: a kill of the unnarrowed `b` is refused since rulings ▸
    // Seventy-third round 6; `b` exists there, so the run is the same.
    let src = "var then: u8 = 9
var later: u8 = 9
pool fs: F[2]
actor F 8x8 {
  loop { yield }
}
scene S {
  let b = spawn F in fs
  yield
  if b != none { kill b }
  then = b.alive as u8
  yield
  later = b.alive as u8
  loop { yield }
}
start S
";
    let r = records(src, 3, &[]);
    assert_eq!(var(&r, "then"), [9, 0, 0]);
    assert_eq!(var(&r, "later"), [9, 9, 0]);
}

/// A `for` over a pool still skips a slot killed this tick when it reaches
/// it (04 ▸ 3, kill during iteration).
#[test]
fn a_for_over_a_pool_skips_a_slot_killed_during_the_loop() {
    let src = "var visits: u8 = 0
pool fs: F[3]
actor F 8x8 {
  loop { yield }
}
scene S {
  repeat 3 {
    spawn F in fs
  }
  yield
  for f in fs {
    visits += 1
    for g in fs {
      if g != f {
        kill g
      }
    }
  }
  loop { yield }
}
start S
";
    assert_eq!(var(&records(src, 2, &[]), "visits"), [0, 1]);
}
