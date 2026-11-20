//! Leaves 2pEmZm and 2YA2NC: the actor-model forms the lowering builds
//! or refuses by name. ldh-oracle's lang_actors.rs compares the built
//! ROMs with the interpreter.

use ldh_lower::LowerError;

use crate::support::lower_text;

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

/// 2YA2NC: a kind whose code spawns into a pool that no scene holds
/// (here no scene at all) never runs; it was an internal error.
#[test]
fn a_spawn_into_a_pool_no_scene_holds_is_refused_by_name() {
    refused(
        "actor Shot 8x8 {
  ammo: u8 = 1
  if ammo > 0 { spawn Shot(ammo: ammo - 1) in shots }
}
pool shots: Shot[4]
",
        "a spawn into a pool no scene holds",
    );
}

/// A `kill` in a routine whose callers include an actor the victim's type
/// can name: the interpreter stops the caller inside the call, which K1's
/// routine, returning to its caller, cannot.
#[test]
fn a_kill_in_a_proc_that_can_name_its_caller_is_refused_by_name() {
    refused(
        "game T { target: dmg, edition: 1 }
var after: u8 = 0
var v: u8 = 0
proc zap(e: E) -> u8 {
  kill e
  return 1
}
actor E 8x8 {
  every frame {
    v = zap(self)
    after = 1
  }
}
scene S {
  spawn E
  loop { yield }
}
start S
",
        "a `kill` in a proc or fn that can name its caller's own actor",
    );
}

/// The same with a scene that never spawns into the pool.
#[test]
fn a_spawn_into_a_pool_the_scene_never_holds_is_refused_by_name() {
    refused(
        "game T { target: dmg, edition: 1 }
var n: u8 = 0
actor Shot 8x8 {
  ammo: u8 = 1
  if ammo > 0 { spawn Shot(ammo: ammo - 1) in shots }
}
pool shots: Shot[4]
scene S {
  loop {
    n += 1
    yield
  }
}
start S
",
        "a spawn into a pool no scene holds",
    );
}
