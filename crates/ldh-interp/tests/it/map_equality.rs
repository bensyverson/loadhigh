//! Map handles compare with `==` and `!=` by identity, whatever their
//! tilesets (rulings ▸ Sixty-eighth round 1): two different maps are
//! unequal, maps of two tilesets simply so, and a map equals itself
//! (arith.rs ▸ equality, leaf `qNbiK8`).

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
fn a_map_equals_itself() {
    assert_eq!(ok_after("  ok = level1 == level1"), 1);
    assert_eq!(ok_after("  let m: map = level2\n  ok = m == level2"), 1);
    assert_eq!(ok_after("  ok = level1 != level1"), 0);
}

#[test]
fn two_maps_of_one_tileset_are_unequal() {
    assert_eq!(ok_after("  ok = level1 == level3"), 0);
    assert_eq!(
        ok_after("  let a: forest.Map = level3\n  ok = a != level1"),
        1
    );
}

#[test]
fn maps_of_two_tilesets_are_unequal() {
    assert_eq!(ok_after("  ok = level1 == level2"), 0);
    assert_eq!(ok_after("  let m: map = level1\n  ok = m != level2"), 1);
    assert_eq!(
        ok_after("  let a: forest.Map = level1\n  let b: cave.Map = level2\n  ok = a == b"),
        0
    );
}

/// A map handle place no initializer reaches is the first map, by name,
/// as the ROM's zero byte is (04 Revision 1370, leaf `R9lnkG`, and its
/// correction of 2026-11-22); `forest`, declared first of all, is no map.
#[test]
fn an_uninitialized_map_is_the_first_map() {
    let src = format!(
        "game T {{ target: dmg, edition: 1 }}\n{DECLS}var cur: map\n\
         scene S {{\n  ok = cur == level1\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let parse = ldh_syntax::check("t.ldh", &src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = vec![parse];
    let r = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r.last().expect("a record").vars["ok"], 1);
}
