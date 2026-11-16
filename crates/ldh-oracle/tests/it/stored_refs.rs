//! Question 710 (a), ruled 2026-11-15 (rulings ▸ Ninety-sixth round 6):
//! a stored reference keeps its slot's address and the generation it saw,
//! and every test of it reads `none` once the slot's generation moved on
//! (patterns.md Errata 61). Each program stores a reference in one kind of
//! place, kills its actor and tests it again, built through gbcli and
//! compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A `var` holding a reference, read after its actor's `kill` by `!= none`,
/// `== none`, a `bool` stored from `!= none`, and `if let` in a `proc`.
const VAR_REF: &str = r#"game VarRef { target: dmg, edition: 1 }
var last: Shot? = none
var live: u8 = 0
var gone: u8 = 0
var lifes: u8 = 0
var hold: bool = false
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
proc look() {
  if last != none { live += 1 }
  if last == none { gone += 1 }
  hold = last != none
  if let s = last { lifes = s.life }
}
scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 { last = first_shot() }
    look()
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_a_var_reference_to_a_killed_actor_reads_none() {
    must_agree("refs710-var", VAR_REF, &ticks(9));
}

/// An actor's own field holding a reference, tested in the kind's code (its
/// own field, base-relative) and through an actor parameter in a `proc`
/// (`rarg`).
const KIND_FIELD_REF: &str = r#"game KindRef { target: dmg, edition: 1 }
var eyes: u8 = 0
var blind: u8 = 0
var lifes: u8 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
proc peek(e: Eye) {
  if let s = e.seen { lifes = s.life }
}
actor Eye 8x8 {
  seen: Shot?
  t: u8 = 0
  after: u8 = 7
  every frame {
    t += 1
    if t == 2 { seen = first_shot() }
    if seen != none { eyes += 1 }
    if seen == none { blind += 1 }
    peek(self)
  }
}
scene S {
  spawn Shot() in shots
  spawn Eye()
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_an_actor_field_reference_to_a_killed_actor_reads_none() {
    must_agree("refs710-kind", KIND_FIELD_REF, &ticks(9));
}

/// An actor's reference field set by its spawn's argument, a `fn`'s value:
/// the spawn stores the generation the `fn` saw beside the address.
const SPAWN_ARG_REF: &str = r#"game SpawnRef { target: dmg, edition: 1 }
var eyes: u8 = 0
var blind: u8 = 0
var lifes: u8 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
proc peek(e: Eye) {
  if let s = e.seen { lifes = s.life }
}
actor Eye 8x8 {
  seen: Shot? = none
  every frame {
    if seen != none { eyes += 1 } else { blind += 1 }
    peek(self)
  }
}
scene S {
  spawn Shot() in shots
  yield
  spawn Eye(seen: first_shot())
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_a_reference_spawn_argument_reads_none_after_a_kill() {
    must_agree("refs710-spawnarg", SPAWN_ARG_REF, &ticks(9));
}

/// A record holding a reference in a scene field, with a field after it:
/// the reference's three bytes keep the record's other leaf and the next
/// field where the interpreter's paths put them.
const RECORD_REF: &str = r#"game RecRef { target: dmg, edition: 1 }
record Hold { who: Shot?, n: u8 }
var got: u8 = 0
var none_seen: u8 = 0
var tail: u8 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
proc look() {
  if let s = S.h.who { got = s.life } else { none_seen += 1 }
  tail = S.h.n
}
scene S {
  h: Hold
  after: u8 = 9
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 { h = Hold(who: first_shot(), n: 5) }
    look()
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_a_reference_in_a_scene_field_record_reads_none_after_a_kill() {
    must_agree("refs710-record", RECORD_REF, &ticks(9));
}

/// A ring of optional references: a pop of an item whose actor ended takes
/// `let … else`'s `else`, as the interpreter's `pop` gives none for it.
const RING_REF: &str = r#"game RingRef { target: dmg, edition: 1 }
var got: u8 = 0
var none_pops: u8 = 0
var empty: u8 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
proc take() {
  let s = S.seen.pop() else {
    empty += 1
    return
  }
  if let x = s { got = x.life } else { none_pops += 1 }
}
scene S {
  seen: ring<Shot?, 2>
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 {
      seen.push(first_shot())
      seen.push(first_shot())
    }
    if n == 3 { take() }
    if n == 6 { take() }
    if n == 7 { take() }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_a_ring_item_reference_to_a_killed_actor_pops_as_none() {
    must_agree("refs710-ring", RING_REF, &ticks(9));
}

/// A task's parameter and local holding references across its waits, read
/// after the actor's `kill`.
const TASK_REF: &str = r#"game TaskRef { target: dmg, edition: 1 }
var seen: u8 = 0
var missed: u8 = 0
var got: u8 = 0
var lseen: u8 = 0
var lmissed: u8 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
task watch(s: Shot?) {
  if let x = s { got = x.life }
  let t = first_shot()
  wait 1
  if t != none { lseen += 1 } else { lmissed += 1 }
  wait 3
  if let x = s {
    seen += 1
    got = x.life
  } else {
    missed += 1
  }
  if t == none { lmissed += 1 }
}
scene S {
  spawn Shot() in shots
  yield
  await watch(first_shot())
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_a_task_frame_reference_to_a_killed_actor_reads_none() {
    must_agree("refs710-task", TASK_REF, &ticks(9));
}

/// A pool of one: its actor killed, its slot taken again by a later spawn
/// (a spawn in the kill's own tick finds the pool full); the old reference
/// reads none against the new occupant, and `==` of two references compares
/// what each reads.
const RESPAWN_REF: &str = r#"game Respawn { target: dmg, edition: 1 }
var last: Shot? = none
var cur: Shot? = none
var live: u8 = 0
var same: u8 = 0
var full: u8 = 0
var made: u8 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[1]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 { last = first_shot() }
    if n >= 3 {
      spawn Shot() in shots else { full += 1 }
    }
    cur = first_shot()
    if last != none { live += 1 }
    if last == cur { same += 1 }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_a_reference_to_a_killed_actor_reads_none_once_its_slot_is_reused() {
    must_agree("refs710-respawn", RESPAWN_REF, &ticks(12));
}

/// Copies between places: a scene field into a `var` and a record before
/// the `kill`, a `var` into an actor's field, and a stale one copied after
/// the `kill`; each keeps the generation it saw.
const COPY_REF: &str = r#"game CopyRef { target: dmg, edition: 1 }
record Hold { who: Shot?, n: u8 }
var b: Shot? = none
var c: Shot? = none
var h: Hold = Hold(who: none, n: 3)
var bs: u8 = 0
var cs: u8 = 0
var hs: u8 = 0
var es: u8 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
actor Eye 8x8 {
  seen: Shot?
  every frame {
    if S.n == 3 { seen = b }
    if seen != none { es += 1 }
  }
}
scene S {
  a: Shot?
  n: u8 = 0
  spawn Eye()
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 {
      a = first_shot()
      b = a
      h = Hold(who: a, n: 4)
    }
    if n == 6 {
      c = a
      b = h.who
    }
    if b != none { bs += 1 }
    if c != none { cs += 1 }
    if h.who != none { hs += 1 }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_a_copied_reference_keeps_the_generation_it_saw() {
    must_agree("refs710-copy", COPY_REF, &ticks(9));
}
