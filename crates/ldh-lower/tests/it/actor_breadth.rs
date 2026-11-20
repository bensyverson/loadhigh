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

/// The names of the program's scripts and routines.
fn code_names(p: &ldh_ir::lir::Program) -> Vec<String> {
    p.scripts
        .iter()
        .map(|s| s.name.clone())
        .chain(p.routines.iter().map(|r| r.name.clone()))
        .collect()
}

/// Question 810 (b): a kind no scene can spawn is dead code, which the
/// lowering leaves out (it refused it by name, 2YA2NC; before that an
/// internal error). Here no scene at all: D-DEFAULT-SPAWNS-OWN-KIND's
/// fixed example without its scene.
#[test]
fn a_program_with_no_scene_builds_without_its_kinds_code() {
    let p = lower_text(
        "p",
        "actor Shot 8x8 {
  ammo: u8 = 1
  if ammo > 0 { spawn Shot(ammo: ammo - 1) in shots }
}
pool shots: Shot[4]
",
    )
    .expect("builds");
    assert!(p.scenes.is_empty());
    assert_eq!(code_names(&p), Vec::<String>::new());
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

/// The same with a scene that never spawns into the pool: the scene's
/// code is built, the kind's left out, and so is the code of a kind only
/// it spawns and a proc only they call.
#[test]
fn a_kind_the_scene_never_spawns_is_left_out() {
    let p = lower_text(
        "p",
        "game T { target: dmg, edition: 1 }
var n: u8 = 0
actor Shot 8x8 {
  ammo: u8 = 1
  if ammo > 0 { spawn Shot(ammo: ammo - 1) in shots }
  spawn Spark
}
proc burst() {
  n += 2
  spawn Spark
}
actor Spark 8x8 {
  burst()
  wait 1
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
    )
    .expect("builds");
    assert_eq!(code_names(&p), ["S.main"]);
    assert!(p.groups.is_empty(), "no slot group: {:?}", p.groups.len());
}
