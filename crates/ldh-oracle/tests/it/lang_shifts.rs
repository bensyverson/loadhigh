//! Leaf pxkDP6: a shift by a computed count on the ROM (04 ▸ 6 ▸ Shifts;
//! rulings ▸ Fiftieth round 9): the count is never masked, a count at or
//! past the width gives 0 for `<<` and the sign for `>>`, arithmetic on a
//! signed type and logical on an unsigned one (ldh-tables convert.rs ▸
//! shl, shr). Built through gbcli and compared with the interpreter tick
//! by tick.

use crate::rv114_probes::{must_agree, ticks};

/// Every count of a table in turn, one a tick (0, 1, 7, 8, 9, 15, 16, 17,
/// 31, 255), shifting one- and two-byte values of both signednesses both
/// ways; counts of `u16` and `u32` past every width; a compound shift; and
/// a shift whose count is the place it writes; and `~` of shifted values.
const COUNTS: &str = r#"game Shifts { target: dmg, edition: 1 }
let COUNTS: u8[10] = [0, 1, 7, 8, 9, 15, 16, 17, 31, 255]
let WIDE: u16[6] = [0, 3, 8, 16, 256, 65535]
var t: u8 = 0
var k: u8 = 0
var w: u16 = 0
var big: u32 = 0
var x: u8 = 0x81
var s: i8 = -100
var y: u16 = 0x8001
var z: i16 = -30000
var a: u8 = 0
var b: u8 = 0
var c: i8 = 0
var d: i8 = 0
var e: u16 = 0
var f: u16 = 0
var g: i16 = 0
var h: i16 = 0
var m: u8 = 0
var n: u8 = 0
var p: u16 = 0
var q: u8 = 0
var r: i8 = 0
var u: u8 = 0
var v: u8 = 0
var nb: i8 = 0
var nw: u16 = 0
scene S {
  every frame {
    k = COUNTS[t % 10]
    w = WIDE[t % 6]
    big = w as u32
    if t % 3 == 0 { big = big + 100000 }
    a = x << k
    b = x >> k
    c = s >> k
    d = s << k
    e = y << k
    f = y >> k
    g = z >> k
    h = z << k
    m = x << w
    n = x >> w
    p = y >> w
    q = x << big
    r = s >> big
    u = 3
    u = u << u
    v = 0xF0
    v <<= k
    nb = ~(s >> k)
    nw = ~(y << k)
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_computed_shift_counts_agree_with_the_interpreter() {
    must_agree("shift-counts", COUNTS, &ticks(24));
}

/// A computed shift in a `fn` and a `proc` (their frames' places), and
/// std.sound's `pan` form, `(0x11 as u8) << n`, inside a larger
/// expression.
const ROUTINES: &str = r#"game ShiftCalls { target: dmg, edition: 1 }
var t: u8 = 0
var mix: u8 = 0xFF
var got: u16 = 0
fn sh(v: u16, n: u8) -> u16 {
  return (v >> n) | (v << (n + 1))
}
proc mask(n: u8) {
  mix = (mix & ~((0x11 as u8) << n)) | (((t & 1) << 4) << n)
}
scene S {
  every frame {
    got = sh(0x1234, t % 18)
    mask(t % 4)
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
fn computed_shifts_in_routines_agree_with_the_interpreter() {
    must_agree("shift-calls", ROUTINES, &ticks(20));
}
