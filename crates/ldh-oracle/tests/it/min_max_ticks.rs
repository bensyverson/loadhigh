//! Leaf FosuPc: `min` and `max` of three or more values, and `ticks`, on
//! the ROM as the interpreter runs them (04 ▸ 6 ▸ Built-ins; 04 ▸ Tick
//! count). Built through gbcli and compared with the interpreter tick by
//! tick.

use crate::rv114_probes::{must_agree, ticks};

/// Three, four and five arguments of signed and unsigned one- and
/// two-byte types, the winner in every position as `t` moves; a result
/// written into a place one of its arguments reads.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_n_ary_min_and_max_agree_with_the_interpreter() {
    must_agree(
        "min-max-n",
        r"game MinMaxN { target: dmg, edition: 1 }
let A: u8[6] = [3, 200, 7, 0, 255, 9]
var t: u8 = 0
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
var hi: u8 = 0
var lo: u8 = 0
var hi4: u8 = 0
var lo5: u8 = 0
var s: i16 = 0
var smax: i16 = 0
var smin: i16 = 0
var w: u16 = 0
var wmax: u16 = 0
var m: u8 = 50
scene S {
  every frame {
    a = A[t % 6]
    b = A[(t + 1) % 6]
    c = A[(t + 2) % 6]
    hi = max(a, b, c)
    lo = min(a, b, c)
    hi4 = max(c, 10, a, b)
    lo5 = min(b, a, 100, c, 20)
    s = (a as i16) - 100
    smax = max(s, -3, (b as i16) - 100)
    smin = min(-5, s, (c as i16) - 100)
    w = (a as u16) * 250
    wmax = max(w, 1000, (b as u16) * 250)
    m = max(a, b, 255 - m)
    t += 1
  }
  loop { yield }
}
start S
",
        &ticks(8),
    );
}

/// `ticks` read in a script, kept and compared, through a `fn` too.
#[test]
fn ticks_agrees_with_the_interpreter() {
    must_agree(
        "ticks-read",
        r"game TicksRead { target: dmg, edition: 1 }
var now: u32 = 0
var low: u8 = 0
var even: bool = false
var big: u32 = 0
fn later(n: u32) -> u32 {
  return ticks + n
}
scene S {
  every frame {
    now = ticks
    low = (ticks % 256) as u8
    even = ticks % 2 == 0
    big = later(70000)
  }
  loop { yield }
}
start S
",
        &ticks(5),
    );
}
