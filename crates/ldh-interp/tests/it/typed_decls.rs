//! The declaration facts the interpreter reads from the typed AST (design
//! part 12 ▸ The typed AST 7; leaf r1IqLV, absorbed by leaf YiU7Z2): a
//! kind's fields with their types, root `Actor` fields included (a kind
//! cannot declare one itself: D-SHADOWS-BUILTIN); a pool's capacity; an
//! actor's size.

use ldh_ir::TraceRecord;

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

fn records(body: &str, ticks: u32) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", &format!("{HEAD}{body}"));
    run(&files, &input(ticks, &[])).unwrap_or_else(|e| panic!("{e:?}"))
}

/// A pool's capacity named by a constant is the typed AST's resolved
/// capacity: two of three spawns into `ps: P[N]`, `N` 2, find a slot.
/// (The capacity was read from the pool's integer token, and a constant
/// one stopped the run.)
#[test]
fn a_pools_capacity_named_by_a_constant_is_the_typed_capacity() {
    let r = records(
        "let N = 2
var full: u8 = 0
actor P 8x8 {
  loop { yield }
}
pool ps: P[N]
scene S {
  repeat 3 {
    spawn P in ps else {
      full += 1
    }
  }
  loop { yield }
}
start S
",
        1,
    );
    assert_eq!(r[0].vars["full"], 1);
    assert_eq!(r[0].actors.len(), 2);
}

/// The root `Actor` fields come from the typed AST's declaration of the
/// kind, each at its start: `visible` true, the rest zero. (They were the
/// interpreter's own list.)
#[test]
fn the_implied_root_fields_start_as_declared() {
    let r = records(
        "actor P 16x8 {
  hp: u8 = 1
  loop { yield }
}
scene S {
  spawn P
  loop { yield }
}
start S
",
        1,
    );
    let p = &r[0].actors[0].fields;
    for (f, want) in [
        ("hp", 1),
        ("visible", 1),
        ("flip", 0),
        ("frame", 0),
        ("anim", 0),
        ("pal", 0),
        ("pos.x", 0),
    ] {
        assert_eq!(p[f], want, "{f}");
    }
}

/// An actor's size is the typed AST's: a 16x8 actor at x 0 overlaps one
/// at x 12 and an 8x8 one does not, so only the first pair's `on hit`
/// fires (scheduler.rs reads the size for the overlap). (It was read from
/// the declaration's size token.)
#[test]
fn an_actors_size_is_the_typed_size() {
    let program = |size: &str| {
        format!(
            "var hits: u8 = 0
actor W {size} {{
  on hit B {{ hits += 1 }}
  loop {{ yield }}
}}
actor B 8x8 {{
  loop {{ yield }}
}}
scene S {{
  spawn W(pos: (0, 0))
  spawn B(pos: (12, 0))
  loop {{ yield }}
}}
start S
"
        )
    };
    let wide = records(&program("16x8"), 2);
    let narrow = records(&program("8x8"), 2);
    assert!(wide.last().expect("a tick").vars["hits"] > 0);
    assert_eq!(narrow.last().expect("a tick").vars["hits"], 0);
}
