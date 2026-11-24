//! Question 908 (a): a `proc` that holds, at any depth of proc calls, a
//! `goto`, a `kill` that can name its caller's own actor, an `emit`, a
//! `spawn` or a `suspend` is lowered in place at each call (placed.rs), its
//! parameters, locals and value in its one static frame. Each program
//! is built through gbcli and compared with the interpreter tick by tick:
//! the stop probes of rv27 and rv28 (a stop leaves before the call's
//! assignment, `finally` bodies run), the pool-parameter spawns of
//! pool_params and rv67b, and `suspend` in a proc.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// One press of `a` at tick 1.
const PRESS: &str = r#"{"ticks": 6, "keys": [[1, ["a"]], [2, []]], "pokes": []}"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_pool_param_two_kinds() {
    agrees_or_is_refused(
        "placed-pool-param-two-kinds",
        r#"game T { target: dmg, edition: 1 }
protocol Projectile { vel: vel2 }
actor Shot: Projectile 8x8 {
  vel: vel2 = (0, 0)
}
actor Bolt: Projectile 8x8 {
  hp: u8 = 3
  vel: vel2 = (0, 0)
}
pool shots: Shot[2]
pool bolts: Bolt[4]
var fails: u8 = 0
proc fire(into: pool Projectile, v: vel2) {
  spawn Projectile(pos: (1, 2), vel: v) in into else {
    fails += 1
    return
  }
}
actor Rock 8x8 {
  hp: u8 = 1
}
pool rocks: Rock[4]
proc drop(into: pool Actor, from: v2, count: u8) {
  var p = from
  repeat count {
    spawn Actor(pos: p) in into
    p += (8, 0)
  }
}
scene S {
  drop(shots, (0, 0), 2)
  drop(rocks, (0, 8), 3)
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn of a protocol yet",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_pool_param_for_walk() {
    agrees_or_is_refused(
        "placed-pool-param-for-walk",
        r#"game T { target: dmg, edition: 1 }
protocol Projectile { vel: vel2 }
actor Shot: Projectile 8x8 {
  vel: vel2 = (0, 0)
}
actor Bolt: Projectile 8x8 {
  hp: u8 = 3
  vel: vel2 = (0, 0)
}
pool shots: Shot[2]
pool bolts: Bolt[4]
var fails: u8 = 0
proc fire(into: pool Projectile, v: vel2) {
  spawn Projectile(pos: (1, 2), vel: v) in into else {
    fails += 1
    return
  }
}
proc advance(into: pool Projectile) {
  for b in into {
    b.pos += b.vel
  }
}
scene S {
  fire(shots, (1, 0))
  fire(bolts, (0, 2))
  wait 1
  advance(shots)
  advance(bolts)
  advance(bolts)
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn of a protocol yet",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_pool_param_fills() {
    agrees_or_is_refused(
        "placed-pool-param-fills",
        r#"game T { target: dmg, edition: 1 }
protocol Projectile { vel: vel2 }
actor Shot: Projectile 8x8 {
  vel: vel2 = (0, 0)
}
actor Bolt: Projectile 8x8 {
  hp: u8 = 3
  vel: vel2 = (0, 0)
}
pool shots: Shot[2]
pool bolts: Bolt[4]
var fails: u8 = 0
proc fire(into: pool Projectile, v: vel2) {
  spawn Projectile(pos: (1, 2), vel: v) in into else {
    fails += 1
    return
  }
}
scene S {
  fire(shots, (1, 0))
  fire(bolts, (0, 1))
  fire(bolts, (0, 2))
  fire(shots, (2, 0))
  fire(shots, (3, 0))
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn of a protocol yet",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_kind_pool_as_protocol() {
    agrees_or_is_refused(
        "placed-kind-pool-as-protocol",
        r#"game T { target: dmg, edition: 1 }
protocol Tagged { id: u8 }
actor Rock: Tagged 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[2]
pool stones: Rock[2]
proc outer(p: pool Rock) {
  inner(p)
}
proc inner(q: pool Tagged) {
  spawn Tagged(id: 5) in q
}
var nr: u8 = 0
var ns: u8 = 0
var f: u8 = 0
scene S {
  outer(stones)
  yield
  nr = rocks.count
  ns = stones.count
  if let s = stones.first {
    f = s.id
  }
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn of a protocol yet",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_pool_arg_by_if() {
    agrees_or_is_refused(
        "placed-pool-arg-by-if",
        r#"game T { target: dmg, edition: 1 }
actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[2]
pool stones: Rock[3]
var fails: u8 = 0
var go: bool = false
proc put(q: pool Rock, i: u8) {
  spawn Rock(id: i) in q
}
fn tally(q: pool Rock) -> u8 {
  return q.count
}
fn low(q: pool Rock) -> u8 {
  if let r = q.first {
    return r.id
  }
  return 0
}
var nr: u8 = 0
var ns: u8 = 0
var f: u8 = 0
scene S {
  put(if go { rocks } else { stones }, 6)
  put((rocks), 7)
  yield
  nr = tally(if go { stones } else { rocks })
  ns = tally((stones))
  f = low(if go { rocks } else { stones })
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn into a pool parameter yet",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_pool_param_named_as_pool() {
    agrees_or_is_refused(
        "placed-pool-param-named-as-pool",
        r#"game T { target: dmg, edition: 1 }
actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[2]
pool stones: Rock[3]
var fails: u8 = 0
proc put(rocks: pool Rock, i: u8) -> u8 {
  spawn Rock(id: i) in rocks
  var t: u8 = 0
  for r in rocks {
    t += r.id
  }
  if let r = rocks.first {
    t += r.id * 10
  }
  return t + rocks.count * 100
}
var a: u8 = 0
var nr: u8 = 0
var ns: u8 = 0
scene S {
  spawn Rock(id: 2) in stones
  yield
  a = put(stones, 5)
  yield
  nr = rocks.count
  ns = stones.count
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn into a pool parameter yet",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_protocol_spawn_fields() {
    agrees_or_is_refused(
        "placed-protocol-spawn-fields",
        r#"game T { target: dmg, edition: 1 }
protocol Scored { let score: u8, hp: u8 }
actor A: Scored 8x8 {
  hp: u8 = 1
  score: u8 = 3
  loop { yield }
}
actor B: Scored 8x8 {
  w: u8 = 9
  score: u8 = 5
  hp: u8 = 2
  loop { yield }
}
pool as_: A[2]
pool bs: B[2]
proc put(p: pool Scored, h: u8) {
  spawn Scored(hp: h) in p
}
fn total(p: pool Scored) -> u8 {
  var t: u8 = 0
  for x in p {
    t += x.score * 10 + x.hp
  }
  return t
}
var ta: u8 = 0
var tb: u8 = 0
var w: u8 = 0
scene S {
  put(as_, 7)
  put(bs, 8)
  yield
  ta = total(as_)
  tb = total(bs)
  if let b = bs.first {
    w = b.w
  }
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn of a protocol yet",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_pool_param_two_procs() {
    agrees_or_is_refused(
        "placed-pool-param-two-procs",
        r#"game T { target: dmg, edition: 1 }
actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[2]
pool stones: Rock[3]
var fails: u8 = 0
proc outer(p: pool Rock, i: u8) {
  inner(p, i)
}
proc inner(q: pool Rock, i: u8) {
  spawn Rock(id: i) in q else {
    fails += 1
  }
}
var nr: u8 = 0
var ns: u8 = 0
scene S {
  outer(stones, 1)
  outer(stones, 2)
  outer(rocks, 3)
  yield
  nr = rocks.count
  ns = stones.count
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn into a pool parameter yet",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_protocol_two_kinds_full() {
    agrees_or_is_refused(
        "placed-protocol-two-kinds-full",
        r#"game T { target: dmg, edition: 1 }
protocol Tagged { id: u8 }
actor Rock: Tagged 8x8 {
  id: u8 = 0
  loop { yield }
}
actor Leaf: Tagged 8x8 {
  w: u8 = 7
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[1]
pool leaves: Leaf[2]
var fails: u8 = 0
proc put(q: pool Tagged, i: u8) {
  spawn Tagged(id: i) in q else {
    fails += 1
  }
}
var nr: u8 = 0
var nl: u8 = 0
scene S {
  put(rocks, 1)
  put(rocks, 2)
  put(leaves, 3)
  yield
  nr = rocks.count
  nl = leaves.count
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn of a protocol yet",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_spawn_actor_into_param() {
    agrees_or_is_refused(
        "placed-spawn-actor-into-param",
        r#"game T { target: dmg, edition: 1 }
actor Rock 8x8 {
  id: u8 = 0
  loop { yield }
}
pool rocks: Rock[2]
pool stones: Rock[3]
var fails: u8 = 0
proc put(q: pool Actor) {
  spawn Actor(pos: (3, 4)) in q else {
    fails += 1
  }
}
var ns: u8 = 0
scene S {
  put(stones)
  yield
  ns = stones.count
  loop { yield }
}
start S
"#,
        &ticks(8),
        "the backend does not lower a spawn of a protocol yet",
    );
}

/// The actor whose `on press a` handler runs `stmt` (which may call
/// `fire`, `die` or `go`), then `after = 1`; `on boom` kills it. `g` starts
/// at 5; the scene copies `arr[1]` into `a1` every tick (rv28's
/// `press_program`).
fn press_program(stmt: &str) -> String {
    format!(
        "game PlacedPress {{ target: dmg, edition: 1 }}
var after: u8 = 0
var g: u8 = 5
var v: u8 = 0
var a1: u8 = 0
var k: u8 = 1
var arr: u8[3]
proc fire() -> u8 {{
  emit boom
  return 1
}}
proc die() -> u8 {{
  kill
  return 1
}}
proc go() -> u8 {{
  goto U
  return 1
}}
proc outer() -> u8 {{
  v = fire()
  g = 9
  return 2
}}
actor E 8x8 {{
  on press a {{
    {stmt}
    after = 1
  }}
  on boom {{
    kill
  }}
  loop {{ yield }}
}}
scene S {{
  spawn E
  loop {{
    a1 = arr[1]
    yield
  }}
}}
scene U {{
  loop {{ yield }}
}}
start S
"
    )
}

fn stops(name: &str, stmt: &str) {
    must_agree(name, &press_program(stmt), PRESS);
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_compound_assignment_whose_proc_stops_is_not_made() {
    stops("placed-compound-emit", "g += fire()");
    stops("placed-compound-kill", "g -= die()");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_an_indexed_assignment_whose_proc_stops_is_not_made() {
    stops("placed-indexed-emit", "arr[k] = fire()");
    stops("placed-indexed-kill", "arr[k] += die()");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_local_whose_initializer_stops_is_never_bound() {
    stops("placed-var-emit", "var w: u8 = fire()\n    g = w");
    stops("placed-let-kill", "let w = die()\n    g = w");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_stop_two_expression_calls_deep_stops_the_trail() {
    stops("placed-two-deep", "v = outer()");
}

/// Control: the same `emit` written in the handler itself (a handler's
/// own `kill` ends the emitter, which `killable` once missed).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_control_a_trail_level_emit_whose_handler_kills_the_emitter() {
    stops("placed-control-emit", "emit boom");
}

#[test]
fn placed_a_goto_in_a_proc_in_an_assignment_stops_the_trail() {
    stops("placed-goto-assign", "v = go()");
}

/// A stop passes up through a proc called as a statement whose body
/// called the stopping proc in an expression.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_the_stop_passes_through_an_enclosing_proc_body() {
    stops("placed-enclosing", "outer()");
}

/// A placed proc that kills the caller by its own reference stops the
/// trail inside a race: the race's `finally` runs at the statement, so it
/// reads the value the proc returned and `g` as it stands then, before the
/// actor after it counts on, and the assignment and the rest do not run (an `emit` in a race branch is refused, so a stop through a proc
/// reaches the `finally` by `kill e`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_proc_that_kills_the_caller_runs_its_finally() {
    must_agree(
        "placed-race-finally",
        r#"game PlacedRaceFinally { target: dmg, edition: 1 }
var after: u8 = 0
var v: u8 = 0
var fin: u8 = 0
var g: u8 = 0
proc zap(e: E) -> u8 {
  kill e
  return 1
}
actor E 8x8 {
  on press a {
    race {
      v = zap(self)
      after = 1
      wait 5
    } with {
      wait 9
    } finally {
      fin = v + g
    }
  }
  loop { yield }
}
actor L 8x8 {
  loop {
    g += 1
    yield
  }
}
scene S {
  spawn E
  spawn L
  loop { yield }
}
start S
"#,
        PRESS,
    );
}

/// A `goto` in a proc called in a handler entered by an `emit` stops only
/// that handler: the emitter goes on past its `emit` (rv28).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_stop_in_an_entered_handler_does_not_stop_the_emitter() {
    must_agree(
        "placed-entered-handler",
        r#"game PlacedEntered { target: dmg, edition: 1 }
var after: u8 = 0
var v: u8 = 0
var h: u8 = 0
proc go() -> u8 {
  goto U
  return 1
}
scene S {
  on press a {
    emit ping
    after = 1
  }
  on ping {
    v = go()
    h = 1
  }
  loop { yield }
}
scene U {
  loop { yield }
}
start S
"#,
        PRESS,
    );
}

/// `kill e` with `e` the caller itself, through a proc called in an
/// expression: the caller's trail stops, as at a bare `kill`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_kill_of_self_by_reference_stops_the_trail() {
    must_agree(
        "placed-kill-self-ref",
        r#"game PlacedZapSelf { target: dmg, edition: 1 }
var after: u8 = 0
var v: u8 = 0
proc zap(e: E) -> u8 {
  kill e
  return 1
}
actor E 8x8 {
  on press a {
    v = zap(self)
    after = 1
  }
  loop { yield }
}
scene S {
  spawn E
  loop { yield }
}
start S
"#,
        PRESS,
    );
}

/// A kill of another actor through a proc in an expression is no stop.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_kill_of_another_actor_is_no_stop() {
    must_agree(
        "placed-kill-other",
        r#"game PlacedZapOther { target: dmg, edition: 1 }
var after: u8 = 0
var v: u8 = 0
proc zap(e: F) -> u8 {
  kill e
  return 3
}
actor F 8x8 {
  loop { yield }
}
pool fs: F[1]
actor E 8x8 {
  on press a {
    for f in fs {
      v = zap(f)
    }
    after = 1
  }
  loop { yield }
}
scene S {
  spawn F in fs
  spawn E
  loop { yield }
}
start S
"#,
        PRESS,
    );
}

/// A placed proc with parameters, a local and a value, called twice with
/// an `emit` in a branch that depends on the arguments: the arguments and
/// the value live in its one frame.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_parameters_locals_and_a_value_through_the_frame() {
    must_agree(
        "placed-frame",
        r#"game PlacedFrame { target: dmg, edition: 1 }
var r: u8 = 0
var s: u8 = 0
var n: u8 = 0
var pings: u8 = 0
proc step(a: u8, b: u8) -> u8 {
  let t = a + b
  if t > 9 {
    emit ping
  }
  return t * 2
}
scene S {
  on ping { pings += 1 }
  every frame {
    r = step(n, 3)
    s = step(n, 5)
    n += 1
  }
  loop { yield }
}
start S
"#,
        &ticks(12),
    );
}

/// A placed proc called inside a `for` over a pool, whose local shares the
/// loop binder's slot number: the callee's names are its own.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_proc_called_in_a_for_body_keeps_its_own_locals() {
    must_agree(
        "placed-in-for",
        r#"game PlacedInFor { target: dmg, edition: 1 }
var tot: u8 = 0
var made: u8 = 0
actor F 8x8 {
  w: u8 = 4
  loop { yield }
}
pool fs: F[2]
actor Z 8x8 {
  loop { yield }
}
pool zs: Z[3]
proc bump(k: u8) -> u8 {
  let x = k + 1
  spawn Z in zs
  return x
}
scene S {
  spawn F in fs
  spawn F in fs
  yield
  for f in fs {
    tot += bump(f.w)
  }
  made = zs.count
  loop { yield }
}
start S
"#,
        &ticks(6),
    );
}

/// `suspend others` in a proc, with an argument in its body.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_suspend_in_a_proc() {
    must_agree(
        "placed-suspend",
        r#"game PlacedSuspend { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
proc hold(n: u8) {
  suspend others { a = n }
}
actor W 8x8 {
  loop {
    b += 1
    yield
  }
}
actor K 8x8 {
  on press a { hold(7) }
  loop { yield }
}
scene S {
  spawn W
  spawn K
  loop { yield }
}
start S
"#,
        PRESS,
    );
}

/// A spawn with `else` in a proc with parameters: the pool fills, then the
/// `else` runs (spawn.rs's scene reach is the caller's).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_spawn_with_else_in_a_proc() {
    must_agree(
        "placed-spawn-else",
        r#"game PlacedSpawnElse { target: dmg, edition: 1 }
var fails: u8 = 0
var live: u8 = 0
actor Shot 8x8 {
  s: u8 = 0
  loop { yield }
}
pool shots: Shot[2]
proc fire(n: u8) {
  spawn Shot(s: n) in shots else {
    fails += 1
  }
}
scene S {
  fire(1)
  fire(2)
  fire(3)
  yield
  live = shots.count
  loop { yield }
}
start S
"#,
        &ticks(5),
    );
}

/// A spawn kept as a value in a proc that returns a count.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_a_proc_spawning_and_returning_a_value() {
    must_agree(
        "placed-spawn-value",
        r#"game PlacedSpawnValue { target: dmg, edition: 1 }
var got: u8 = 0
var live: u8 = 0
actor Shot 8x8 {
  s: u8 = 0
  loop { yield }
}
pool shots: Shot[3]
proc fire(n: u8) -> u8 {
  spawn Shot(s: n) in shots
  return shots.count + n
}
scene S {
  got = fire(4)
  yield
  got = fire(5)
  live = shots.count
  loop { yield }
}
start S
"#,
        &ticks(5),
    );
}
