//! Review rv244's probes of commit 7109bfba (leaf 72DtoI): `rand` with
//! bounds the one-byte count cannot take, a menu's computed `disabled`
//! values past its items, and `menu targets` shapes its own tests do not
//! reach, each built and compared with the interpreter. Names carry the
//! `rv244-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_waits::{box_series, input};

const GAP: u32 = 8;

/// Constant bounds that are signed or reversed take RandSpan: a signed
/// range, the whole signed range (a count of 256), a reversed unsigned
/// pair and a reversed signed one, and `lo == hi` signed.
#[test]
fn rv244_rand_with_signed_and_reversed_constant_bounds_agrees() {
    must_agree(
        "rv244-rconst",
        r"game RvConst { target: dmg, edition: 1 }
var r1: i8 = 0
var r2: u8 = 0
var r3: i8 = 0
var r4: i8 = 0
var r5: i8 = 0
scene S {
  every frame {
    r1 = rand(-5, 5)
    r2 = rand(200, 10)
    r3 = rand(-128, 127)
    r4 = rand(100, -100)
    r5 = rand(-7, -7)
  }
  loop { yield }
}
start S
",
        &ticks(60),
    );
}

/// Signed computed bounds on a named stream beside the default one, from
/// a local and a global: the whole signed range, its reverse, and bounds
/// walking through both signs.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv244_rand_with_signed_bounds_on_a_stream_agrees() {
    must_agree(
        "rv244-rstream",
        r"game RvStream { target: dmg, edition: 1 }
rng bag seeded 4242
var lo: i8 = -128
var hi: i8 = 127
var r: i8 = 0
var q: i8 = 0
var e: i8 = 0
var u: u8 = 0
scene S {
  every frame {
    let m: i8 = lo +% 3
    r = bag.rand(lo, hi)
    q = bag.rand(hi, m)
    e = rand(m, m)
    u = rand(lo as! u8, 9)
    lo +%= 7
    hi -%= 11
  }
  loop { yield }
}
start S
",
        &ticks(80),
    );
}

/// Computed `disabled` values naming no item: a negative `i8` and a `u16`
/// past a byte, with every item disabled now and then (only B answers).
const DISABLED: &str = r#"game RvDis { target: dmg, edition: 1 }
var d: i8 = -1
var w: u16 = 256
var picked: u16 = 0
var backs: u8 = 0
scene S {
  messages rows 4 at row 14
  wait 1
  loop {
    let c = await menu ["ONE", "TWO"] disabled [d, w]
    match c {
      .Pick(i) => { picked = picked *% 3 +% i as u16 }
      .Back => { backs += 1 }
    }
    d = if d == 1 { -1 } else { d + 1 }
    w = if w == 256 { 0 } else { if w == 0 { 1 } else { 256 } }
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv244_computed_disabled_values_past_the_items_agree() {
    let keys: Vec<(u32, &[&str])> = (1..)
        .map(|k| k * GAP)
        .zip([
            &["a"][..],
            &["down"],
            &["a"],
            &["a"],
            &["b"],
            &["a"],
            &["down"],
            &["a"],
            &["a"],
            &["b"],
            &["a"],
            &["a"],
        ])
        .collect();
    must_agree("rv244-dis", DISABLED, &input(14 * GAP, &keys));
}

/// An array of one entry (a stride of 0), a name of no glyphs beside a
/// long one, and an across row in the box running past its 20 cells.
const ONE: &str = r#"game RvOne { target: dmg, edition: 1 }
record Foe { name: text, hp: u8 }
var boss: Foe[1]
var foes: Foe[3]
var picked: u16 = 0
var backs: u8 = 0
scene S {
  messages rows 4 at row 14
  boss[0] = Foe(name: "KING", hp: 1)
  foes[0] = Foe(name: "", hp: 1)
  foes[1] = Foe(name: "GOBLINKING", hp: 1)
  foes[2] = Foe(name: "WOLFPACK", hp: 1)
  wait 1
  loop {
    let b = await menu targets boss
    match b {
      .Pick(i) => { picked = picked *% 5 +% i as u16 +% 1 }
      .Back => { backs += 1 }
    }
    let t = await menu targets foes axis horizontal at (2, 15)
    match t {
      .Pick(i) => {
        picked = picked *% 5 +% i as u16
        foes[i].hp = 0
        if i == 0 { foes[2].hp = 1 }
      }
      .Back => { foes[0].hp = 1 }
    }
    boss[0].hp = 1 - boss[0].hp
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv244_targets_of_one_entry_and_a_long_row_agree() {
    let keys: Vec<(u32, &[&str])> = (1..)
        .map(|k| k * GAP)
        .zip([
            &["a"][..],
            &["right"],
            &["right"],
            &["a"],
            &["b"],
            &["right"],
            &["a"],
            &["a"],
            &["left"],
            &["a"],
            &["b"],
            &["a"],
        ])
        .collect();
    must_agree("rv244-one", ONE, &input(14 * GAP, &keys));
    let at: Vec<u32> = (1..=12).map(|k| k * GAP + 5).collect();
    if let Some(d) = box_series("rv244-one-cells", ONE, &keys, &at, 14) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
