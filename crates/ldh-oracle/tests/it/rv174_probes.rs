//! Review rv174's probes of commits 6d024a10 (computed power-on starts),
//! e47f6353 (named suspends, suspends in race branches, a recycled
//! member's finally, what a finally holds) and eab18818 (pool parameters,
//! references held by scripts): small programs built through gbcli and
//! compared with the interpreter tick by tick. Each asserts what the
//! language requires, so a red probe is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// A kill and a `goto` in one tick: the killed member's race `finally`
/// runs once, as do the live member's and the scene's own, in the
/// interpreter's order (a log of base-4 digits).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_kill_then_goto_runs_each_finally_once() {
    must_agree(
        "rv174-kill-goto",
        r#"game KillGoto { target: dmg, edition: 1 }
var log: u16 = 0
var t: u8 = 0
actor K 8x8 {
  id: u8 = 0
  race {
    wait 99
  } with {
    wait 98
  } finally {
    log = log * 4 + id as u16
  }
}
pool ks: K[2]
scene S {
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  race {
    wait 2
    for k in ks {
      kill k
      break
    }
    goto T
  } with {
    wait 90
  } finally {
    log = log * 4 + 3
  }
}
scene T {
  every frame { t += 1 }
  loop { yield }
}
start S
"#,
        &ticks(6),
    );
}

/// The same member killed twice in one tick: its `finally` runs once.
#[test]
fn rv174_double_kill_runs_finally_once() {
    must_agree(
        "rv174-double-kill",
        r#"game DoubleKill { target: dmg, edition: 1 }
var f: u8 = 0
actor K 8x8 {
  race {
    wait 99
  } with {
    wait 98
  } finally {
    f += 1
  }
}
pool ks: K[1]
scene S {
  spawn K in ks
  wait 2
  for k in ks {
    kill k
  }
  for k in ks {
    kill k
  }
  loop { yield }
}
start S
"#,
        &ticks(5),
    );
}

/// Nested races' `finally` bodies on a kill, innermost first, a handler's
/// before the main script's.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_nested_finally_order_on_kill() {
    must_agree(
        "rv174-nested-fin",
        r#"game NestedFin { target: dmg, edition: 1 }
var log: u16 = 0
actor K 8x8 {
  on press a {
    race {
      wait 90
    } with {
      wait 91
    } finally {
      log = log * 4 + 3
    }
  }
  race {
    race {
      wait 99
    } with {
      wait 98
    } finally {
      log = log * 4 + 1
    }
  } with {
    wait 97
  } finally {
    log = log * 4 + 2
  }
}
pool ks: K[1]
scene S {
  spawn K in ks
  wait 3
  for k in ks {
    kill k
  }
  loop { yield }
}
start S
"#,
        r#"{"ticks": 7, "keys": [[1, ["a"]], [2, []]], "pokes": []}"#,
    );
}

/// A pooled kind's named suspend of its own kind, issued by the later
/// slot first: the earlier slot, before it in the walk, is frozen; then
/// it issues in turn.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_pooled_named_suspend_later_slot_first() {
    must_agree(
        "rv174-pool-named",
        r#"game PoolNamed { target: dmg, edition: 1 }
var now: u8 = 0
var c0: u8 = 0
var c1: u8 = 0
var d0: u8 = 0
var d1: u8 = 0
actor F 8x8 {
  id: u8 = 0
  every frame {
    if id == 0 { c0 += 1 } else { c1 += 1 }
  }
  if id == 0 {
    wait 3
  } else {
    wait 1
  }
  suspend F {
    wait 3
  }
  if id == 0 { d0 = now } else { d1 = now }
  loop { yield }
}
pool fs: F[2]
scene S {
  every frame { now += 1 }
  spawn F(id: 0) in fs
  spawn F(id: 1) in fs
  loop { yield }
}
start S
"#,
        &ticks(14),
    );
}

/// A handler an `emit` enters while the scene's named suspension is in
/// force waits to issue its own, then begins at its turn; a second
/// `emit` after the suspension ended issues at once, nested.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_emit_entered_handler_waits_to_issue() {
    must_agree(
        "rv174-emit-issue",
        r#"game EmitIssue { target: dmg, edition: 1 }
var now: u8 = 0
var s: u8 = 0
var e: u8 = 0
var c: u8 = 0
var n: u8 = 0
event ping
actor B 8x8 {
  on ping {
    n += 1
    suspend C {
      s = now
      wait 1
    }
    e = now
  }
}
actor C 8x8 {
  every frame { c += 1 }
}
scene S {
  every frame { now += 1 }
  spawn B
  spawn C
  yield
  suspend B {
    emit ping
    wait 3
  }
  wait 4
  emit ping
  loop { yield }
}
start S
"#,
        &ticks(14),
    );
}

/// An issuer of a named suspension killed while it is in force: the
/// suspension ends with it, so the named kind runs on.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_killed_issuer_ends_its_named_suspension() {
    must_agree(
        "rv174-kill-issuer",
        r#"game KillIssuer { target: dmg, edition: 1 }
var a: u8 = 0
actor A 8x8 {
  every frame { a += 1 }
}
actor K 8x8 {
  yield
  suspend A, K {
    wait 50
  }
}
pool ks: K[1]
scene S {
  spawn A
  spawn K in ks
  wait 4
  for k in ks {
    kill k
  }
  loop { yield }
}
start S
"#,
        &ticks(10),
    );
}

/// An issuer of a named suspension replaced by a `recycle` spawn while it
/// is in force: the suspension ends with it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_recycled_issuer_ends_its_named_suspension() {
    must_agree(
        "rv174-recycle-issuer",
        r#"game RecycleIssuer { target: dmg, edition: 1 }
var a: u8 = 0
var g: u8 = 0
actor A 8x8 {
  every frame { a += 1 }
}
actor K 8x8 {
  id: u8 = 0
  if id == 0 {
    yield
    suspend A, K {
      wait 50
    }
  }
  loop { yield }
}
pool ks: K[1] recycle
scene S {
  spawn A
  spawn K(id: 0) in ks
  wait 4
  spawn K(id: 1) in ks
  loop {
    g += 1
    yield
  }
}
start S
"#,
        &ticks(10),
    );
}

/// A scene change while an actor's named suspension is in force: the
/// next scene's actors of the named kind are not frozen.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_goto_ends_an_actors_named_suspension() {
    must_agree(
        "rv174-goto-named",
        r#"game GotoNamed { target: dmg, edition: 1 }
var a: u8 = 0
actor A 8x8 {
  every frame { a += 1 }
}
actor K 8x8 {
  yield
  suspend A {
    wait 50
  }
}
scene S {
  spawn A
  spawn K
  wait 4
  goto T
}
scene T {
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(10),
    );
}

/// A `for` over one pool whose body calls a `fn` walking a pool
/// parameter, and a `proc` walking a named pool from inside a pool
/// parameter's walk; an empty pool and a recycled one passed.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_pool_param_walks_nested_in_walks() {
    must_agree(
        "rv174-pool-nest",
        r#"game PoolNest { target: dmg, edition: 1 }
actor F 8x8 {
  v: u8 = 1
  u: u8 = 2
}
pool p1: F[3]
pool p2: F[2]
pool rp: F[2] recycle
pool none_here: F[2]
var s: u8 = 0
var z: u8 = 0
var r: u8 = 0
var w: u8 = 0
fn total(p: pool F) -> u8 {
  var k: u8 = 0
  for f in p {
    k +%= f.v
  }
  return k
}
fn all_p1() -> u8 {
  var k: u8 = 0
  for f in p1 {
    k +%= f.u
  }
  return k
}
proc bump(p: pool F, n: u8) {
  for f in p {
    f.v +%= n + all_p1()
  }
}
scene S {
  spawn F(v: 1) in p1
  spawn F(v: 2) in p1
  spawn F(v: 5) in p2
  spawn F(v: 7) in rp
  spawn F(v: 9) in rp
  spawn F(v: 11) in rp
  loop {
    for a in p1 {
      a.v +%= total(p2)
    }
    bump(p2, 1)
    s = total(p1)
    z = total(none_here)
    r = total(rp)
    w = all_p1()
    yield
  }
}
start S
"#,
        &ticks(6),
    );
}

/// Non-folding top-level `let`s as a `wait`'s count, a `repeat`'s and an
/// array index, and one read only through an awaited task.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_non_folding_lets_in_waits_and_tasks() {
    must_agree(
        "rv174-let-waits",
        r#"game LetWaits { target: dmg, edition: 1 }
fn three() -> u8 {
  return 3
}
fn plus(a: u8, b: u8) -> u8 {
  return a + b
}
let W: u8 = three()
let R: u8 = plus(1, 1)
let Q: u8 = plus(W, 4)
let T: u8[3] = [plus(1, 0), three(), plus(R, Q)]
var x: u8 = 0
var y: u8 = 0
var i: u8 = 0
task bump() {
  y += Q
  wait 1
}
scene S {
  loop {
    wait W
    repeat R {
      x += 1
    }
    i = (i + 1) % 3
    x += T[i]
    await bump()
  }
}
start S
"#,
        &ticks(14),
    );
}

/// An optional reference a script holds across a wait, its actor killed
/// and the slot taken by a new spawn meanwhile: it reads `none`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_optional_script_ref_across_a_wait_reads_none() {
    must_agree(
        "rv174-ref-stale",
        r#"game RefStale { target: dmg, edition: 1 }
actor Foe 8x8 {
  hp: u8 = 4
}
pool foes: Foe[1]
fn first() -> Foe? {
  for f in foes {
    return f
  }
  return none
}
var got: u8 = 0
var hp: u8 = 0
scene S {
  spawn Foe(hp: 4) in foes
  let r: Foe? = first()
  wait 1
  for f in foes {
    kill f
  }
  wait 1
  spawn Foe(hp: 9) in foes
  wait 1
  if let f = r {
    got = 1
    hp = f.hp
  } else {
    got = 2
  }
  loop { yield }
}
start S
"#,
        &ticks(6),
    );
}

/// `max` and `min` of three calls of one `fn`: each call's value is kept
/// before the next call overwrites its `ret` slot.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_min_max_of_three_calls_of_one_fn() {
    must_agree(
        "rv174-minmax-calls",
        r#"game MinMaxCalls { target: dmg, edition: 1 }
fn f(n: u8) -> u8 {
  return n * 2
}
var t: u8 = 0
var m: u8 = 0
var k: u8 = 0
var big: u16 = 0
scene S {
  loop {
    t += 1
    m = max(f(t), f(5), f(3))
    k = min(f(9), f(t), f(7))
    big = max(f(t) as u16 * 3, 7, f(2) as u16)
    yield
  }
}
start S
"#,
        &ticks(10),
    );
}

/// A recycling spawn whose replaced member runs a `finally`, made by an
/// actor's script (its own fields read after) and inside a scene's `for`
/// over another pool (the walk goes on after): the spawner's state
/// survives the abort entries.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_recycle_finally_from_an_actor_and_a_walk() {
    must_agree(
        "rv174-recycle-walk",
        r#"game RecycleWalk { target: dmg, edition: 1 }
var log: u8 = 0
var fired: u8 = 0
var tot: u8 = 0
actor Shot 8x8 {
  id: u8 = 0
  race {
    wait 99
  } with {
    wait 98
  } finally {
    log = log *% 3 +% id
  }
}
pool shots: Shot[2] recycle
actor Gun 8x8 {
  k: u8 = 0
  loop {
    wait 2
    k +%= 1
    let before = k *% 2
    spawn Shot(id: k) in shots
    fired = fired +% k +% before
  }
}
pool guns: Gun[2]
scene S {
  spawn Gun(k: 0) in guns
  spawn Gun(k: 10) in guns
  loop {
    for g in guns {
      g.k +%= 1
      spawn Shot(id: g.k) in shots
      tot = tot +% g.k
    }
    wait 3
  }
}
start S
"#,
        &ticks(14),
    );
}

/// An issuer's own `kill` inside its named suspension's body: the trail
/// stops, and the suspension ends in phase 5 (04 ▸ 5; ldh-interp race.rs
/// ▸ race_end), so a frozen kind later in the walk stays frozen for the
/// rest of that tick.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_own_kill_in_a_suspend_body_ends_it_in_phase_5() {
    must_agree(
        "rv174-kill-in-susp",
        r#"game KillInSusp { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
actor K 8x8 {
  yield
  suspend A {
    wait 3
    kill
  }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(10),
    );
}

/// The same through a race: the winning branch's `kill` aborts the
/// branch holding the suspension, which ends in phase 5, not at the kill.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_own_kill_in_a_race_ends_a_losers_suspension_in_phase_5() {
    must_agree(
        "rv174-kill-race-susp",
        r#"game KillRaceSusp { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
actor K 8x8 {
  yield
  race {
    suspend A {
      wait 50
    }
  } with {
    wait 3
    kill
  }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(10),
    );
}

/// The same with a `goto` in the winning branch: the scene changes in
/// phase 5, and until then the losing branch's suspension holds, so the
/// frozen kind later in the walk does not run in the `goto`'s tick.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_goto_in_a_race_ends_a_losers_suspension_in_phase_5() {
    must_agree(
        "rv174-goto-race-susp",
        r#"game GotoRaceSusp { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
actor K 8x8 {
  yield
  race {
    suspend A {
      wait 50
    }
  } with {
    wait 3
    goto T
  }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
scene T {
  every frame { now += 1 }
  loop { yield }
}
start S
"#,
        &ticks(10),
    );
}

/// An own `kill` inside a race branch's own suspension's body: ends it in
/// phase 5, as outside a race.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_own_kill_in_a_branchs_suspend_body_ends_it_in_phase_5() {
    must_agree(
        "rv174-kill-branch-susp",
        r#"game KillBranchSusp { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
actor K 8x8 {
  yield
  race {
    suspend A {
      wait 3
      kill
    }
  } with {
    wait 50
  }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(10),
    );
}

/// An optional reference a script holds in a local (no wait), its actor
/// replaced by a `recycle` spawn in the same tick: it reads `none` from
/// that statement on (04 ▸ 3 ▸ Recycling pools), both in an `if let` and
/// in an `==` test.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_optional_script_ref_after_a_recycle_reads_none() {
    must_agree(
        "rv174-ref-recycled",
        r#"game RefRecycled { target: dmg, edition: 1 }
actor Foe 8x8 {
  hp: u8 = 4
}
pool foes: Foe[1] recycle
fn first() -> Foe? {
  for f in foes {
    return f
  }
  return none
}
var got: u8 = 0
var hp: u8 = 0
var same: u8 = 0
scene S {
  spawn Foe(hp: 4) in foes
  yield
  let r: Foe? = first()
  spawn Foe(hp: 9) in foes
  if let f = r {
    got = 1
    hp = f.hp
  } else {
    got = 2
  }
  if r == first() {
    same = 1
  } else {
    same = 2
  }
  loop { yield }
}
start S
"#,
        &ticks(4),
    );
}

/// A `par` whose later branch finishes last, a `race` whose branches
/// finish in the same tick, each with a `finally`, in an actor's script
/// with an `every frame` of its own and another actor reading what the
/// joins write: the joins run at the parent's turn in both.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_par_and_race_joins_in_the_walk() {
    must_agree(
        "rv174-joins",
        r#"game Joins { target: dmg, edition: 1 }
var now: u8 = 0
var log: u16 = 0
var seen: u16 = 0
var x: u8 = 0
var y: u8 = 0
actor P 8x8 {
  every frame { now += 1 }
  loop {
    par {
      wait 1
      x +%= 1
    } with {
      wait 3
      x +%= 10
    } finally {
      log = log *% 5 +% 1
    }
    y = x +% now
    race {
      wait 2
      x +%= 3
    } with {
      wait 2
      x +%= 7
    } finally {
      log = log *% 5 +% 2
    }
    y = y +% x
  }
}
actor Q 8x8 {
  every frame { seen = seen *% 3 +% y as u16 }
}
scene S {
  spawn P
  spawn Q
  loop { yield }
}
start S
"#,
        &ticks(16),
    );
}

/// A `kill` inside a `for` over a pool parameter, the pool then walked
/// again in the same tick and the next, and spawned into again.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_kill_in_a_pool_param_walk() {
    must_agree(
        "rv174-pool-kill",
        r#"game PoolKill { target: dmg, edition: 1 }
actor F 8x8 {
  v: u8 = 1
  every frame { v +%= 1 }
}
pool p1: F[3]
pool p2: F[2]
var s: u8 = 0
var s2: u8 = 0
var n: u8 = 0
fn total(p: pool F) -> u8 {
  var k: u8 = 0
  for f in p {
    k +%= f.v
  }
  return k
}
proc cull(p: pool F, over: u8) {
  for f in p {
    if f.v > over {
      kill f
      n += 1
    }
  }
}
scene S {
  spawn F(v: 1) in p1
  spawn F(v: 4) in p1
  spawn F(v: 6) in p2
  loop {
    cull(p1, 5)
    s = total(p1)
    cull(p2, 8)
    s2 = total(p2)
    if n == 2 {
      spawn F(v: 0) in p1
      n = 3
    }
    yield
  }
}
start S
"#,
        &ticks(12),
    );
}

/// K8's raise for a handler an earlier emitter enters whose first wait
/// is a task's, reached through a task that awaits another, and a task
/// whose first wait is a `yield` (Errata 220's reach). (A `race` before
/// the handler's first wait is refused by name.)
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_raise_through_a_race_and_nested_awaits() {
    must_agree(
        "rv174-raise-nested",
        r#"game RaiseNested { target: dmg, edition: 1 }
var now: u8 = 0
var x: u8 = 0
var y: u8 = 0
var n: u8 = 0
var m: u8 = 0
event ping
event pong
task inner() {
  wait 2
  y = now
}
task outer() {
  await inner()
  x = now
}
task step() {
  yield
  m = now
}
actor B 8x8 {
  on ping {
    await outer()
    n = now
  }
  on pong {
    await step()
    n +%= now
  }
}
scene S {
  every frame { now += 1 }
  spawn B
  yield
  emit ping
  wait 4
  emit pong
  loop { yield }
}
start S
"#,
        &ticks(12),
    );
}

/// A bare `kill` reached through a `proc` inside a race's later branch:
/// the trail stops and the losing branch's suspension ends in phase 5.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_kill_through_a_proc_in_a_race_ends_a_suspension_in_phase_5() {
    must_agree(
        "rv174-proc-kill",
        r#"game ProcKill { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
proc die() {
  kill
}
actor K 8x8 {
  yield
  race {
    suspend A {
      wait 50
    }
  } with {
    wait 3
    die()
  }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn K
  spawn A
  loop { yield }
}
start S
"#,
        &ticks(10),
    );
}

/// A `goto` reached through a `proc` inside a suspension's body (no
/// race): the suspension holds until phase 5.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_goto_through_a_proc_in_a_suspend_body() {
    must_agree(
        "rv174-proc-goto",
        r#"game ProcGoto { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
proc leave() {
  goto T
}
actor G 8x8 {
  yield
  suspend A {
    wait 2
    leave()
  }
}
actor A 8x8 {
  every frame { a += 1 }
}
scene S {
  every frame { now += 1 }
  spawn G
  spawn A
  loop { yield }
}
scene T {
  every frame { now += 1 }
  loop { yield }
}
start S
"#,
        &ticks(16),
    );
}

/// `ticks` read across a scene change and its implicit cut.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv174_ticks_across_a_goto() {
    must_agree(
        "rv174-ticks-goto",
        r#"game TicksGoto { target: dmg, edition: 1 }
var a: u32 = 0
var b: u32 = 0
var c: u8 = 0
scene S {
  every frame { a = ticks }
  wait 3
  goto T
}
scene T {
  every frame {
    b = ticks
    c += 1
  }
  loop { yield }
}
start S
"#,
        &ticks(9),
    );
}
