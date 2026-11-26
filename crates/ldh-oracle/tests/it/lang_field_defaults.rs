//! Leaf IH2f7A (actors65): field defaults the lowering cannot fold, run as
//! code at the spawn or the scene start (04 ▸ 3 ▸ Spawn at the statement:
//! the slot reserved, its fields set, defaults then arguments). The spawn
//! routine writes the kind's folded image, then calls the kind's defaults
//! routine with the new slot as its base, before the spawner's arguments
//! are stored; a scene's start calls the scene's after its record's image
//! and before its map's legend spawns. Each program is built through gbcli
//! and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A pooled kind's defaults call a `fn` on an earlier field and a `proc`
/// that writes a `var`, and read a computed field below; a scene's
/// defaults call the same proc and read each other. An argument replaces
/// a computed default, and one the defaults read is not yet set.
const POOLED: &str = r#"game DefaultsPooled { target: dmg, edition: 1 }
var n: u8 = 0
var seen: u8 = 0
fn twice(x: u8) -> u8 {
  return x * 2
}
proc bump() -> u8 {
  n += 1
  return n
}
actor K 8x8 {
  a: u8 = 3
  b: u8 = twice(a) + 1
  c: u8 = bump()
  d: u8 = c + a
  loop {
    seen = d
    yield
  }
}
pool ks: K[3]
scene S {
  z: u8 = bump()
  w: u8 = z + 5
  spawn K in ks
  spawn K(a: 9) in ks
  wait 1
  spawn K(d: 40) in ks
  wait 1
  n = w
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_pooled_kinds_and_a_scenes_defaults_call_procs_and_fns() {
    must_agree("fdef-pooled", POOLED, &ticks(6));
}

/// A single kind's defaults read its root fields before the spawn's
/// arguments set them (`sx` reads `pos.x` as 0, `v` reads `visible` as
/// its start), a record field takes a `fn`'s record, and they run again
/// at each spawn after a kill.
const SINGLE: &str = r#"game DefaultsSingle { target: dmg, edition: 1 }
var hx: px = 0
var same: u8 = 0
var made: u8 = 0
record Pt { a: u8 = 1, b: u8 = 2 }
fn pt(n: u8) -> Pt {
  return Pt(a: n, b: n + 1)
}
proc count() -> u8 {
  made += 1
  return made
}
actor B 8x8 {
  sx: px = pos.x + 4
  v: bool = visible
  k: u8 = count()
  q: Pt = pt(k * 3)
  hx = sx
  if v {
    same = q.b
  }
  wait 2
  kill
}
scene S {
  spawn B(pos: (10, 20))
  wait 4
  spawn B(pos: (30, 20))
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_single_kinds_defaults_read_root_fields_and_build_records() {
    must_agree("fdef-single", SINGLE, &ticks(10));
}

/// A scene started by a `goto` computes its defaults again, each start
/// reading the `var` its last start left.
const GOTO: &str = r#"game DefaultsGoto { target: dmg, edition: 1 }
var runs: u8 = 0
var last: u8 = 0
proc next_run() -> u8 {
  runs += 1
  return runs * 10
}
scene S {
  at: u8 = next_run()
  twice: u8 = at + at
  last = twice
  wait 2
  goto S
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_scene_restarted_by_goto_computes_its_defaults_again() {
    must_agree("fdef-goto", GOTO, &ticks(8));
}

/// The spawner's temporaries live across a spawn whose defaults are code
/// (`a` and `b` below, held while `J`'s defaults call `fn`s that use
/// temporaries of their own), and a spawn in a `for` body reads the
/// item's field for its argument after the defaults ran as the new slot.
const KEPT: &str = r#"game DefaultsKept { target: dmg, edition: 1 }
var out: u16 = 0
var sum: u8 = 0
fn mix(x: u8, y: u8) -> u8 {
  return (x * 3 + y * 5) % 7
}
actor K 8x8 {
  a: u8 = 1
  loop { yield }
}
actor J 8x8 {
  v: u8 = 0
  m: u8 = mix(v, 4) + mix(2, 9)
  sum += m + v
  loop { yield }
}
pool ks: K[2]
pool js: J[4]
scene S {
  spawn K(a: 5) in ks
  spawn K(a: 6) in ks
  wait 1
  let a: u8 = sum + 7
  let b: u8 = a * 2
  spawn J(v: b) in js
  out = a + b
  for k in ks {
    spawn J(v: k.a) in js
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_temporaries_and_a_for_items_base_survive_a_spawn_that_computes_defaults() {
    must_agree("fdef-kept", KEPT, &ticks(5));
}

/// A default whose code kills its own actor ends the defaults and the
/// spawn completes (default_stops.rs has the other stops).
const KILLS: &str = r#"game DefaultsKills { target: dmg, edition: 1 }
pool zs: Z[2]
proc zap(z: Z) -> u8 {
  kill z
  return 1
}
actor Z 8x8 {
  x: u8 = zap(self)
  loop { yield }
}
scene S {
  spawn Z in zs
  loop { yield }
}
start S
"#;

#[test]
fn a_default_that_kills_its_own_actor_agrees() {
    must_agree("fdef-kills", KILLS, &ticks(3));
}

/// A kind spawned only by a scene's default (review rv171 F1's case): it
/// has slots and a trail, never an internal error over a kind with no
/// slot group.
const SPAWNED_BY_DEFAULT: &str = r#"game DefaultsSpawn { target: dmg, edition: 1 }
var n: u8 = 0
actor K 8x8 {
  loop {
    n += 1
    yield
  }
}
pool ks: K[1]
proc make() -> K? {
  let k = spawn K in ks
  return k
}
scene S {
  kid: K? = make()
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_kind_spawned_only_by_a_default_has_its_slots_and_trail() {
    must_agree("fdef-spawn", SPAWNED_BY_DEFAULT, &ticks(4));
}
