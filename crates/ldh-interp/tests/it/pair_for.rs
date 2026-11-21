//! `for (i, x) in arr` over an array (03 ▸ Arrays; leaf LWnTB7): `i` is
//! each element's index, of `arr.Index`'s integer, and `x` the element, as
//! `for (k, r) in t` binds a table's rows. Found by the RPG transcription
//! (fixtures/parse/s4/rpg.ldh), whose battle walks `for (i, f) in foes`.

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

/// `for (i, a) in pool` (04 ▸ 3; fixtures/parse/s4/raster.ldh's `show_rival`): `i`
/// counts the slots, so a free or killed slot is skipped and the next
/// member keeps its own slot's number; `a` is the member, in slot order.
#[test]
fn a_pair_binder_over_a_pool_binds_each_live_slot_and_member() {
    let src = "game G { target: dmg, edition: 1 }
actor M 8x8 {
  v: u8 = 0
}
pool ms: M[4]
var order: u16 = 0
var sum: u16 = 0
var n: u8 = 0
var seen: u8 = 0
scene S {
  spawn M(v: 10) in ms
  spawn M(v: 20) in ms
  spawn M(v: 30) in ms
  wait 1
  for (i, m) in ms {
    if i == 1 { kill m }
  }
  wait 1
  for (i, m) in ms {
    order = order * 10 + (i as u16)
    sum += (m.v as u16) + (i as u16) * 100
    n += 1
  }
  for (i, m) in ms {
    seen = i
    if m.v == 30 { break }
  }
  wait 10
}
start S
";
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(6, &[])).unwrap();
    let v = &rs.last().unwrap().vars;
    // Slot 1 was killed: the walk sees slots 0 and 2.
    assert_eq!(v["order"], 2);
    assert_eq!(v["sum"], 10 + 30 + 200);
    assert_eq!(v["n"], 2);
    assert_eq!(v["seen"], 2);
}

/// The same pair over a pool parameter, whose slot is a `u8`.
#[test]
fn a_pair_binder_over_a_pool_parameter_binds_the_slot() {
    let src = "game G { target: dmg, edition: 1 }
actor M 8x8 {
  v: u8 = 0
}
pool ms: M[3]
var picked: u8 = 0
var tot: u8 = 0
proc pick(xs: pool M, who: u8) {
  for (i, m) in xs {
    tot += i
    if i == who { picked = m.v }
  }
}
scene S {
  spawn M(v: 7) in ms
  spawn M(v: 8) in ms
  spawn M(v: 9) in ms
  wait 1
  pick(ms, 1)
  wait 10
}
start S
";
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(4, &[])).unwrap();
    let v = &rs.last().unwrap().vars;
    assert_eq!(v["picked"], 8);
    assert_eq!(v["tot"], 3);
}
