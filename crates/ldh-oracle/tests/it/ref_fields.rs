//! Question 808 (a) (leaf 8jXhZR; patterns.md Errata 222): a script
//! reads and writes an actor's fields through a reference it holds (an
//! `if let` binder, a temporary or kept across a wait), the reference's
//! address copied into `wRefAt` at each access and a read copied out at
//! once, so two references in one statement each reach their own actor;
//! and passes the reference to a `proc` taking the kind. Built through
//! gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// No actor ends, so a reference is its slot's address alone.
const ADDRESS: &str = r#"game RefFields { target: dmg, edition: 1 }
var t: u8 = 0
var r1: u8 = 0
var r2: u16 = 0
var r3: i16 = 0
var r4: u8 = 0
actor Foe 8x8 {
  hp: u8 = 4
  lean: i16 = -2
  loop {
    hp +%= 1
    yield
  }
}
pool foes: Foe[2]
fn foe_at(i: u8) -> Foe? {
  var k: u8 = 0
  for f in foes {
    if k == i { return f }
    k += 1
  }
  return none
}
proc hurt(e: Foe, n: u8) {
  e.hp -%= n
}
actor Seeker 8x8 {
  loop {
    if let f = foe_at(1) {
      r4 = f.hp
      f.lean += 3
      yield
      r4 +%= f.hp
    }
    yield
  }
}
scene S {
  every frame { t += 1 }
  spawn Foe() in foes
  spawn Foe(hp: 9) in foes
  spawn Seeker()
  loop {
    if let f = foe_at(0) {
      if let g = foe_at(1) {
        r1 = f.hp +% g.hp
        f.hp = g.hp +% t
        g.hp +%= f.hp
        f.lean -= 1
        r3 = f.lean + g.lean
        hurt(g, 1)
        yield
        r2 += f.hp as u16 + g.hp as u16
        g.hp = f.hp
      }
    }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_fields_through_script_held_references_agree() {
    must_agree("ref-fields", ADDRESS, &ticks(24));
}

/// A `kill` can end a foe and a `var` keeps a reference, so references
/// carry their slot's generation (refs.rs; none is held across a wait,
/// which the checker refuses): the field reads use the address alone, as
/// a frame local's do.
const CHECKED: &str = r#"game RefFieldsChecked { target: dmg, edition: 1 }
var t: u8 = 0
var r1: u8 = 0
var r2: u16 = 0
var seen: Foe? = none
actor Foe 8x8 {
  hp: u8 = 4
  loop {
    hp +%= 1
    yield
  }
}
pool foes: Foe[2]
fn foe_at(i: u8) -> Foe? {
  var k: u8 = 0
  for f in foes {
    if k == i { return f }
    k += 1
  }
  return none
}
scene S {
  every frame { t += 1 }
  spawn Foe() in foes
  spawn Foe(hp: 20) in foes
  loop {
    if let f = foe_at(0) {
      if let g = foe_at(1) {
        r1 = f.hp +% g.hp
        g.hp +%= f.hp
        seen = g
        r2 += f.hp as u16 + g.hp as u16
        f.hp = g.hp
        if t > 15 { kill g }
      }
    }
    wait 2
  }
}
start S
"#;

#[test]
fn fields_through_checked_script_references_agree() {
    must_agree("ref-fields-checked", CHECKED, &ticks(30));
}
