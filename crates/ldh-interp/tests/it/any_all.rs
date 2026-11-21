//! `any(arr, pred)` and `all(arr, pred)` over an array (03 ▸ A protocol
//! as the set of its live conformers, Revision 115; leaf LWnTB7): `it` is
//! a copy of each element in index order, as `for x in arr` binds it, and
//! the walk stops at the first element that settles the answer. Found by
//! the RPG transcription (fixtures/parse/s4/rpg.ldh), whose battle asks
//! `any(foes, it.hp > 0)`.

use crate::support::{input, parse_clean, run};

#[test]
fn any_and_all_over_an_array_read_each_element_as_it() {
    let src = "game G { target: dmg, edition: 1 }
record F { hp: u8 }
var fs: F[3]
var xs: u8[4] = [3, 0, 5, 9]
var a1: bool = false
var a2: bool = true
var l1: bool = false
var l2: bool = true
var e: bool = true
fn living(n: u8) -> bool { return any(fs, it.hp > n) }
scene S {
  fs[1].hp = 4
  a1 = living(3)
  a2 = living(4)
  l1 = all(xs, it < 10)
  l2 = all(xs, it > 0)
  e = any(xs, it == 9) && !any(xs, it == 7)
  wait 10
}
start S
";
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(1, &[])).unwrap();
    let v = &rs[0].vars;
    assert_eq!(v["a1"], 1, "fs[1].hp is 4 > 3");
    assert_eq!(v["a2"], 0, "no hp above 4");
    assert_eq!(v["l1"], 1);
    assert_eq!(v["l2"], 0, "xs[1] is 0");
    assert_eq!(v["e"], 1);
}

/// The walk stops at the first element that settles it, so a later
/// element's trap is never reached.
#[test]
fn any_stops_at_the_first_true_element() {
    let src = "game G { target: dmg, edition: 1 }
var xs: u8[2] = [1, 0]
var d: u8 = 0
var hit: bool = false
scene S {
  hit = any(xs, 10 / it == 10)
  d = 1
  wait 10
}
start S
";
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(1, &[])).unwrap();
    assert_eq!(rs[0].vars["hit"], 1);
    assert_eq!(rs[0].vars["d"], 1);
}
