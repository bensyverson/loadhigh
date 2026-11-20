//! Review rv184's probes of e1a6c20f (field defaults that kill, spawn or
//! emit), each built and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// F1: a killable kind's default that emits. The new slot's kind byte holds
/// the reserved bit (0x80) while its defaults run, so the kill-pending test
/// after the `emit` (kind byte >= 0x40) reads it as dead.
const EMIT_KILLABLE: &str = r#"game Rv184EmitKillable { target: dmg, edition: 1 }
var heard: u8 = 0
var got: u8 = 0
proc shout() -> u8 {
  emit ping
  return 1
}
fn seven() -> u8 {
  return 7
}
actor Z 8x8 {
  a: u8 = shout()
  b: u8 = seven()
  loop {
    got = a * 10 + b
    yield
  }
}
pool zs: Z[2]
scene S {
  on ping {
    heard += 1
  }
  spawn Z in zs
  wait 3
  for z in zs {
    kill z
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "red probe: review rv184 F1"]
fn rv184_f1_killable_kinds_default_that_emits_runs_its_later_defaults() {
    must_agree("rv184-emit-killable", EMIT_KILLABLE, &ticks(5));
}

/// Beside F1: a `kill` of another member of the new actor's own kind (the
/// older one), which the interpreter's defaults go past. Agrees.
const KILL_SIBLING: &str = r#"game Rv184KillSibling { target: dmg, edition: 1 }
var got: u8 = 0
var made: u8 = 0
proc cull() -> u8 {
  for z in zs {
    kill z
  }
  return 1
}
fn seven() -> u8 {
  return 7
}
actor Z 8x8 {
  a: u8 = cull()
  b: u8 = seven()
  loop {
    got = a * 10 + b
    yield
  }
}
pool zs: Z[2]
scene S {
  spawn Z in zs
  wait 2
  spawn Z in zs
  made = 1
  loop { yield }
}
start S
"#;

#[test]
fn rv184_f1_default_that_kills_a_sibling_runs_its_later_defaults() {
    must_agree("rv184-kill-sibling", KILL_SIBLING, &ticks(6));
}

/// F1, through a spawn in a killable kind's default whose own kind has
/// computed defaults: the spawner test after `Op::Spawn` reads the new
/// (reserved) actor's byte as the spawner's.
const SPAWN_IN_DEFAULT: &str = r#"game Rv184SpawnInDefault { target: dmg, edition: 1 }
var got: u8 = 0
var n: u8 = 0
fn one() -> u8 {
  return 1
}
proc mk() -> u8 {
  spawn K
  return 2
}
fn seven() -> u8 {
  return 7
}
actor K 8x8 {
  k: u8 = one()
  loop {
    n = k
    yield
  }
}
actor Z 8x8 {
  a: u8 = mk()
  b: u8 = seven()
  loop {
    got = a * 10 + b
    yield
  }
}
pool zs: Z[2]
scene S {
  spawn Z in zs
  wait 3
  for z in zs {
    kill z
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "red probe: review rv184 F1"]
fn rv184_f1_default_that_spawns_a_computed_kind_runs_its_later_defaults() {
    must_agree("rv184-spawn-in-default", SPAWN_IN_DEFAULT, &ticks(5));
}

/// A default that kills its own actor: the interpreter zeroes every field
/// below it (lifecycle.rs ▸ start_fields), folded ones too, where the ROM's
/// start image already holds a folded field's value. Read through the
/// spawn's reference in the same tick.
const SELF_KILL_FOLDED: &str = r#"game Rv184SelfKillFolded { target: dmg, edition: 1 }
var seen: u8 = 0
pool zs: Z[2]
proc zap(z: Z) -> u8 {
  kill z
  return 1
}
actor Z 8x8 {
  x: u8 = zap(self)
  y: u8 = 9
  loop { yield }
}
scene S {
  let b = spawn Z in zs
  if let z = b {
    seen = z.y + 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "red probe: review rv184 F2"]
fn rv184_self_killing_default_leaves_folded_fields_below_it_as_the_interpreter_does() {
    must_agree("rv184-self-kill-folded", SELF_KILL_FOLDED, &ticks(3));
}

/// F3: a spawn as an assignment's value whose kind's default kills the
/// spawner. The interpreter finishes the statement (the global holds the
/// new reference) and stops the trail at its end (exec.rs ▸ run); the ROM
/// stops right after `Op::Spawn` (code_waits.rs ▸ spawn_at), before the
/// store.
const ASSIGNED_SPAWN_KILLS_SPAWNER: &str = r#"game Rv184AssignedSpawn { target: dmg, edition: 1 }
var after: u8 = 0
var seen: u8 = 0
var kref: K? = none
pool es: E[1]
proc doom() -> u8 {
  for e in es {
    kill e
  }
  return 1
}
actor K 8x8 {
  x: u8 = doom()
  loop { yield }
}
actor E 8x8 {
  on press a {
    kref = spawn K
    after = 1
  }
  loop { yield }
}
scene S {
  spawn E in es
  loop {
    if let k = kref {
      seen = k.x + 1
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "red probe: review rv184 F3"]
fn rv184_f3_assigned_spawn_whose_default_kills_the_spawner_still_assigns() {
    must_agree(
        "rv184-assigned-spawn",
        ASSIGNED_SPAWN_KILLS_SPAWNER,
        r#"{"ticks": 5, "keys": [[1, ["a"]], [2, []]], "pokes": []}"#,
    );
}

/// A start rule over its binder, 256 elements, `u8` binder over `0..256`.
/// Only a top-level `let` may use its binder, and a `let` is constant, so
/// this folds; assign_rule's binder loop looks unreachable in practice.
const BINDER_256: &str = r#"game Rv184Binder256 { target: dmg, edition: 1 }
var g: u8 = 1
fn f(x: u8) -> u8 {
  return x + 1
}
let b: u8[256] = [for i in 0..256: f(i)]
var b0: u8 = 0
var b100: u8 = 0
var b255: u8 = 0
scene S {
  b0 = b[0]
  b100 = b[100]
  b255 = b[255]
  loop { yield }
}
start S
"#;

#[test]
fn rv184_start_rule_over_its_binder_of_256_elements() {
    crate::rv114_probes::agrees_or_is_refused("rv184-binder-256", BINDER_256, &ticks(3), "256");
}

/// 96707793: a 256-element fill of `u16`s assigned in a script, whose
/// element's fn reads the array it fills (every element the old first + 1).
const FILL_U16_256: &str = r#"game Rv184FillU16 { target: dmg, edition: 1 }
var w: u16[256] = [for i in 0..256: 300]
var w0: u16 = 0
var w128: u16 = 0
var w255: u16 = 0
var k: u8 = 0
fn first() -> u16 {
  return w[0] + 1
}
scene S {
  every frame {
    w = [for i in 0..256: first()]
    w0 = w[0]
    w128 = w[128]
    w255 = w[255]
    k += 1
  }
}
start S
"#;

#[test]
fn rv184_assigned_u16_fill_of_256_elements() {
    must_agree("rv184-fill-u16-256", FILL_U16_256, &ticks(4));
}
