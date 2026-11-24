//! Leaf 2pEmZm (actors65): the actor model's remaining value forms on the
//! ROM, each built through gbcli and compared with the interpreter tick
//! by tick: `rand` of a named stream (each `rng` its own word, traced as
//! `rng.<name>`).

use crate::rv114_probes::{must_agree, ticks};

/// Two named streams and the default, each drawn every tick, each
/// advancing only its own state.
const STREAMS: &str = r#"game Streams { target: dmg, edition: 1 }
rng bag seeded 7
rng dice seeded 300
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
scene S {
  loop {
    a = bag.rand(0, 255)
    b = rand(0, 255)
    c = dice.rand(10, 20)
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_named_rand_streams_agree() {
    must_agree("forms-streams", STREAMS, &ticks(6));
}

/// `emit` with a payload of a `u8`, a `bool`, an `i16` and a `v2`: a scene
/// handler with a `when` reading a binder, and each pool member's
/// handler, which reads its own fields beside the binders; one actor
/// emits a second event with a payload from inside the first's handler.
const PAYLOADS: &str = r#"game Payloads { target: dmg, edition: 1 }
event Hit(n: u8, big: bool, d: i16, at: v2)
event Echo(k: u8)
var total: u8 = 0
var bigs: u8 = 0
var dsum: i16 = 0
var ax: px = 0
var tt: i16 = 0
var tx: px = 10
var echoed: u8 = 0
var t: u8 = 0
actor M 8x8 {
  w: u8 = 1
  on Hit(n, big, d, at) {
    w = w + n
    if big { emit Echo(n + w) }
  }
  loop { yield }
}
pool ms: M[2]
scene S {
  on Hit(n, big, d, at) when n > 1 {
    total = total + n
    if big { bigs += 1 }
    dsum = dsum + d
    ax = at.x
  }
  on Echo(k) { echoed = echoed + k }
  spawn M(w: 2) in ms
  spawn M(w: 5) in ms
  loop {
    t += 1
    tt -= 3
    tx += 1
    emit Hit(t, t % 2 == 0, tt, (tx, 4))
    yield
  }
}
start S
"#;

/// `pool.count` and `pool.first`: members spawned this tick not yet
/// counted, a killed one passed over, `first` unwrapped by `if let`, and
/// a count stored into an actor's own field (the walk moves the base).
const POOL_VALUES: &str = r#"game PoolValues { target: dmg, edition: 1 }
var n0: u8 = 9
var n1: u8 = 9
var n2: u8 = 0
var empty: bool = false
var a: u8 = 0
var b: u8 = 0
actor Rock 8x8 {
  id: u8 = 0
  seen: u8 = 0
  loop {
    seen = rocks.count
    yield
  }
}
pool rocks: Rock[3]
scene S {
  empty = rocks.first == none
  n0 = rocks.count
  spawn Rock(id: 7) in rocks
  spawn Rock(id: 9) in rocks
  n1 = rocks.count
  yield
  n2 = rocks.count
  if let r = rocks.first {
    a = r.id
    kill r
  }
  yield
  if let r = rocks.first { b = r.id }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_pools_count_and_first_agree() {
    must_agree("forms-poolvals", POOL_VALUES, &ticks(6));
}

#[test]
fn an_events_payload_agrees() {
    must_agree("forms-payloads", PAYLOADS, &ticks(6));
}
