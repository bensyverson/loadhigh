//! `for (i, x) in arr` over an array (03 ▸ Arrays; leaf LWnTB7): `i` is
//! each element's index, of `arr.Index`'s integer, and `x` the element, as
//! `for (k, r) in t` binds a table's rows. Found by the RPG transcription
//! (spikes/s4/rpg.ldh), whose battle walks `for (i, f) in foes`.

use crate::support::{input, parse_clean, run};

#[test]
fn a_pair_binder_over_an_array_binds_each_index_and_element() {
    let src = "game G { target: dmg, edition: 1 }
record F { hp: u8 }
var xs: u8[3] = [5, 6, 7]
var fs: F[3]
var found: u8 = 99
var total: u16 = 0
var last: u8 = 0
scene S {
  fs[2].hp = 4
  for (i, x) in xs {
    if x == 6 { found = i }
    total += (i as u16) * 10 + (x as u16)
  }
  for (i, f) in fs {
    if f.hp > 0 { last = fs[i].hp + i }
  }
  wait 10
}
start S
";
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(1, &[])).unwrap();
    let v = &rs[0].vars;
    assert_eq!(v["found"], 1);
    assert_eq!(v["total"], 5 + 16 + 27);
    assert_eq!(v["last"], 6);
}
