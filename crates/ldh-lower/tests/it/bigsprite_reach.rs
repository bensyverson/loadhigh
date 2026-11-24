//! What the rogue's lair on `std.bigsprite` met in the backend (leaf
//! tGcOM4): a scene-local actor handed to an optional-reference
//! parameter, a task's map parameter in a game with a second `ram` map,
//! and the static frames of callables nothing calls.

use ldh_ir::lir;
use ldh_lower::LowerError;

use crate::support::lower_text;

fn refusal(text: &str) -> String {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => what,
        other => panic!("not refused: {other:?}"),
    }
}

fn names(p: &lir::Program) -> Vec<&str> {
    p.memory.symbols.iter().map(|s| s.name.as_str()).collect()
}

// ---- a scene-local actor into an optional-reference parameter ------------------

/// `let o = spawn Orc(..) else { .. }` names a single kind's one slot;
/// the callee's parameter holds its address.
fn local_into(callee: &str, call: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}
protocol Hurt {{ hp: u8 }}
actor Orc: Hurt 8x8 {{ hp: u8 = 1 }}
{callee}
scene S {{
  let o = spawn Orc(pos: (4, 4)) else {{ goto S }}
  {call}
  loop {{ yield }}
}}
start S
"
    )
}

#[test]
fn a_scene_local_actor_goes_to_a_task_parameter_that_may_be_none() {
    let src = local_into(
        "task t1(w: Orc?) {\n  if let b = w { b.hp = 3 }\n  yield\n}",
        "await t1(o)",
    );
    lower_text("p", &src).expect("lowers");
}

#[test]
fn a_scene_local_actor_goes_to_a_proc_parameter_that_may_be_none() {
    let src = local_into(
        "proc p1(w: Orc?) {\n  if let b = w { b.hp = 3 }\n}",
        "p1(o)",
    );
    lower_text("p", &src).expect("lowers");
}

#[test]
fn a_scene_local_actor_goes_to_a_protocol_parameter_that_may_be_none() {
    let src = local_into(
        "task t1(w: Hurt?) {\n  if let b = w { b.hp = 3 }\n  yield\n}",
        "await t1(o)",
    );
    lower_text("p", &src).expect("lowers");
}

#[test]
fn the_address_a_local_hands_over_is_its_kinds_one_slot() {
    let src = local_into(
        "proc p1(w: Orc?) {\n  if let b = w { b.hp = 3 }\n}",
        "p1(o)",
    );
    let p = lower_text("p", &src).expect("lowers");
    let handed: Vec<u16> = p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            lir::Op::Addr {
                of: lir::Operand::Abs { address, .. },
                ..
            } => Some(*address),
            _ => None,
        })
        .collect();
    assert_eq!(p.groups.len(), 1);
    assert_eq!(handed, p.groups[0].slots, "the one slot's address");
}

#[test]
fn a_non_optional_local_still_goes_to_a_plain_actor_parameter() {
    let src = local_into("task t1(w: Orc) {\n  w.hp = 3\n  yield\n}", "await t1(o)");
    lower_text("p", &src).expect("lowers");
}

#[test]
fn a_local_of_a_pooled_kind_is_still_refused() {
    let src = "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
pool orcs: Orc[2]
proc p1(w: Orc?) {
  if let b = w { b.hp = 3 }
}
scene S {
  let o = spawn Orc(pos: (4, 4)) in orcs else { goto S }
  p1(o)
  loop { yield }
}
start S
";
    refusal(src);
}

/// A scene's `let o = spawn K(..) else { .. }` names K's one slot only in
/// the scene's own code: a task inlined there numbers its locals from 0
/// again, so its binder `b` must not read as the scene's `o`.
const TWO_KINDS: &str = "game G { target: dmg, edition: 1 }
protocol Hurt { hp: u8 }
actor Orc: Hurt 8x8 { hp: u8 = 1 }
actor Imp: Hurt 8x8 { hp: u8 = 2 }
task hit(w: Hurt?) {
  if let b = w { b.hp = 5 }
  yield
}
scene S {
  let o = spawn Orc(pos: (4, 4)) else { goto S }
  let i = spawn Imp(pos: (8, 4)) else { goto S }
  await hit(i)
  loop { yield }
}
start S
";

#[test]
fn a_tasks_local_is_not_taken_for_a_scene_local_of_the_same_slot() {
    let p = lower_text("p", TWO_KINDS).expect("lowers");
    // Orc's `hp` is the first field after the actor base (14 bytes).
    let orc_hp = p.groups[0].slots[0] + 14;
    let written: Vec<u16> = p
        .scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .filter_map(|op| match op {
            lir::Op::Copy {
                dst: lir::Operand::Abs { address, .. },
                ..
            } => Some(*address),
            _ => None,
        })
        .collect();
    assert!(
        !written.contains(&orc_hp),
        "the task wrote the Orc's hp at {orc_hp:#06x}: {written:x?}"
    );
}

// ---- a task's map parameter ------------------------------------------------------

const TWO_MAPS: &str = "game G { target: dmg, edition: 1 }
tiles t (empty, wall)
map lair cell 16 tiles t ram legend { '.': empty, '#': wall } \"\"\"
..#
\"\"\"
map world cell 16 tiles t ram legend { '.': empty, '#': wall } \"\"\"
.#.
\"\"\"
";

fn task_of(call: &str) -> String {
    format!(
        "{TWO_MAPS}proc mend(level: map, x: u8) {{ repaint(level, x as i16, 0) }}
task fix(level: map, x: u8) {{
  mend(level, x)
  yield
  repaint(level, x as i16, 0)
}}
scene Lair {{
  map lair
  {call}
  loop {{ yield }}
}}
scene World {{
  map world
  loop {{ yield }}
}}
start Lair
"
    )
}

#[test]
fn a_task_over_the_map_its_scene_shows_lowers_beside_another_ram_map() {
    lower_text("p", &task_of("await fix(lair, 1)")).expect("lowers");
}

#[test]
fn a_task_over_the_scenes_own_map_lowers_through_the_map_built_in() {
    lower_text("p", &task_of("await fix(map, 1)")).expect("lowers");
}

#[test]
fn a_task_passed_on_to_a_task_keeps_its_map() {
    let src = format!(
        "{TWO_MAPS}task inner(level: map) {{
  repaint(level, 1, 0)
  yield
}}
task outer(level: map) {{
  await inner(level)
}}
scene Lair {{
  map lair
  await outer(lair)
  loop {{ yield }}
}}
scene World {{
  map world
  loop {{ yield }}
}}
start Lair
"
    );
    lower_text("p", &src).expect("lowers");
}

#[test]
fn a_task_over_a_map_its_scene_does_not_show_is_still_refused() {
    let what = refusal(&task_of("await fix(world, 1)"));
    assert!(
        what.contains("`ram` map `world`") && what.contains("does not show it"),
        "{what}"
    );
}

#[test]
fn a_task_called_with_two_maps_is_refused_for_the_one_the_scene_does_not_show() {
    let src = task_of("await fix(lair, 1)\n  await fix(world, 1)");
    let what = refusal(&src);
    assert!(what.contains("`ram` map `world`"), "{what}");
}

#[test]
fn a_task_over_a_map_held_in_a_var_still_names_any_map_of_its_tileset() {
    let src =
        task_of("await fix(kept, 1)").replace("scene Lair {", "var kept: map = lair\nscene Lair {");
    let what = refusal(&src);
    assert!(what.contains("through a map value"), "{what}");
}

#[test]
fn a_task_awaited_from_two_places_over_the_shown_map_lowers() {
    // Enough repeats to cross the sharing threshold (shares.rs).
    let calls = "await fix(lair, 1)\n  ".repeat(12);
    lower_text("p", &task_of(&calls)).expect("lowers");
}

// ---- the frames of callables nothing calls --------------------------------------

const LIBRARY: &str = "game G { target: dmg, edition: 1 }
use std.grid { Cell }
use std.bigsprite { Big }
scene S { loop { yield } }
start S
";

#[test]
fn an_imported_module_no_code_calls_has_no_static_frames() {
    let p = lower_text("p", LIBRARY).expect("lowers");
    let frames: Vec<&str> = names(&p)
        .into_iter()
        .filter(|n| n.starts_with("wFr"))
        .collect();
    assert!(frames.is_empty(), "{frames:?}");
}

#[test]
fn a_called_callable_and_what_it_calls_keep_their_frames() {
    let src = "game G { target: dmg, edition: 1 }
fn twice(x: u8) -> u8 { return x * 2 }
fn quad(x: u8) -> u8 { return twice(twice(x)) }
fn unused(x: u8) -> u8 { return x + 1 }
var out: u8 = 0
scene S {
  out = quad(3)
  loop { yield }
}
start S
";
    let p = lower_text("p", src).expect("lowers");
    let frames: Vec<&str> = names(&p)
        .into_iter()
        .filter(|n| n.starts_with("wFr"))
        .collect();
    assert!(frames.iter().any(|n| n.ends_with("_quad")), "{frames:?}");
    assert!(frames.iter().any(|n| n.ends_with("_twice")), "{frames:?}");
    assert!(!frames.iter().any(|n| n.ends_with("_unused")), "{frames:?}");
}

#[test]
fn a_callable_reached_only_from_a_field_default_keeps_its_frame() {
    let src = "game G { target: dmg, edition: 1 }
fn start_hp(x: u8) -> u8 { return x + 3 }
actor Orc 8x8 { hp: u8 = start_hp(2) }
scene S {
  spawn Orc(pos: (4, 4))
  loop { yield }
}
start S
";
    let p = lower_text("p", src).expect("lowers");
    assert!(
        names(&p).iter().any(|n| n.ends_with("_start_hp")),
        "{:?}",
        names(&p)
    );
}

#[test]
fn a_callable_reached_only_from_a_var_start_keeps_its_frame() {
    let src = "game G { target: dmg, edition: 1 }
fn seed(x: u8) -> u8 { return x + 3 }
var v: u8 = seed(2)
scene S { loop { yield } }
start S
";
    let p = lower_text("p", src).expect("lowers");
    assert!(
        names(&p).iter().any(|n| n.ends_with("_seed")),
        "{:?}",
        names(&p)
    );
}

// ---- a task's spawn local read as a value --------------------------------------

/// A task's `let o = spawn Orc(..) else` names the kind's one slot and
/// writes no frame slot, so copying it into another local (`let p = o`)
/// would read a slot nothing wrote: the build refuses it, as in a scene
/// (review rv272 M3).
#[test]
fn a_tasks_spawn_local_copied_into_another_local_is_refused() {
    let src = "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
var seen: u8 = 0
task look() {
  let o = spawn Orc(pos: (4, 4)) else { return }
  let p: Orc? = o
  if let b = p { seen = b.hp }
  yield
}
scene S {
  await look()
  loop { yield }
}
start S
";
    let what = refusal(src);
    assert!(what.contains("spawn K else"), "{what}");
}

#[test]
fn a_tasks_spawn_local_still_goes_to_a_call_and_to_field_reads() {
    let src = "game G { target: dmg, edition: 1 }
actor Orc 8x8 { hp: u8 = 1 }
var seen: u8 = 0
task bump(w: Orc?) {
  wait 1
  if let b = w { b.hp += 2 }
}
task look() {
  let o = spawn Orc(pos: (4, 4)) else { return }
  await bump(o)
  seen = o.hp
}
scene S {
  await look()
  loop { yield }
}
start S
";
    lower_text("p", src).expect("lowers");
}
