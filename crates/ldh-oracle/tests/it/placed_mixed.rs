//! Procs placed in their caller (ae7cd7aa) inside the
//! constructs 0f04e071 newly lowers (waiting walks, `every N` with a
//! waiting body) and inside races. Build and agree, or a refusal by name.

use crate::rv114_probes::{agrees_or_is_refused, ticks};

const LOWER: &str = "the backend does not lower";

fn keys(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

/// A `goto` through a placed proc after a wait in a waiting walk.
#[test]
fn goto_through_a_proc_in_a_waiting_walk() {
    agrees_or_is_refused(
        "pmix-walk-goto",
        r#"game T { target: dmg, edition: 1 }
var order: u16 = 0
var t: u8 = 0
proc leave(n: u8) {
  if n > 2 {
    goto U
  }
}
actor K 8x8 {
  id: u8 = 0
}
pool ks: K[4]
scene S {
  every frame { t += 1 }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  spawn K(id: 3) in ks
  loop {
    for k in ks {
      let i = k.id
      order = order *% 5 +% i as u16
      wait 2
      leave(i)
      order += 1
    }
    yield
  }
}
scene U {
  every frame { t += 1 }
  loop { yield }
}
start S
"#,
        &ticks(16),
        LOWER,
    );
}

/// An `emit` through a placed proc in a waiting walk of an actor whose
/// handler kills itself: the walker stops mid-walk.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_emit_killing_the_walker_in_a_waiting_walk() {
    agrees_or_is_refused(
        "pmix-walk-emit-kill",
        r#"game T { target: dmg, edition: 1 }
var order: u16 = 0
var t: u8 = 0
var fin: u8 = 0
proc ring(n: u8) {
  if n == 2 {
    emit boom
  }
}
actor K 8x8 {
  id: u8 = 0
}
pool ks: K[4]
actor W 8x8 {
  on boom { kill }
  loop {
    for k in ks {
      let i = k.id
      order = order *% 5 +% i as u16
      yield
      ring(i)
      order += 1
    }
    yield
  }
}
scene S {
  every frame { t += 1 }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  spawn K(id: 3) in ks
  spawn W
  loop { yield }
}
start S
"#,
        &ticks(16),
        LOWER,
    );
}

/// A placed proc that spawns, in an `every N` body that waits.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_spawn_in_a_waiting_every() {
    agrees_or_is_refused(
        "pmix-every-spawn",
        r#"game T { target: dmg, edition: 1 }
var t: u8 = 0
var live: u8 = 0
var fails: u8 = 0
actor K 8x8 {
  id: u8 = 0
  wait 7
  kill
}
pool ks: K[3]
proc fire(n: u8) {
  spawn K(id: n) in ks else {
    fails += 1
  }
}
scene S {
  every frame {
    t += 1
    live = ks.count
  }
  every 3 {
    fire(t)
    wait 4
    fire(t)
  }
  loop { yield }
}
start S
"#,
        &ticks(30),
        LOWER,
    );
}

/// A placed proc's `suspend` in one race branch, a placed proc's own
/// `kill` in the other.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_suspend_and_kill_in_a_race() {
    agrees_or_is_refused(
        "pmix-race-suspend-kill",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
var fin: u8 = 0
proc hold(n: u8) {
  suspend A {
    a += n
  }
}
proc die(n: u8) {
  if n > 0 {
    kill
  }
}
actor K 8x8 {
  yield
  race {
    hold(5)
    wait 40
  } with {
    wait 3
    die(1)
  } finally {
    fin += 1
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
        LOWER,
    );
}

/// A placed proc with a named `suspend` whose body waits, called inside a
/// race branch the other branch wins by a press.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_waiting_suspend_lost_race() {
    agrees_or_is_refused(
        "pmix-race-suspend-lost",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var now: u8 = 0
var fin: u8 = 0
var after: u8 = 0
proc hold(n: u8) {
  suspend A {
    a += n
  }
}
actor K 8x8 {
  yield
  race {
    suspend A {
      wait 30
    }
  } with {
    wait press a
    hold(2)
    after += 1
  } finally {
    fin += 1
  }
  after += 10
  loop { yield }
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
        &keys(12, r#"[4, ["a"]], [5, []]"#),
        LOWER,
    );
}
