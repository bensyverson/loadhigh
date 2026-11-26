//! Leaf dgUmo2 (question 809 (a), rulings ▸ Hundred-ninth round 5): an
//! `every N` whose body waits, and a wait inside a `for` over a pool or a
//! protocol, on the ROM. The `every` keeps its phase in a hidden counter
//! of its owner's (repeats.rs ▸ Phase), taken down at each of its turns,
//! busy or idle, and a firing due while the body waits is dropped (04
//! §3). The walk parks its cursor in its owner's storage at the wait and
//! takes it up again at the resume, visiting only the members live at
//! its entry (ldh-interp exec.rs ▸ for_step). Built through gbcli and
//! compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

fn keys(ticks: u32, keys: &str) -> String {
    format!(r#"{{"ticks": {ticks}, "keys": [{keys}], "pokes": []}}"#)
}

/// A body longer than its period (the firings due while it waits are
/// dropped, the phase kept), one shorter, a guarded one, and one whose
/// body waits for a button.
const EVERY: &str = r#"game EveryWaits { target: dmg, edition: 1 }
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var d: u8 = 0
var e: u8 = 0
var g: bool = false
var t: u8 = 0
scene S {
  every frame { t += 1 }
  every 4 {
    a += 1
    wait 6
    a += 10
  }
  every 5 {
    yield
    b += 1
  }
  every 3 when g {
    c += 1
    wait 1
    g = false
  }
  every 7 {
    d += 1
    wait press a
    e += 1
  }
  loop {
    wait 10
    g = true
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_every_whose_body_waits_keeps_its_phase() {
    must_agree(
        "walks-every",
        EVERY,
        &keys(60, r#"[12, ["a"]], [13, []], [30, ["a"]], [31, []]"#),
    );
}

/// Each slot of a pool keeps its own phase; a member killed while its
/// body waits, and a spawn into its slot after, which starts its phase
/// afresh; a `goto` while the scene's own body waits, and the scene run
/// again.
const EVERY_OWNERS: &str = r#"game EveryOwners { target: dmg, edition: 1 }
var n: u16 = 0
var s: u8 = 0
var laps: u8 = 0
actor K 8x8 {
  id: u8 = 0
  every 3 {
    n += id as u16
    wait 4
    n += 100
  }
  on press b { if id == 1 { kill } }
}
pool ks: K[3]
scene S {
  every 5 {
    s += 1
    wait 2
    s += 10
  }
  spawn K(id: 1) in ks
  wait 2
  spawn K(id: 2) in ks
  wait 20
  spawn K(id: 4) in ks
  wait 9
  laps += 1
  if laps < 2 { goto T }
  loop { yield }
}
scene T {
  wait 3
  goto S
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_phases_per_slot_across_kills_spawns_and_scene_changes() {
    must_agree(
        "walks-every-owners",
        EVERY_OWNERS,
        &keys(90, r#"[9, ["b"]], [10, []]"#),
    );
}

/// An `every` past 254 ticks keeps a two-byte phase.
const EVERY_WIDE: &str = r#"game EveryWide { target: dmg, edition: 1 }
var a: u8 = 0
scene S {
  every 260 {
    a += 1
    wait 3
    a += 10
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_wide_every_whose_body_waits() {
    must_agree("walks-every-wide", EVERY_WIDE, &ticks(540));
}

/// A `recycle` pool's spawn replaces its oldest member while that
/// member's `every` body waits: the new member's phase starts afresh.
const EVERY_RECYCLED: &str = r#"game EveryRecycled { target: dmg, edition: 1 }
var n: u16 = 0
actor R 8x8 {
  id: u8 = 0
  every 4 {
    n = n *% 3 +% id as u16
    wait 3
    n += 1
  }
}
pool rs: R[2] recycle
scene S {
  spawn R(id: 1) in rs
  wait 3
  spawn R(id: 2) in rs
  wait 6
  spawn R(id: 3) in rs
  wait 5
  spawn R(id: 4) in rs
  loop { yield }
}
start S
"#;

#[test]
fn a_recycled_member_starts_its_every_phase_afresh() {
    must_agree("walks-every-recycled", EVERY_RECYCLED, &ticks(30));
}

/// A walk over a pool whose body waits: each member visited in slot
/// order across ticks, the walk's state in the scene's bytes; a member
/// spawned while the walk waits is not visited (it was not live at the
/// walk's entry), one killed while it waits is skipped, and its slot
/// spawned into again is skipped too; `wait until`, `yield` and a press
/// in the body, and a `break` after a wait. The checker keeps the body
/// from reading the item after a wait (D-REF-ACROSS-WAIT).
const WALK: &str = r#"game WalkWaits { target: dmg, edition: 1 }
var order: u16 = 0
var laps: u8 = 0
var t: u8 = 0
actor K 8x8 {
  id: u8 = 0
  hp: u8 = 0
  on press b { if id == 3 { kill } }
}
pool ks: K[4]
scene S {
  every frame { t += 1 }
  on press select { spawn K(id: 7) in ks }
  on press start { spawn K(id: 8) in ks }
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  spawn K(id: 3) in ks
  loop {
    for k in ks {
      order = order *% 5 +% k.id as u16
      k.hp += 1
      wait 2
      if laps == 1 {
        wait until t % 4 == 0
      } else {
        yield
      }
      if laps == 3 && t > 50 {
        wait press a
        break
      }
    }
    laps += 1
    if laps == 1 {
      spawn K(id: 5) in ks
    }
    if laps == 2 {
      spawn K(id: 6) in ks
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_over_a_pool_whose_body_waits() {
    must_agree(
        "walks-pool",
        WALK,
        &keys(
            70,
            r#"[1, ["b"]], [2, ["select"]], [3, []], [22, ["start"]], [23, []], [60, ["a"]], [61, []]"#,
        ),
    );
}

/// A walk over a protocol whose body waits, from a pooled kind's script:
/// each walker parks in its own slot's bytes; the conforming kinds'
/// groups are snapshotted together at the walk's entry, so a member
/// spawned into the second group while the first group's walk waits is
/// not visited.
const PROTOCOL: &str = r#"game WalkProtocol { target: dmg, edition: 1 }
var seen: u16 = 0
protocol Mark { tag: u8 }
actor A: Mark 8x8 {
  tag: u8 = 1
}
actor B: Mark 8x8 {
  tag: u8 = 2
}
actor W 8x8 {
  id: u8 = 0
  loop {
    for m in Mark {
      seen = seen *% 7 +% m.tag as u16 +% id as u16
      wait 3
    }
    yield
  }
}
pool aps: A[2]
pool bs: B[2]
pool ws: W[2]
scene S {
  spawn A in aps
  spawn B in bs
  spawn W(id: 10) in ws
  wait 1
  spawn W(id: 20) in ws
  wait 2
  spawn B in bs
  spawn A in aps
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_over_a_protocol_whose_body_waits_in_a_pooled_kind() {
    must_agree("walks-protocol", PROTOCOL, &ticks(40));
}
