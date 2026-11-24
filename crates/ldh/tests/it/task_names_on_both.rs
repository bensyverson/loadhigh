//! The names a task body holds, on both machines (review rv272 M1; leaf
//! tGcOM4). A task's `finally` reads the locals of its own body: a `let o
//! = spawn K else` it holds names K's one slot, not a frame slot nothing
//! wrote, and a task's slot numbers are not the awaiting scene's (`let o
//! = spawn K else` there is slot 0 too). Each
//! case runs its test on both machines and asserts they agree. They need
//! gbcli: without one a case says so and passes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

fn scratch(name: &str, game: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("task-names-on-both")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".gbcli")).unwrap();
    fs::write(dir.join("g.ldh"), game).unwrap();
    dir
}

/// Runs `source`'s test on both machines and asserts they agree.
#[track_caller]
fn passes_on_both(name: &str, source: &str) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = scratch(name, source);
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(["test", "g.ldh", "--on", "both"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("interp: pass, rom: pass"), "{text}");
}

/// The task's `finally` reads the actor its body spawned.
const OWN_SPAWN: &str = "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
var seen: u8 = 0
task fight() {
  let o = spawn Orc(pos: (4, 4)) else { return }
  race {
    wait 3
  } with {
    wait 6
  } finally { seen = o.hp + 10 }
}
scene S {
  await fight()
  loop { yield }
}
start S
test T \"the finally reads the task's own spawn local\" in S {
  tick 12
  expect seen == 11
}
";

#[test]
fn a_tasks_finally_reads_the_actor_its_body_spawned() {
    passes_on_both("own-spawn", OWN_SPAWN);
}

/// The same `finally` of a `par`.
#[test]
fn a_par_finally_in_a_task_reads_its_spawn_local() {
    passes_on_both(
        "par",
        "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
var seen: u8 = 0
task fight() {
  let o = spawn Orc(pos: (4, 4)) else { return }
  par {
    wait 3
  } with {
    wait 6
  } finally { seen = o.hp + 10 }
}
scene S {
  await fight()
  loop { yield }
}
start S
test T \"t\" in S {
  tick 12
  expect seen == 11
}
",
    );
}

/// The race is aborted by the scene's: the task's `finally` runs from the
/// abort of its trail, which holds the task's frame.
#[test]
fn an_aborted_tasks_finally_reads_its_spawn_local() {
    passes_on_both(
        "aborted",
        "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
var seen: u8 = 0
task fight() {
  let o = spawn Orc(pos: (4, 4)) else { return }
  race {
    wait 50
  } with {
    wait 60
  } finally { seen = o.hp + 10 }
}
scene S {
  race {
    await fight()
  } with {
    wait 5
  }
  loop { yield }
}
start S
test T \"t\" in S {
  tick 12
  expect seen == 11
}
",
    );
}

/// A task's own spawn local is the one beside a plain local: the
/// `finally` reads both.
#[test]
fn a_tasks_finally_reads_a_spawn_local_and_a_plain_one() {
    passes_on_both(
        "both-kinds",
        "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
var seen: u8 = 0
task fight() {
  let n: u8 = 5
  let o = spawn Orc(pos: (4, 4)) else { return }
  race {
    wait 3
  } with {
    wait 6
  } finally { seen = o.hp + n }
}
scene S {
  await fight()
  loop { yield }
}
start S
test T \"t\" in S {
  tick 12
  expect seen == 6
}
",
    );
}

/// The scene's `let o = spawn Orc else` is slot 0, and so is the task's
/// `b`: the task's `finally` hurts the actor it was handed, not the
/// scene's Orc (the names of the awaiting code are not the body's).
#[test]
fn a_task_finally_hurts_the_actor_it_is_handed_not_a_scene_local_of_its_slot() {
    passes_on_both(
        "collision",
        "game G { target: dmg, edition: 1 }
protocol Hurt { hp: u8 }
actor Orc: Hurt 8x8 { hp: u8 = 1 }
actor Imp: Hurt 8x8 { hp: u8 = 2 }
task hit(w: Hurt?) {
  if let b = w {
    race {
      wait 1
    } with {
      wait 3
    } finally { b.hp = 5 }
  }
}
scene S {
  let o = spawn Orc(pos: (4, 4)) else { goto S }
  let i = spawn Imp(pos: (8, 4)) else { goto S }
  await hit(i)
  loop { yield }
}
start S
test T \"the imp is hurt and the orc is not\" in S {
  tick 8
  expect Imp.hp == 5
  expect Orc.hp == 1
}
",
    );
}

/// The scene's race ends the task's, so its `finally` runs from the abort
/// of the trail, lowered beside the scene's own names (`o` is slot 0 there
/// too): it hurts the imp it was handed.
#[test]
fn an_aborted_task_finally_hurts_the_actor_it_is_handed_not_a_scene_local_of_its_slot() {
    passes_on_both(
        "aborted-collision",
        "game G { target: dmg, edition: 1 }
protocol Hurt { hp: u8 }
actor Orc: Hurt 8x8 { hp: u8 = 1 }
actor Imp: Hurt 8x8 { hp: u8 = 2 }
task hit(w: Hurt?) {
  if let b = w {
    race {
      wait 50
    } with {
      wait 60
    } finally { b.hp = 5 }
  }
}
scene S {
  let o = spawn Orc(pos: (4, 4)) else { goto S }
  let i = spawn Imp(pos: (8, 4)) else { goto S }
  race {
    await hit(i)
  } with {
    wait 3
  }
  loop { yield }
}
start S
test T \"the imp is hurt and the orc is not\" in S {
  tick 8
  expect Imp.hp == 5
  expect Orc.hp == 1
}
",
    );
}

/// Both at once: the task spawns its own Imp (slot 0 of its body) while
/// the scene's `o` is an Orc in slot 0: the `finally` reads the task's.
#[test]
fn a_task_finally_reads_its_own_spawn_not_the_scenes_of_that_slot() {
    passes_on_both(
        "own-vs-scene",
        "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
actor Imp 8x8 { hp: u8 = 4 }
var seen: u8 = 0
task fight() {
  let m = spawn Imp(pos: (4, 4)) else { return }
  race {
    wait 3
  } with {
    wait 6
  } finally { seen = m.hp + 10 }
}
scene S {
  let o = spawn Orc(pos: (9, 9)) else { goto S }
  await fight()
  seen += o.hp
  loop { yield }
}
start S
test T \"t\" in S {
  tick 12
  expect seen == 15
}
",
    );
}

// ---- the body's names, not the caller's, outside a `finally` too --------------

/// A task that keeps a plain local across a wait, awaited twice, hurting
/// the actor it is handed (slot 0 of the scene is its `o`).
#[test]
fn a_task_awaited_twice_keeps_its_local_beside_a_scene_spawn_local() {
    passes_on_both(
        "twice",
        "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
var seen: u8 = 0
task bump(w: Orc?) {
  let q = 2
  wait 1
  if let b = w { b.hp += q }
}
scene S {
  let o = spawn Orc(pos: (4, 4)) else { goto S }
  await bump(o)
  await bump(o)
  seen = Orc.hp
  loop { yield }
}
start S
test T \"t\" in S {
  tick 6
  expect seen == 5
}
",
    );
}

/// A `par` branch of a task reads the task's own spawn local across waits.
#[test]
fn a_tasks_par_branch_reads_its_own_spawn_local_across_waits() {
    passes_on_both(
        "par-branch",
        "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
var seen: u8 = 0
task fight() {
  let o = spawn Orc(pos: (4, 4)) else { return }
  par {
    wait 3
    seen += o.hp + 10
  } with {
    wait 6
    o.hp = 9
  }
  seen += o.hp
}
scene S {
  await fight()
  loop { yield }
}
start S
test T \"t\" in S {
  tick 12
  expect seen == 20
}
",
    );
}

/// Two tasks, each numbering its locals from 0, beside two scene spawn
/// locals of those slots.
#[test]
fn two_tasks_and_two_scene_spawn_locals_keep_their_own_names() {
    passes_on_both(
        "two-tasks",
        "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
actor Bat 8x8 { hp: u8 = 4 }
actor Imp 8x8 { hp: u8 = 1 }
var seen: u8 = 0
task a(w: Bat?) {
  let o = spawn Imp(pos: (4, 4)) else { return }
  wait 1
  if let b = w { seen += b.hp }
  seen += o.hp
}
task b() {
  let n = 3
  wait 1
  seen += n
}
scene S {
  let bat = spawn Bat(pos: (9, 9)) else { goto S }
  let orc = spawn Orc(pos: (4, 4)) else { goto S }
  await a(bat)
  await b()
  seen += orc.hp
  loop { yield }
}
start S
test T \"t\" in S {
  tick 12
  expect seen == 9
}
",
    );
}

/// A `finally` in a `for` body reads the loop's counter.
#[test]
fn a_tasks_finally_in_a_range_for_reads_its_loop_counter() {
    passes_on_both(
        "for-item",
        "game G { target: dmg, edition: 1 }
var seen: u8 = 0
task loopy() {
  for x in 0..3 {
    race {
      wait 1
    } with {
      wait 6
    } finally { seen += x + 1 }
  }
}
scene S {
  await loopy()
  loop { yield }
}
start S
test T \"t\" in S {
  tick 12
  expect seen == 6
}
",
    );
}
