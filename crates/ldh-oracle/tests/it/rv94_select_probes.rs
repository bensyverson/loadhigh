//! Review rv94-select's probes of step 4.2's selection rules: compares of
//! every operand pair around the boundary constants, both orders, signed
//! and unsigned, against the interpreter.

use crate::rv114_probes::{must_agree, ticks};

const U8_CMP: &str = r"game Rv94U { target: dmg, edition: 1 }
var x: u8 = 0
var y: u8 = 0
var r0: u8 = 0
var r1: u8 = 0
var r2: u8 = 0
var r3: u8 = 0
var r4: u8 = 0
var r5: u8 = 0
scene S {
  every frame {
    r0 = 0
    if 0 < x { r0 = r0 | 1 }
    if 0 <= x { r0 = r0 | 2 }
    if 0 > x { r0 = r0 | 4 }
    if 0 >= x { r0 = r0 | 8 }
    if 0 == x { r0 = r0 | 16 }
    if 0 != x { r0 = r0 | 32 }
    r1 = 0
    if x < 0 { r1 = r1 | 1 }
    if x <= 0 { r1 = r1 | 2 }
    if x > 0 { r1 = r1 | 4 }
    if x >= 0 { r1 = r1 | 8 }
    if x == 0 { r1 = r1 | 16 }
    if x != 0 { r1 = r1 | 32 }
    r2 = 0
    if 255 < x { r2 = r2 | 1 }
    if 255 <= x { r2 = r2 | 2 }
    if 255 > x { r2 = r2 | 4 }
    if 255 >= x { r2 = r2 | 8 }
    if 255 == x { r2 = r2 | 16 }
    if 255 != x { r2 = r2 | 32 }
    r3 = 0
    if 128 < x { r3 = r3 | 1 }
    if 128 <= x { r3 = r3 | 2 }
    if 128 > x { r3 = r3 | 4 }
    if 128 >= x { r3 = r3 | 8 }
    if 127 < x { r3 = r3 | 16 }
    if 1 >= x { r3 = r3 | 32 }
    if 1 > x { r3 = r3 | 64 }
    if 1 <= x { r3 = r3 | 128 }
    r4 = 0
    if x < y { r4 = r4 | 1 }
    if x <= y { r4 = r4 | 2 }
    if x > y { r4 = r4 | 4 }
    if x >= y { r4 = r4 | 8 }
    if x == y { r4 = r4 | 16 }
    if x != y { r4 = r4 | 32 }
    r5 = 0
    if !(0 < x) { r5 = r5 | 1 }
    if !(0 >= x) { r5 = r5 | 2 }
    if !(x < 0) { r5 = r5 | 4 }
    if !(x != 0) { r5 = r5 | 8 }
    if x > 0 && y >= 0 { r5 = r5 | 16 }
    if x < 255 || 0 > y { r5 = r5 | 32 }
    x = x +% 1
    y = y +% 37
  }
  loop { yield }
}
start S
";

const I8_CMP: &str = r"game Rv94I { target: dmg, edition: 1 }
var x: i8 = -128
var y: i8 = 0
var r0: u8 = 0
var r1: u8 = 0
var r2: u8 = 0
var r3: u8 = 0
scene S {
  every frame {
    r0 = 0
    if -128 < x { r0 = r0 | 1 }
    if -128 <= x { r0 = r0 | 2 }
    if -128 > x { r0 = r0 | 4 }
    if -128 >= x { r0 = r0 | 8 }
    if 0 < x { r0 = r0 | 16 }
    if 0 <= x { r0 = r0 | 32 }
    if 0 > x { r0 = r0 | 64 }
    if 0 >= x { r0 = r0 | 128 }
    r1 = 0
    if x < -128 { r1 = r1 | 1 }
    if x <= -128 { r1 = r1 | 2 }
    if x > -128 { r1 = r1 | 4 }
    if x >= -128 { r1 = r1 | 8 }
    if x < 0 { r1 = r1 | 16 }
    if x <= 0 { r1 = r1 | 32 }
    if x > 0 { r1 = r1 | 64 }
    if x >= 0 { r1 = r1 | 128 }
    r2 = 0
    if 127 < x { r2 = r2 | 1 }
    if 127 <= x { r2 = r2 | 2 }
    if 127 > x { r2 = r2 | 4 }
    if 127 >= x { r2 = r2 | 8 }
    if -1 < x { r2 = r2 | 16 }
    if -1 >= x { r2 = r2 | 32 }
    if 127 == x { r2 = r2 | 64 }
    if -128 != x { r2 = r2 | 128 }
    r3 = 0
    if x < y { r3 = r3 | 1 }
    if x <= y { r3 = r3 | 2 }
    if x > y { r3 = r3 | 4 }
    if x >= y { r3 = r3 | 8 }
    if x == y { r3 = r3 | 16 }
    if x != y { r3 = r3 | 32 }
    x = x +% 1
    y = y +% 37
  }
  loop { yield }
}
start S
";

#[test]
#[ignore = "pre-release: 520-tick compare sweeps from review rv94-select; no finding"]
fn prerelease_rv94_unsigned_compares_every_value() {
    must_agree("rv94-u8", U8_CMP, &ticks(520));
}

#[test]
#[ignore = "pre-release: 520-tick compare sweeps from review rv94-select; no finding"]
fn prerelease_rv94_signed_compares_every_value() {
    must_agree("rv94-i8", I8_CMP, &ticks(520));
}
