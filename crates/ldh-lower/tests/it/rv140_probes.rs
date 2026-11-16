//! Review rv140's probes of b2a1cd98 (review rv135 F1): a `for`, `any` or
//! `all` over a declared pool walks its slot group only from code whose
//! scenes all hold it (crates/ldh-lower/src/code_flow.rs ▸ pool_walk and
//! walked). The commit's own tests cover one pool of one kind and one
//! level of call: these cover the general case the brief names — two pools
//! of one kind, a scene that holds both, a chain through a middle routine,
//! and a walk that must name *its* pool's group rather than another pool's
//! of the same kind.

use ldh_ir::lir::{self, Term};
use ldh_lower::LowerError;

use crate::support::lower_text;

const WHY: &str = "a walk over a group some of the code's scenes hold and others do not";

fn refused(text: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(WHY), "{what}"),
        other => panic!("not refused: {other:?}"),
    }
}

/// The pools of the slot groups `prefix`… scripts walk, in block order.
fn walked_pools(p: &lir::Program, prefix: &str) -> Vec<Option<String>> {
    let mut out = Vec::new();
    for s in p.scripts.iter().filter(|s| s.name.starts_with(prefix)) {
        for b in &s.blocks {
            if let Term::ForPool { group, .. } = b.term {
                out.push(p.groups[group].pool.clone());
            }
        }
    }
    out
}

fn pool(name: &str) -> Option<String> {
    Some(name.to_owned())
}

const HEAD: &str = "game P { target: dmg, edition: 1 }\nvar n: u8 = 0\nactor Shot 8x8 { life: u8 = 7 }\npool shots: Shot[2]\npool sparks: Shot[2]\n";

/// Two pools of one kind: scene B holds `sparks` and walks both, so its
/// `sparks` walk is its own group and its `shots` walk visits nothing.
/// Scene A holds `shots` and walks `shots`, the same kind's other pool.
/// Each walk must name its own pool's group, not another pool's of the
/// kind (the failure the brief names: a reader takes one pool for "the
/// pool").
#[test]
fn rv140_a_walk_of_one_of_two_pools_of_a_kind_names_that_pool() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}scene A {{\n  spawn Shot() in shots\n  every frame {{\n    for s in shots {{ n += s.life }}\n    for s in sparks {{ n += s.life }}\n  }}\n  wait 2\n  goto B\n}}\nscene B {{\n  spawn Shot() in sparks\n  every frame {{\n    for s in shots {{ n += s.life }}\n    for s in sparks {{ n += s.life }}\n  }}\n  loop {{ yield }}\n}}\nstart A\n"
        ),
    )
    .unwrap();
    assert_eq!(
        walked_pools(&p, "A."),
        [pool("shots")],
        "A holds shots alone"
    );
    assert_eq!(
        walked_pools(&p, "B."),
        [pool("sparks")],
        "B holds sparks alone"
    );
}

/// A scene that holds both pools walks both, each its own group, so the
/// scene test does not refuse or empty a walk where the scene holds it.
#[test]
fn rv140_a_scene_holding_both_pools_of_a_kind_walks_each() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}scene B {{\n  spawn Shot() in shots\n  spawn Shot() in sparks\n  every frame {{\n    for s in shots {{ n += s.life }}\n    for s in sparks {{ n += s.life }}\n  }}\n  loop {{ yield }}\n}}\nstart B\n"
        ),
    )
    .unwrap();
    assert_eq!(walked_pools(&p, "B."), [pool("shots"), pool("sparks")]);
}

/// A chain through a middle routine: `check` walks the pool and is called
/// by `outer`, which scene A (holding the pool) and scene B (not) both
/// call. The scenes a routine runs in carry through the chain, so the walk
/// is refused by name, not built for one caller and emptied for the other.
#[test]
fn rv140_a_walk_one_call_deep_from_a_scene_holding_and_one_not_is_refused() {
    refused(&format!(
        "{HEAD}proc check() {{ for s in shots {{ n += s.life }} }}\nproc outer() {{ check() }}\nscene A {{\n  spawn Shot() in shots\n  every frame {{ outer() }}\n  wait 2\n  goto B\n}}\nscene B {{\n  every frame {{ outer() }}\n  loop {{ yield }}\n}}\nstart A\n"
    ));
}

/// The same two-call chain, called only from scene B, which does not hold
/// the pool: the walk visits nothing and nothing is refused, so the chain
/// carries the empty case as it carries the refusal.
#[test]
fn rv140_a_two_call_deep_walk_from_a_scene_not_holding_the_pool_walks_nothing() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}proc check() {{ for s in shots {{ n += s.life }} }}\nproc outer() {{ check() }}\nscene A {{\n  spawn Shot() in shots\n  wait 2\n  goto B\n}}\nscene B {{\n  every frame {{ outer() }}\n  loop {{ yield }}\n}}\nstart A\n"
        ),
    )
    .unwrap();
    assert!(p.routines.iter().any(|r| r.name == "check"));
    for r in &p.routines {
        assert!(
            !r.blocks
                .iter()
                .any(|b| matches!(b.term, Term::ForPool { .. })),
            "routine {} walks the pool: {:#?}",
            r.name,
            r.blocks
        );
    }
}

/// The kind's single slot is no pool walk: `spawn Shot()` from a scene
/// holding no pool, walking `shots`, still walks nothing, and the spawn's
/// own group stays the single slot (review rv131 F4 and question 632 (a)
/// stand).
#[test]
fn rv140_a_walk_from_a_scene_spawning_only_the_single_slot_walks_nothing() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}scene A {{\n  spawn Shot() in shots\n  every frame {{\n    for s in shots {{ n += s.life }}\n  }}\n  wait 2\n  goto B\n}}\nscene B {{\n  spawn Shot()\n  every frame {{\n    for s in shots {{ n += s.life }}\n  }}\n  loop {{ yield }}\n}}\nstart A\n"
        ),
    )
    .unwrap();
    assert_eq!(walked_pools(&p, "A."), [pool("shots")]);
    assert_eq!(walked_pools(&p, "B."), [], "B holds the single slot only");
}
