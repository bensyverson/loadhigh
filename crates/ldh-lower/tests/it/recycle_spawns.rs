//! Leaf aDB6to: a spawn into a `recycle` pool (04 ▸ 3 ▸ Recycling pools)
//! lowers to `Recycle` before its arguments, then the spawn, the pool's
//! group keeping a spawn order; what the ROM does not build of the
//! replacement is refused by name (ldh-lower recycles.rs). ldh-oracle's
//! recycle_rom.rs compares the built ROMs with the interpreter.

use ldh_ir::lir::{self, Op};
use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

fn ops(p: &lir::Program) -> impl Iterator<Item = &Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .chain(p.routines.iter().flat_map(|r| &r.blocks))
        .flat_map(|b| &b.ops)
}

/// The scene's spawn: `Recycle` of the pool's group, then the spawn, and
/// the group's order a count byte and a byte per slot among the words.
#[test]
fn a_recycling_spawn_recycles_before_it_spawns_and_its_group_keeps_an_order() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}actor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[3] recycle\nscene S {{\n  every frame {{ spawn Spark(v: 2) in sparks }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    )
    .expect("lowers");
    let g = p
        .groups
        .iter()
        .position(|g| g.pool.as_deref() == Some("sparks"))
        .expect("the group");
    let order = p.groups[g].order.expect("an order");
    let sym = p.memory.symbol("wOrder_sparks").expect("its word");
    assert_eq!((sym.address, sym.bytes), (order, 4));
    let seq: Vec<&Op> = ops(&p)
        .filter(|op| matches!(op, Op::Recycle { .. } | Op::Spawn { .. }))
        .collect();
    assert!(
        matches!(seq.as_slice(), [Op::Recycle { group: a }, Op::Spawn { group: b, .. }] if *a == g && *b == g),
        "{seq:?}"
    );
}

/// A pool that does not recycle keeps no order and recycles nothing.
#[test]
fn a_pool_no_spawn_can_replace_in_keeps_no_order() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}actor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[3]\nscene S {{\n  every frame {{ spawn Spark(v: 2) in sparks }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    )
    .expect("lowers");
    assert!(p.groups.iter().all(|g| g.order.is_none()));
    assert!(!ops(&p).any(|op| matches!(op, Op::Recycle { .. })));
}

/// The pool's kind's own handler spawns into it: the member replaced may
/// be the spawner, whose trail is running (04 ▸ 3, Revision 216).
#[test]
fn a_recycling_spawn_from_the_pools_own_kind_is_refused() {
    refused(
        &format!(
            "{HEAD}actor Spark 8x8 {{\n  v: u8 = 0\n  every frame {{ spawn Spark() in sparks }}\n}}\npool sparks: Spark[2] recycle\nscene S {{\n  spawn Spark() in sparks\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a spawn into a `recycle` pool from code its own members can run",
    );
}

/// Through a proc the kind's trail calls.
#[test]
fn a_recycling_spawn_in_a_proc_the_pools_kind_calls_is_refused() {
    refused(
        &format!(
            "{HEAD}proc fire() {{ spawn Spark() in sparks }}\nactor Spark 8x8 {{\n  v: u8 = 0\n  every frame {{ fire() }}\n}}\npool sparks: Spark[2] recycle\nscene S {{\n  spawn Spark() in sparks\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a spawn into a `recycle` pool from code its own members can run",
    );
}

/// In another owner's handler of an event the pool's kind emits: the
/// emitter, up the stack, may be the member replaced.
#[test]
fn a_recycling_spawn_in_a_handler_the_pools_kind_emits_to_is_refused() {
    refused(
        &format!(
            "{HEAD}actor Spark 8x8 {{\n  v: u8 = 0\n  every frame {{ emit pop }}\n}}\npool sparks: Spark[2] recycle\nscene S {{\n  on pop {{ spawn Spark() in sparks }}\n  spawn Spark() in sparks\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        "a spawn into a `recycle` pool from code its own members can run",
    );
}

/// Another kind's own spawn into the pool, and the scene's handler of an
/// event only that other kind emits, lower.
#[test]
fn a_recycling_spawn_no_member_of_the_pool_can_reach_lowers() {
    let text = format!(
        "{HEAD}actor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[2] recycle\nactor Gun 8x8 {{\n  every frame {{\n    spawn Spark() in sparks\n    emit pop\n  }}\n}}\nscene S {{\n  on pop {{ spawn Spark(v: 1) in sparks }}\n  spawn Gun()\n  loop {{ yield }}\n}}\nstart S\n"
    );
    if let Err(e) = lower_text("p", &text) {
        panic!("refused: {e}");
    }
}

/// A `recycle` pool a wide map's spawn points fill too: a replaced
/// point's actor would spend its point.
#[test]
fn a_recycling_spawn_into_a_pool_spawn_points_fill_is_refused() {
    let mut grid: Vec<String> = vec![format!("{:.<64}", "..w")];
    while grid.len() < 18 {
        grid.push(".".repeat(64));
    }
    refused(
        &format!(
            "{HEAD}tiles ts (empty)\nactor W 8x8 {{}}\npool ws: W[2] recycle\nmap wide cell 8 legend {{ '.': empty, 'w': empty spawn W in ws }} \"\"\"\n{}\n\"\"\"\nscene Level {{\n  map wide\n  every frame {{ spawn W() in ws }}\n  wait 9999\n}}\nstart Level\n",
            grid.join("\n")
        ),
        "a spawn into a `recycle` pool that a map's spawn points also fill",
    );
}
