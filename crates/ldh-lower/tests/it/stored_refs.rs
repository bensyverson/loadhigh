//! Question 710 (a), ruled 2026-11-15 (rulings ▸ Ninety-sixth round 6):
//! in a program where an actor can end (a `kill`, a `recycle` pool), a
//! stored reference keeps its slot's address and the generation it saw,
//! three bytes, so the places review rv131 F2 refused lower (patterns.md
//! Errata 61); a program where none can end keeps the two-byte address.
//! The ROM's agreement is ldh-oracle's stored_refs.rs.

use ldh_ir::lir;
use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

/// A `Shot` kind in a pool, killed at its third tick, and `first_shot`.
const SHOTS: &str = "actor Shot 8x8 {\n  life: u8 = 0\n  every frame {\n    life += 1\n    if life == 3 { kill }\n  }\n}\npool shots: Shot[2]\nfn first_shot() -> Shot? {\n  for s in shots { return s }\n  return none\n}\n";

/// The same kind never killed.
const SPARES: &str = "actor Shot 8x8 {\n  life: u8 = 0\n  every frame { life += 1 }\n}\npool shots: Shot[2]\nfn first_shot() -> Shot? {\n  for s in shots { return s }\n  return none\n}\n";

fn lowers(text: &str) -> lir::Program {
    lower_text("p", text).unwrap_or_else(|e| panic!("refused: {e}"))
}

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

/// Scene `S`'s field `name`'s offset in its record.
fn scene_field(p: &lir::Program, name: &str) -> u16 {
    p.scenes
        .iter()
        .flat_map(|s| &s.fields)
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no scene field {name}"))
        .offset
}

/// A scene with a reference field and a `u8` after it.
fn scene_with_ref(kinds: &str) -> String {
    format!(
        "{HEAD}{kinds}scene S {{\n  last: Shot?\n  n: u8 = 0\n  spawn Shot() in shots\n  every frame {{ last = first_shot() }}\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
fn a_stored_reference_takes_three_bytes_where_an_actor_can_end() {
    let p = lowers(&scene_with_ref(SHOTS));
    assert_eq!(scene_field(&p, "n") - scene_field(&p, "last"), 3);
}

#[test]
fn a_stored_reference_stays_two_bytes_where_no_actor_ends() {
    let p = lowers(&scene_with_ref(SPARES));
    assert_eq!(scene_field(&p, "n") - scene_field(&p, "last"), 2);
}

/// The generation is the trace's no more than the address is: neither
/// is in the layout the oracle reads.
#[test]
fn a_stored_references_generation_is_untraced() {
    let p = lowers(&scene_with_ref(SHOTS));
    let traced: Vec<&str> = p
        .scenes
        .iter()
        .flat_map(|s| &s.fields)
        .filter(|f| f.traced)
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(traced, ["n"]);
}

/// The places rv131 F2 refused where an actor can end (Errata 54) lower
/// now: an actor's field, a record in a scene field, a ring of references,
/// a task's parameter and a task's record local.
#[test]
fn an_actor_field_reference_where_an_actor_can_end_lowers() {
    lowers(&format!(
        "{HEAD}{SHOTS}actor Eye 8x8 {{\n  seen: Shot? = none\n  every frame {{ seen = first_shot() }}\n}}\nscene S {{\n  spawn Eye()\n  spawn Shot() in shots\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

#[test]
fn a_record_with_a_reference_in_a_scene_field_where_an_actor_can_end_lowers() {
    lowers(&format!(
        "{HEAD}record Hold {{ who: Shot?, n: u8 }}\n{SHOTS}scene S {{\n  h: Hold\n  spawn Shot() in shots\n  every frame {{ h = Hold(who: first_shot(), n: 1) }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

#[test]
fn a_ring_of_references_where_an_actor_can_end_lowers() {
    lowers(&format!(
        "{HEAD}{SHOTS}var got: u8 = 0\nproc take() {{\n  let s = S.seen.pop() else {{ return }}\n  if let x = s {{ got = x.life }}\n}}\nscene S {{\n  seen: ring<Shot?, 2>\n  spawn Shot() in shots\n  every frame {{\n    seen.push(first_shot())\n    take()\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

#[test]
fn a_task_holding_a_reference_where_an_actor_can_end_lowers() {
    lowers(&format!(
        "{HEAD}actor M 8x8 {{\n  on press b {{ kill }}\n}}\nactor R 8x8 {{\n  on press a {{ await ride(none) }}\n}}\ntask ride(m: M?) {{\n  wait 3\n  if let x = m {{ x.pos.x += 1 }}\n}}\nscene S {{\n  spawn M()\n  spawn R()\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// A `recycle` pool ends actors with no `kill` (04 ▸ 3), so it makes the
/// form the checked one too.
#[test]
fn a_task_holding_a_reference_in_a_program_with_a_recycle_pool_lowers() {
    let p = lowers(&format!(
        "{HEAD}var n: u8 = 0\nactor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[1] recycle\nactor M 8x8 {{ v: u8 = 2 }}\npool ms: M[1]\nfn first() -> M? {{\n  for m in ms {{ return m }}\n  return none\n}}\ntask watch(m: M?) {{\n  wait 2\n  if let x = m {{ n = x.v }}\n}}\nscene S {{\n  spawn M() in ms\n  await watch(first())\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert!(
        p.memory.symbol("wRefAt").is_some(),
        "no scratch word for a reference's generation test"
    );
}

#[test]
fn a_task_holding_a_reference_in_a_record_local_where_an_actor_can_end_lowers() {
    lowers(&format!(
        "{HEAD}record Hold {{ who: Shot?, n: u8 }}\nrecord Outer {{ h: Hold }}\nvar seen: u8 = 0\n{SHOTS}task watch() {{\n  let o = Outer(h: Hold(who: first_shot(), n: 1))\n  wait 4\n  if o.h.who != none {{ seen += 1 }}\n}}\nscene S {{\n  spawn Shot() in shots\n  await watch()\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// A `var` outlives its scene, and the next scene's slots are not the old
/// one's (the scene start clears their generations, and another scene may
/// lay out another kind there). This was refused until leaf 2pEmZm:
/// every scene start now zeroes the `var`'s address (patterns.md Errata
/// 161), so it lowers with that address in `scene_clears`.
#[test]
fn a_var_reference_in_a_program_with_a_goto_is_cleared_at_each_scene_start() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}var last: Shot? = none\n{SHOTS}scene S {{\n  spawn Shot() in shots\n  on press a {{ goto S }}\n  every frame {{ last = first_shot() }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    )
    .expect("it lowers");
    let at = p.memory.symbol("wVar_last").expect("the var").address;
    assert_eq!(p.scene_clears, vec![at]);
}

/// An array's elements are one scalar wide apart (patterns.md Errata 46),
/// with no room for a generation beside each.
#[test]
fn an_array_of_references_where_an_actor_can_end_is_refused() {
    refused(
        &format!(
            "{HEAD}var seen: Shot?[2] = [none, none]\n{SHOTS}scene S {{\n  spawn Shot() in shots\n  every frame {{ seen[0] = first_shot() }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "an array of references",
    );
}

/// `==` of records compares leaf by leaf, which would compare the
/// generations themselves where the interpreter compares what each
/// reference reads.
#[test]
fn record_equality_over_a_reference_where_an_actor_can_end_is_refused() {
    refused(
        &format!(
            "{HEAD}record Hold {{ who: Shot?, n: u8 }}\nvar same: bool = false\n{SHOTS}scene S {{\n  a: Hold\n  b: Hold\n  spawn Shot() in shots\n  every frame {{\n    a = Hold(who: first_shot(), n: 1)\n    same = a == b\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "`==` or `!=` of records holding a reference",
    );
}

/// Leaf 2pEmZm (actors65): `??` and `?.` of a stored reference lower,
/// its generation tested as each link is made (chains.rs; patterns.md
/// Errata 251); before, both were refused by name. The ROM's agreement
/// is ldh-oracle's lang_pool_chains.rs ▸ `a_chain_through_a_stored_reference`.
#[test]
fn coalesce_of_a_stored_reference_lowers() {
    lowers(&format!(
        "{HEAD}{SHOTS}var n: u8 = 0\nscene S {{\n  last: Shot?\n  spawn Shot() in shots\n  every frame {{\n    last = first_shot()\n    n = last?.life ?? 0\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

/// Leaf 2pEmZm (actors65): a `guard let` of a reference other than a
/// spawn binds and tests as `if let` does (spawn_values.rs ▸ guard_ref);
/// the ROM's agreement is ldh-oracle's lang_spawn_values.rs.
#[test]
fn guard_let_of_a_stored_reference_lowers() {
    lowers(&format!(
        "{HEAD}{SHOTS}var n: u8 = 0\nproc look() {{\n  guard let s = S.last else {{ return }}\n  n = s.life\n}}\nscene S {{\n  last: Shot?\n  spawn Shot() in shots\n  every frame {{\n    last = first_shot()\n    look()\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}
