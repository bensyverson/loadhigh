//! Leaf aDB6to: a spawn into a full `recycle` pool on the ROM replaces the
//! pool's oldest member at the statement (04 ▸ 3 ▸ Recycling pools): its
//! generation bumped, a suspension it issued ended, the slot reserved for
//! the new member, and the spawn order kept, as the interpreter does
//! (crates/ldh-interp/src/replaced.rs). Built through gbcli and compared
//! with the interpreter, every tick.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// A pool of 3 filled by the scene at ticks 1 to 3; the first member kills
/// itself at tick 3 and `Gun`, later in the walk, then replaces it (the
/// oldest though killed this tick); the scene replaces the second at tick
/// 5, two at tick 7, then at tick 10 spawns four, the fourth replacing the
/// first of them, reserved that tick; and from tick 11 one a tick, the
/// member made at tick 11 killing itself at tick 13, so phase 5 frees its
/// slot, which tick 14's spawn takes with no replacement. `kept` holds
/// slot 0's member from tick 4, and reads `none` once it is replaced.
const ORDER: &str = r#"game RecycleOrder { target: dmg, edition: 1 }
var k: u8 = 0
var seen: u8 = 0
var lastv: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
  age: u8 = 0
  every frame {
    age += 1
    if (v == 1 || v == 11) && age == 2 { kill }
  }
}
pool sparks: Spark[3] recycle
actor Gun 8x8 {
  every frame {
    if k == 3 { spawn Spark(v: 103) in sparks }
  }
}
fn first_spark() -> Spark? {
  for s in sparks { return s }
  return none
}
proc look() {
  if let h = S.kept {
    seen += 1
    lastv = h.v
  }
}
scene S {
  kept: Spark?
  spawn Gun()
  every frame {
    k += 1
    if k <= 3 || k == 5 || k > 10 { spawn Spark(v: k) in sparks }
    if k == 7 {
      spawn Spark(v: 70) in sparks
      spawn Spark(v: 71) in sparks
    }
    if k == 10 {
      spawn Spark(v: 200) in sparks
      spawn Spark(v: 201) in sparks
      spawn Spark(v: 202) in sparks
      spawn Spark(v: 203) in sparks
    }
    if k == 4 { kept = first_spark() }
    look()
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spawn_into_a_full_recycle_pool_replaces_its_oldest_as_the_interpreter_does() {
    must_agree("recycle-order", ORDER, &ticks(22));
}

/// A full recycling spawn's arguments read the pool's count and a
/// reference to the member it replaces: the interpreter evaluates them
/// after the replacement (ldh-interp lifecycle.rs ▸ spawn_in), when the
/// replaced member is gone and its slot reserved.
const ARGS: &str = r#"game RecycleArgs { target: dmg, edition: 1 }
var k: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
  w: u8 = 0
}
pool sparks: Spark[2] recycle
fn live() -> u8 {
  var n: u8 = 0
  for s in sparks { n += 1 }
  return n
}
scene S {
  every frame {
    k += 1
    if k < 9 { spawn Spark(v: live(), w: k) in sparks }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_full_recycling_spawns_arguments_read_the_pool_after_the_replacement() {
    must_agree("recycle-args", ARGS, &ticks(12));
}

/// A recycling spawn reached from the pool's own kind's code, whose
/// oldest member may be the spawner itself, with its trail running (04 ▸
/// 3, Revision 216): refused by name on the ROM, or agreeing.
const SELF_SPAWN: &str = r#"game RecycleSelf { target: dmg, edition: 1 }
var k: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
  every frame {
    v += 1
    if v == 2 { spawn Spark(v: 50) in sparks }
  }
}
pool sparks: Spark[2] recycle
scene S {
  spawn Spark() in sparks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_recycling_spawn_whose_oldest_may_be_running_agrees_or_is_refused() {
    agrees_or_is_refused(
        "recycle-self",
        SELF_SPAWN,
        &ticks(10),
        "a spawn into a `recycle` pool from code its own members can run",
    );
}

/// A `for` over a full `recycle` pool whose body spawns into it: the first
/// item's spawn replaces that item itself, and so does the second's. (An
/// argument reading the replaced item's field is the interpreter's
/// DeadActor debug check, which the ROM does not make.)
const FOR_BODY: &str = r#"game RecycleFor { target: dmg, edition: 1 }
var k: u8 = 0
var walked: u8 = 0
actor Spark 8x8 {
  v: u8 = 0
}
pool sparks: Spark[2] recycle
scene S {
  every frame {
    k += 1
    if k <= 2 { spawn Spark(v: k) in sparks }
    if k == 4 {
      for s in sparks {
        walked += 1
        let was = s.v
        spawn Spark(v: was + 10) in sparks
      }
    }
  }
  loop { yield }
}
start S
"#;

#[test]
fn a_for_body_spawning_into_its_full_recycle_pool_agrees() {
    must_agree("recycle-for", FOR_BODY, &ticks(7));
}
