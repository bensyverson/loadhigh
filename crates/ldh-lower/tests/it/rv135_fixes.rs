//! Leaf DAUc4P (review rv135 F1): a `for`, `any` or `all` over a declared
//! pool walks its slot group only from code whose scenes all hold it, as a
//! protocol's walk does (code_flow.rs ▸ walk_groups): in a scene that does
//! not hold the pool, the group's bytes are another scene's and the
//! interpreter's pool is empty, so the walk visits nothing; from code that
//! runs both in scenes that hold it and in scenes that do not, it is
//! refused by name (patterns.md Errata 65).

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

/// Whether any script whose name starts with `prefix` walks a slot group.
fn walks(p: &lir::Program, prefix: &str) -> bool {
    let mut seen = false;
    for s in p.scripts.iter().filter(|s| s.name.starts_with(prefix)) {
        seen = true;
        if s.blocks
            .iter()
            .any(|b| matches!(b.term, Term::ForPool { .. }))
        {
            return true;
        }
    }
    assert!(
        seen,
        "no script {prefix}…: {:?}",
        p.scripts.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    false
}

const HEAD: &str = "game P { target: dmg, edition: 1 }\nvar n: u8 = 0\nvar b: bool = false\nactor Shot 8x8 { life: u8 = 7 }\nactor Spark 8x8 { life: u8 = 9 }\npool shots: Shot[2]\npool sparks: Spark[2]\n";

#[test]
fn an_all_over_a_pool_from_a_scene_that_does_not_hold_it_walks_nothing() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}scene A {{\n  spawn Shot() in shots\n  every frame {{ b = all(shots, it.life > 0) }}\n  wait 2\n  goto B\n}}\nscene B {{\n  spawn Spark() in sparks\n  every frame {{ b = all(shots, it.life > 0) }}\n  loop {{ yield }}\n}}\nstart A\n"
        ),
    )
    .unwrap();
    assert!(walks(&p, "A."), "A holds shots: its walk is built");
    assert!(!walks(&p, "B."), "B does not hold shots: nothing to walk");
}

#[test]
fn a_for_over_a_pool_from_a_scene_that_does_not_hold_it_walks_nothing() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}scene A {{\n  spawn Shot() in shots\n  wait 2\n  goto B\n}}\nscene B {{\n  spawn Spark() in sparks\n  every frame {{\n    for s in shots {{ n += s.life }}\n  }}\n  loop {{ yield }}\n}}\nstart A\n"
        ),
    )
    .unwrap();
    assert!(!walks(&p, "B."));
}

#[test]
fn an_all_in_a_routine_called_from_a_scene_holding_the_pool_and_one_not_is_refused() {
    refused(&format!(
        "{HEAD}proc check(m: u8) {{ b = all(shots, it.life > m) }}\nscene A {{\n  spawn Shot() in shots\n  every frame {{ check(0) }}\n  wait 2\n  goto B\n}}\nscene B {{\n  spawn Spark() in sparks\n  every frame {{ check(0) }}\n  loop {{ yield }}\n}}\nstart A\n"
    ));
}

#[test]
fn a_for_in_a_kind_held_by_a_scene_holding_the_pool_and_one_not_is_refused() {
    refused(&format!(
        "{HEAD}actor Eye 8x8 {{\n  every frame {{\n    for s in shots {{ n += s.life }}\n  }}\n}}\nscene A {{\n  spawn Eye()\n  spawn Shot() in shots\n  wait 2\n  goto B\n}}\nscene B {{\n  spawn Eye()\n  loop {{ yield }}\n}}\nstart A\n"
    ));
}

#[test]
fn a_for_in_a_kind_whose_scenes_all_hold_the_pool_walks_it() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}actor Eye 8x8 {{\n  every frame {{\n    for s in shots {{ n += s.life }}\n  }}\n}}\nscene A {{\n  spawn Eye()\n  spawn Shot() in shots\n  wait 2\n  goto B\n}}\nscene B {{\n  spawn Eye()\n  spawn Shot() in shots\n  loop {{ yield }}\n}}\nstart A\n"
        ),
    )
    .unwrap();
    assert!(walks(&p, "Eye."));
}
