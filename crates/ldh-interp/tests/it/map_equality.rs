//! Map handles compare with `==` and `!=` by identity, whatever their
//! tilesets (rulings ▸ Sixty-eighth round 1): two different maps are
//! unequal, maps of two tilesets simply so, and a map equals itself.
//!
//! Red probes: ldh-interp runs no `tiles` or `map` item yet (model.rs
//! refuses the program at its first tileset, "an item the interpreter does
//! not run yet"), so no program holding a map handle runs. Asset handles
//! arrive with the tilemap reads of leaf `qNbiK8`; un-ignore these then.

use crate::support::{input, run};

const DECLS: &str = "tiles forest (grass, tree)\ntiles cave (rock, mud)\n\
map level1 cell 8 ram tiles forest legend { '.': grass } \"\"\"\n.\n\"\"\"\n\
map level2 cell 8 ram tiles cave legend { '.': rock } \"\"\"\n.\n\"\"\"\n\
map level3 cell 8 ram tiles forest legend { '.': tree } \"\"\"\n.\n\"\"\"\n\
var ok: bool = false\n";

fn ok_after(stmts: &str) -> i64 {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\n{DECLS}\
         scene S {{\n{stmts}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    let r = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{stmts}: {e:?}"));
    r.last().expect("a record").vars["ok"]
}

#[test]
#[ignore = "red: ldh-interp runs no tiles or map item yet (qNbiK8)"]
fn a_map_equals_itself() {
    assert_eq!(ok_after("  ok = level1 == level1"), 1);
    assert_eq!(ok_after("  let m: map = level2\n  ok = m == level2"), 1);
    assert_eq!(ok_after("  ok = level1 != level1"), 0);
}

#[test]
#[ignore = "red: ldh-interp runs no tiles or map item yet (qNbiK8)"]
fn two_maps_of_one_tileset_are_unequal() {
    assert_eq!(ok_after("  ok = level1 == level3"), 0);
    assert_eq!(
        ok_after("  let a: forest.Map = level3\n  ok = a != level1"),
        1
    );
}

#[test]
#[ignore = "red: ldh-interp runs no tiles or map item yet (qNbiK8)"]
fn maps_of_two_tilesets_are_unequal() {
    assert_eq!(ok_after("  ok = level1 == level2"), 0);
    assert_eq!(ok_after("  let m: map = level1\n  ok = m != level2"), 1);
    assert_eq!(
        ok_after("  let a: forest.Map = level1\n  let b: cave.Map = level2\n  ok = a == b"),
        0
    );
}
