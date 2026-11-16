//! Leaf Xzv78R (review rv131): the places a reference to an actor can
//! outlive its actor in, refused by name where an actor can end, since a
//! stored reference has no generation check (patterns.md Errata 39, as
//! corrected; question 710); a statement spawn into a `recycle` pool, whose
//! replacement is not built; and `/` or `%` of a fixed-point value.

use ldh_lower::LowerError;

use crate::support::lower_text;

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

/// A `Shot` kind in a pool, killed at its third tick, and `first_shot`.
const SHOTS: &str = "actor Shot 8x8 {\n  life: u8 = 0\n  every frame {\n    life += 1\n    if life == 3 { kill }\n  }\n}\npool shots: Shot[2]\nfn first_shot() -> Shot? {\n  for s in shots { return s }\n  return none\n}\n";

/// A `var` outlives every scene, so a scene's end leaves its reference
/// stale even in a program with no `kill`.
#[test]
fn a_var_holding_a_reference_in_a_program_with_a_goto_is_refused() {
    refused(
        &format!(
            "{HEAD}var last: Spark? = none\nactor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[1]\nfn first() -> Spark? {{\n  for s in sparks {{ return s }}\n  return none\n}}\nscene S {{\n  spawn Spark() in sparks\n  on press a {{ goto S }}\n  every frame {{ last = first() }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a reference to an actor kept in a `var`",
    );
}

#[test]
fn a_kind_field_holding_a_reference_in_a_program_that_kills_is_refused() {
    refused(
        &format!(
            "{HEAD}{SHOTS}actor Eye 8x8 {{\n  seen: Shot? = none\n  every frame {{ seen = first_shot() }}\n}}\nscene S {{\n  spawn Eye()\n  spawn Shot() in shots\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a reference to an actor kept in an actor's field",
    );
}

#[test]
fn a_record_with_a_reference_in_a_scene_field_in_a_program_that_kills_is_refused() {
    refused(
        &format!(
            "{HEAD}record Hold {{ who: Shot?, n: u8 }}\n{SHOTS}scene S {{\n  h: Hold\n  spawn Shot() in shots\n  every frame {{ h = Hold(who: first_shot(), n: 1) }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a reference to an actor kept in a scene field",
    );
}

#[test]
fn a_ring_of_references_in_a_program_that_kills_is_refused() {
    refused(
        &format!(
            "{HEAD}{SHOTS}var got: u8 = 0\nproc take() {{\n  let s = S.seen.pop() else {{ return }}\n  if let x = s {{ got = x.life }}\n}}\nscene S {{\n  seen: ring<Shot?, 2>\n  spawn Shot() in shots\n  every frame {{\n    seen.push(first_shot())\n    take()\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a reference to an actor kept in a scene field",
    );
}

/// Where no actor can end before its scene does, a scene field's
/// reference cannot go stale, and it still lowers.
#[test]
fn a_scene_field_reference_where_no_actor_ends_lowers() {
    let text = format!(
        "{HEAD}var n: u8 = 0\nactor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[1]\nfn first() -> Spark? {{\n  for s in sparks {{ return s }}\n  return none\n}}\nproc look() {{\n  if let s = S.last {{ n = s.v }}\n}}\nscene S {{\n  last: Spark?\n  spawn Spark(v: 3) in sparks\n  on press a {{ goto S }}\n  every frame {{\n    last = first()\n    look()\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    if let Err(e) = lower_text("p", &text) {
        panic!("refused: {e}");
    }
}

/// 04 ▸ 3's replacement of a full pool's oldest member (its `finally`
/// bodies, its generation, the spawn order) is not built on the ROM.
#[test]
fn a_statement_spawn_into_a_recycle_pool_is_refused() {
    refused(
        &format!(
            "{HEAD}actor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[1] recycle\nscene S {{\n  every frame {{ spawn Spark() in sparks }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a spawn into a `recycle` pool",
    );
}

/// A `recycle` pool ends actors with no `kill` statement, so a task's
/// reference across its waits is refused in a program that has one.
#[test]
fn a_task_holding_a_reference_in_a_program_with_a_recycle_pool_is_refused() {
    refused(
        &format!(
            "{HEAD}var n: u8 = 0\nactor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[1] recycle\nactor M 8x8 {{ v: u8 = 2 }}\npool ms: M[1]\nfn first() -> M? {{\n  for m in ms {{ return m }}\n  return none\n}}\ntask watch(m: M?) {{\n  wait 2\n  if let x = m {{ n = x.v }}\n}}\nscene S {{\n  spawn M() in ms\n  await watch(first())\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a task holding a reference to an actor",
    );
}

/// `holds_ref` looks into a record local's leaves, not only a local's
/// own type.
#[test]
fn a_task_holding_a_reference_in_a_record_local_is_refused() {
    refused(
        &format!(
            "{HEAD}record Hold {{ who: Shot?, n: u8 }}\nrecord Outer {{ h: Hold }}\nvar seen: u8 = 0\n{SHOTS}task watch() {{\n  let o = Outer(h: Hold(who: first_shot(), n: 1))\n  wait 4\n  if o.h.who != none {{ seen += 1 }}\n}}\nscene S {{\n  spawn Shot() in shots\n  await watch()\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a task holding a reference to an actor",
    );
}

/// `fx` and `px` division (04 §6: the dividend shifted by its fraction
/// bits) has no row in ldh-gb.
#[test]
fn a_fixed_point_division_is_refused() {
    refused(
        &format!(
            "{HEAD}var a: fx = 1.5\nvar b: fx = 0.5\nscene S {{\n  every frame {{ a = a / b }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "`/` or `%` of a fixed-point value",
    );
}
