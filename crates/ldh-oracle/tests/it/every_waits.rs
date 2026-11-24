//! `every N` whose body waits (0f04e071): its exits and
//! its phase.

use crate::rv114_probes::{agrees_or_is_refused, ticks};

const LOWER: &str = "the backend does not lower";

fn keys(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

/// A `return` after a wait in an `every` body, on some firings only, and
/// a press that a firing's body waits for across several periods.
#[test]
fn every_body_returns_after_a_wait() {
    agrees_or_is_refused(
        "evw-every-return",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var t: u8 = 0
scene S {
  every frame { t += 1 }
  every 4 {
    a += 1
    wait 2
    if a % 2 == 0 {
      return
    }
    a += 10
    wait 3
    a += 100
  }
  every 2 {
    b += 1
    wait press a
    b += 10
    wait 1
  }
  loop { yield }
}
start S
"#,
        &keys(30, r#"[9, ["a"]], [10, []], [17, ["a"]], [21, []]"#),
        LOWER,
    );
}

/// A pooled actor's `every` whose body waits, members spawned at
/// different ticks, one killed mid-body and its slot spawned into again
/// at once (next tick).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_body_waits_in_pooled_members_respawned() {
    agrees_or_is_refused(
        "evw-every-pool",
        r#"game T { target: dmg, edition: 1 }
var a: u16 = 0
var t: u8 = 0
actor E 8x8 {
  id: u8 = 0
  every 3 {
    a = a *% 3 +% id as u16
    wait 4
    a += 1
  }
}
pool es: E[2]
scene S {
  every frame { t += 1 }
  spawn E(id: 1) in es
  wait 1
  spawn E(id: 2) in es
  wait 4
  for e in es {
    if e.id == 1 {
      kill e
    }
  }
  yield
  spawn E(id: 5) in es
  loop { yield }
}
start S
"#,
        &ticks(30),
        LOWER,
    );
}

/// An `every 300` (a two-byte phase) whose body waits, run long enough to
/// fire twice.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_wide_twice() {
    agrees_or_is_refused(
        "evw-every-wide",
        r#"game T { target: dmg, edition: 1 }
var a: u8 = 0
var t: u16 = 0
scene S {
  every frame { t += 1 }
  every 300 {
    a += 1
    wait 2
    a += 10
  }
  loop { yield }
}
start S
"#,
        &ticks(610),
        LOWER,
    );
}
