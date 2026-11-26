//! Leaf 2pEmZm (actors65): a spawn as a value. `spawn K(…) in pool` names
//! the actor it made, or `none` when the pool was full (ldh-interp
//! lifecycle.rs ▸ spawn): K3's spawn routine leaves `HL` the reserved
//! slot's address, or 0, and the lowering keeps it as a reference value
//! (refs.rs), stamped with the slot's generation where it is stored in
//! the checked form. Each program is built through gbcli and compared
//! with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A local, a `var` and a scene field take a spawn's reference; a full
/// pool's spawn reads `none`; `let … else` and `if let` unwrap them.
const KEPT: &str = r#"game SpawnKept { target: dmg, edition: 1 }
actor K 8x8 {
  hp: u8 = 4
  loop {
    hp += 1
    yield
  }
}
pool ks: K[2]
var got: u8 = 0
var left: u8 = 0
var both: u8 = 0
var r: K? = none
scene S {
  q: K? = none
  let a = spawn K(hp: 10) in ks
  r = spawn K(hp: 20) in ks
  q = spawn K in ks
  repeat 1 {
    let k = a else { break }
    got = k.hp
  }
  if q == none { left = 1 }
  wait 2
  if let x = r { both = x.hp }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spawns_reference_is_kept_and_unwrapped() {
    must_agree("spv-kept", KEPT, &ticks(6));
}

/// A reference a spawn made reads `none` once its actor is killed and
/// freed, and its slot reused (checked form: the generation it was
/// stamped with).
const FREED: &str = r#"game SpawnFreed { target: dmg, edition: 1 }
var y: u8 = 0
var z: u8 = 0
var e: u8 = 0
actor F 8x8 {
  hp: u8 = 1
  wait 2
  kill
}
pool fs: F[1]
scene S {
  prev: F? = none
  prev = spawn F(hp: 7) in fs
  if let p = prev { e = p.hp }
  wait 4
  spawn F(hp: 3) in fs
  if prev == none { y = 1 }
  if prev != none { z = 1 }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spawns_reference_reads_none_after_its_slot_is_reused() {
    must_agree("spv-freed", FREED, &ticks(8));
}

/// A spawn's reference killed through, and passed on as a `proc`'s actor
/// argument.
const PASSED: &str = r#"game SpawnPassed { target: dmg, edition: 1 }
var n: u8 = 0
var t: u8 = 0
actor B 8x8 {
  v: u8 = 0
  loop {
    v += 1
    yield
  }
}
pool bs: B[3]
proc bump(b: B) {
  b.v = b.v + 50
}
scene S {
  let a = spawn B(v: 1) in bs
  if let x = a { bump(x) }
  let c = spawn B(v: 2) in bs
  wait 1
  if let y = c { kill y }
  wait 1
  for b in bs { n = n + 1 }
  loop {
    t += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spawns_reference_is_passed_on_and_killed_through() {
    must_agree("spv-passed", PASSED, &ticks(6));
}

/// A `guard let` of a stored reference in a `proc`, the reference a
/// spawn's (its actor killed at its third tick, so the guard's `else`
/// runs after).
const GUARDED: &str = r#"game SpawnGuarded { target: dmg, edition: 1 }
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
var n: u8 = 0
var gone: u8 = 0
proc look() {
  guard let s = S.last else {
    gone += 1
    return
  }
  n = s.life
}
scene S {
  last: Shot?
  last = spawn Shot() in shots
  every frame { look() }
  loop { yield }
}
start S
"#;

#[test]
fn a_guard_let_of_a_stored_spawns_reference_agrees() {
    must_agree("spv-guarded", GUARDED, &ticks(6));
}

/// D-REF-ACROSS-WAIT's fixed example: a spawn's reference kept across a
/// wait, unwrapped after it, its actor killed off the screen's foot.
const ACROSS_WAIT: &str = r#"game SpawnAcross { target: dmg, edition: 1 }
var y: u8 = 0
actor Bomb 8x8 {
  every frame {
    pos.y += 30
    if pos.y > 150 { kill }
  }
}
scene Play {
  let b = spawn Bomb(pos: (76, 40))
  wait 2
  if let s = b {
    s.pos.y = 0
    y = 1
  }
  loop { yield }
}
start Play
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spawns_reference_kept_across_a_wait_agrees() {
    must_agree("spv-across", ACROSS_WAIT, &ticks(8));
}

/// `if let k = spawn …` then `kill k`, in a program whose references are
/// addresses alone (no reference outlives a tick): the kill reads the
/// reference through the scratch word, which the lowering met missing
/// ("no wRefAt for a reference") before such programs got it.
const IF_LET_KILL: &str = r#"game SpawnIfLetKill { target: dmg, edition: 1 }
record R { tempo: u8 = 120, step: u8 }
var a: u8 = 0
var b: u8 = 0
actor K 8x8 {
  r: R
  loop { yield }
}
pool ks: K[1]
scene S {
  if let k = spawn K in ks {
    a = k.r.tempo
    k.r.tempo = 1
    kill k
  }
  yield
  if let k = spawn K in ks {
    b = k.r.tempo
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_if_let_of_a_spawn_killed_through_agrees() {
    must_agree("spv-iflet-kill", IF_LET_KILL, &ticks(4));
}
