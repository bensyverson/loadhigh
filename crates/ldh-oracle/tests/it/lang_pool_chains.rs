//! Leaf 2pEmZm (actors65): a declared pool's subscript, optional chains
//! and `??` as values (ldh-lower chains.rs; patterns.md Errata 250 and
//! 251). Each program is built through gbcli and compared with the
//! interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// `ks[i]` names the live member in slot `i`, `none` for a free slot, a
/// member spawned this tick and one killed this tick; `if let`, `== none`
/// and `kill` take it.
const SUBSCRIPTS: &str = r#"game PoolSubscripts { target: dmg, edition: 1 }
actor K 8x8 {
  hp: u8 = 3
  loop { yield }
}
pool ks: K[3]
var a: u8 = 0
var b: u8 = 0
var e: u8 = 0
var n: u8 = 0
var i: u8 = 1
scene S {
  spawn K(hp: 7) in ks
  if ks[0] == none { e = 1 }
  yield
  spawn K(hp: 9) in ks
  if let r = ks[0] {
    a = r.hp
  }
  if ks[i] == none { n = 1 }
  yield
  if let r = ks[i] {
    b = r.hp
    kill r
  }
  if ks[1] == none { n += 10 }
  if ks[2] == none { n += 100 }
  loop { yield }
}
start S
"#;

#[test]
fn a_pools_subscript_reads_live_members_only() {
    must_agree("pch-subscripts", SUBSCRIPTS, &ticks(5));
}

/// Chains through a subscript and a reference field, with `??` taking
/// the default only where a link is absent, a default evaluated only
/// then, and defaults chaining to the right.
const CHAINS: &str = r#"game PoolChains { target: dmg, edition: 1 }
actor K 8x8 {
  hp: u8 = 3
  next: K? = none
  loop { yield }
}
pool ks: K[2]
var x: u8 = 0
var y: u8 = 0
var z: u8 = 0
var w: u8 = 0
var calls: u8 = 0
proc tick_calls() {
  calls += 1
}
fn fallback(v: u8) -> u8 {
  return v + 40
}
scene S {
  spawn K(hp: 5) in ks
  yield
  x = ks[0]?.hp ?? 0
  y = ks[1]?.hp ?? fallback(2)
  if let k = ks[0] {
    k.next = k
  }
  z = ks[0]?.next?.hp ?? 9
  w = ks[1]?.hp ?? ks[0]?.next?.hp ?? 77
  let r: K? = ks[1] ?? ks[0]
  if let q = r {
    q.hp = 6
  }
  loop {
    tick_calls()
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_chains_and_coalesce_read_present_links_and_defaults() {
    must_agree("pch-chains", CHAINS, &ticks(4));
}

/// Review rv174 F2: a pool no code spawns into, declared before one that
/// is used: the used pool's actors keep their names on both sides.
#[test]
fn rv174_unspawned_pool_before_a_used_one() {
    must_agree(
        "rv174-unspawned",
        r#"game Unspawned { target: dmg, edition: 1 }
actor F 8x8 {
  v: u8 = 1
}
pool idle: F[2]
pool used: F[2]
var s: u8 = 0
scene S {
  spawn F(v: 3) in used
  loop {
    for f in used {
      s +%= f.v
    }
    yield
  }
}
start S
"#,
        &ticks(4),
    );
}

/// A pool parameter's subscript, `count`, `first`, `any` and `all`: each
/// walks or reads the group the parameter's byte names.
const PARAMS: &str = r#"game PoolParams { target: dmg, edition: 1 }
actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[3]
pool stones: Rock[2]
var a: u8 = 0
var e: u8 = 0
var c: u8 = 0
var f: u8 = 0
var y: u8 = 0
var z: u8 = 0
proc look(xs: pool Rock, i: u8) {
  if let r = xs[i] {
    a += r.id
  }
  if xs[1] == none {
    e += 1
  }
  c += xs.count
  if let r = xs.first {
    f += r.id
  }
  if any(xs, it.id > 8) {
    y += 1
  }
  if all(xs, it.id > 5) {
    z += 1
  }
}
scene S {
  spawn Rock(id: 7) in rocks
  spawn Rock(id: 9) in rocks
  spawn Rock(id: 3) in stones
  yield
  look(rocks, 1)
  look(stones, 0)
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_pool_parameters_subscript_count_first_any_and_all() {
    must_agree("pch-params", PARAMS, &ticks(3));
}

/// `any` and `all` whose answer lands in the owner's own field: written
/// after the walk, not through the base the walk moves (patterns.md
/// Errata 252).
const ANY_FIELD: &str = r#"game AnyField { target: dmg, edition: 1 }
actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[2]
actor W 8x8 {
  big: bool = false
  none_small: bool = false
  loop {
    big = any(rocks, it.id > 8)
    none_small = all(rocks, it.id > 5)
    yield
  }
}
scene S {
  spawn Rock(id: 7) in rocks
  spawn Rock(id: 9) in rocks
  spawn W
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_any_and_all_into_the_owners_own_field() {
    must_agree("pch-any-field", ANY_FIELD, &ticks(4));
}

/// `r.alive` of a reference: false for `none`, for a member spawned this
/// tick, once killed and once freed (a `var` keeping it across the free,
/// its slot reused), true for a live member (patterns.md Errata 253).
const ALIVE: &str = r#"game RefAlive { target: dmg, edition: 1 }
pool fs: F[1]
actor F 8x8 {
  loop { yield }
}
var now: u8 = 9
var then: u8 = 9
var later: u8 = 9
var reused: u8 = 9
var nothing: u8 = 9
var keep: F? = none
scene S {
  let b = spawn F in fs
  keep = b
  now = b.alive as u8
  nothing = ks_none().alive as u8
  yield
  if let c = b { kill c }
  then = keep.alive as u8
  yield
  later = keep.alive as u8
  spawn F in fs
  yield
  reused = keep.alive as u8
  loop { yield }
}
fn ks_none() -> F? {
  return none
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_alive_of_a_reference() {
    must_agree("pch-alive", ALIVE, &ticks(5));
}

/// A chain through a stored reference in the checked form: present while
/// its actor lives, its default once the actor is killed and freed and
/// its slot reused by another (ldh-lower stored_refs.rs's lowering case).
const STORED: &str = r#"game StoredChain { target: dmg, edition: 1 }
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
var n: u8 = 0
var m: u8 = 0
scene S {
  last: Shot?
  spawn Shot() in shots
  yield
  last = first_shot()
  every frame {
    n = last?.life ?? 99
  }
  wait 5
  spawn Shot(life: 50) in shots
  wait 2
  m = last?.life ?? 77
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_chain_through_a_stored_reference() {
    must_agree("pch-stored", STORED, &ticks(12));
}
