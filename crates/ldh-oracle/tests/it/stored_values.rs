//! Leaf lIr5KS: vars and fields of a table's `Row` and a typed `Index`,
//! and rings held in a `var` and in a record field, built through gbcli
//! and compared with the interpreter (rv114_probes ▸ must_agree, `display`
//! included). Names carry the `sval-` prefix: must_agree's work folder is
//! shared by name across modules.

use crate::rv114_probes::{must_agree, ticks};

#[test]
fn a_row_var_and_an_index_var_agree() {
    must_agree(
        "sval-row",
        r"game SvalRow { target: dmg, edition: 1 }
record Foe { hp: u8, atk: u8 }
table foes: Foe (hp, atk) {
  SLIME: 3 1
  BAT: 7 2
  OGRE: 12 4
}
var r: foes.Row = foes.BAT
var xs: u8[4] = [5, 6, 7, 8]
var at: xs.Index = 2
var ix: u8 = 0
var got: u8 = 0
var n: u8 = 0
scene S {
  every frame {
    n += 1
    ix = r as u8
    got = xs[at]
    if n == 3 { r = foes.OGRE }
    if n == 5 { at = 0 }
    if n == 6 { r = 0 as foes.Row }
  }
}
start S
",
        &ticks(8),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_ring_in_a_var_agrees() {
    must_agree(
        "sval-ring",
        r"game SvalRing { target: dmg, edition: 1 }
var r: ring<u8, 3>
var got: u8 = 0
var n: u8 = 0
var empty: u8 = 0
proc take() {
  let v = r.pop() else {
    empty += 1
    return
  }
  got = v
}
scene S {
  every frame {
    n += 1
    r.push(n)
    if n % 2 == 0 { take() }
  }
}
start S
",
        &ticks(10),
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_ring_in_a_records_field_agrees() {
    must_agree(
        "sval-ringrec",
        r"game SvalRingRec { target: dmg, edition: 1 }
record Hist { tag: u8, xs: ring<u8, 4> }
var h: Hist
var got: u8 = 0
var n: u8 = 0
proc take() {
  let v = h.xs.pop() else {
    return
  }
  got = v
}
scene S {
  every frame {
    n += 1
    h.tag = n
    h.xs.push(n * 3)
    if n % 3 == 0 { take() }
  }
}
start S
",
        &ticks(10),
    );
}
