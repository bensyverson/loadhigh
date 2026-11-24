//! Leaf Vr7Xgz: compares wider than a byte (patterns.md C8 and Errata 11's
//! rows), and integers of two types compared by value (04 §6), built and
//! run against the interpreter at their boundaries: 0, 255/256,
//! 32767/32768, 65535 and the negatives. Each variable starts a few steps
//! below a boundary and steps across it, one step a tick.

use crate::rv114_probes::{must_agree, ticks};

/// u16 against constants and against another u16, every operator.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_u16_compares_agree_at_their_boundaries() {
    must_agree(
        "cmpu16",
        r"game CmpU16 { target: dmg, edition: 1 }
var a: u16 = 251
var b: u16 = 65531
var e: u16 = 32763
var k: u16 = 256
var w1: u8 = 0
var w2: u8 = 0
var w3: u8 = 0
var w4: u8 = 0
var w5: u8 = 0
var w6: u8 = 0
var w7: u8 = 0
var w8: u8 = 0
var w9: u8 = 0
var w10: u8 = 0
var w11: u8 = 0
var w12: u8 = 0
scene S {
  every frame {
    if a > 255 { w1 = 1 } else { w1 = 2 }
    if a >= 256 { w2 = 1 } else { w2 = 2 }
    if a < 256 { w3 = 1 } else { w3 = 2 }
    if a <= 255 { w4 = 1 } else { w4 = 2 }
    if a == 256 { w5 = 1 } else { w5 = 2 }
    if a != 255 { w6 = 1 } else { w6 = 2 }
    if b > 65534 { w7 = 1 } else { w7 = 2 }
    if b <= 65535 { w8 = 1 } else { w8 = 2 }
    if b < 1 { w9 = 1 } else { w9 = 2 }
    if e >= 32768 { w10 = 1 } else { w10 = 2 }
    if a > k { w11 = 1 } else { w11 = 2 }
    if k <= a { w12 = 1 } else { w12 = 2 }
    a +%= 1
    b +%= 1
    e +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// i16 against constants (negative and across 32767/-32768) and against
/// another i16, and a constant on the left.
#[test]
fn i16_compares_agree_at_their_boundaries() {
    must_agree(
        "cmpi16",
        r"game CmpI16 { target: dmg, edition: 1 }
var c: i16 = 32763
var d: i16 = -5
var f: i16 = -261
var m: i16 = -1
var w1: u8 = 0
var w2: u8 = 0
var w3: u8 = 0
var w4: u8 = 0
var w5: u8 = 0
var w6: u8 = 0
var w7: u8 = 0
var w8: u8 = 0
var w9: u8 = 0
var w10: u8 = 0
scene S {
  every frame {
    if c > 32766 { w1 = 1 } else { w1 = 2 }
    if c < 0 { w2 = 1 } else { w2 = 2 }
    if d < 0 { w3 = 1 } else { w3 = 2 }
    if d >= -1 { w4 = 1 } else { w4 = 2 }
    if d > m { w5 = 1 } else { w5 = 2 }
    if m >= d { w6 = 1 } else { w6 = 2 }
    if f <= -256 { w7 = 1 } else { w7 = 2 }
    if f == -256 { w8 = 1 } else { w8 = 2 }
    if 0 < d { w9 = 1 } else { w9 = 2 }
    if c <= 32767 { w10 = 1 } else { w10 = 2 }
    c +%= 1
    d +%= 1
    f +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}

/// Integers of two types by value: u16 with i8 (the review's probe's
/// pair, both ways round), u8 with i16, u16 with i16, u8 with u16.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_mixed_width_compares_agree_by_value() {
    must_agree(
        "cmpmix",
        r"game CmpMix { target: dmg, edition: 1 }
var u: u16 = 65531
var v: u16 = 251
var s: i8 = -3
var t: u8 = 250
var h: i16 = -3
var g: i16 = 252
var w1: u8 = 0
var w2: u8 = 0
var w3: u8 = 0
var w4: u8 = 0
var w5: u8 = 0
var w6: u8 = 0
var w7: u8 = 0
var w8: u8 = 0
var w9: u8 = 0
scene S {
  every frame {
    if u > s { w1 = 1 } else { w1 = 2 }
    if s <= v { w2 = 1 } else { w2 = 2 }
    if v == s { w3 = 1 } else { w3 = 2 }
    if t < h { w4 = 1 } else { w4 = 2 }
    if h != t { w5 = 1 } else { w5 = 2 }
    if v >= g { w6 = 1 } else { w6 = 2 }
    if g > v { w7 = 1 } else { w7 = 2 }
    if t < v { w8 = 1 } else { w8 = 2 }
    if v == t { w9 = 1 } else { w9 = 2 }
    u +%= 1
    v +%= 1
    s +%= 1
    t +%= 1
    h +%= 1
    g +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(12),
    );
}
