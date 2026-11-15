//! Leaf rFk4FV: the value and statement forms Pong brought to the backend,
//! at boundaries Pong does not reach, built and run against the
//! interpreter: `abs`, `sign`, negation, `min` and `max` across the `i8`
//! range, an `if` expression, an enum member, a store through an `on hit`
//! binder, a pool spawn's `else`, and `rand`.

use crate::rv114_probes::{must_agree, ticks};

#[test]
fn pongs_value_forms_agree_at_their_boundaries() {
    must_agree(
        "pongforms",
        r"game PongForms { target: dmg, edition: 1 }
enum Mode { idle, busy }
var s: i8 = -125
var a: i8 = 0
var g: i8 = 0
var n: i8 = 0
var lo: i8 = 0
var hi: i8 = 0
var m: Mode = Mode.idle
var e: u8 = 0
var r: u8 = 0
var full: u8 = 0
var hits: u8 = 0
sprite dot 8x8 (d)
pool bs: B[2]
actor B 8x8 sprite dot {
  k: u8 = 0
  on hit C as c { c.k += 1 }
}
actor C 8x8 sprite dot {
  k: u8 = 0
  every frame { hits = k }
}
scene S {
  spawn C(pos: (10, 10))
  spawn B(pos: (12, 12)) in bs
  spawn B(pos: (14, 14)) in bs
  spawn B(pos: (16, 16)) in bs else { full = 1 }
  every frame {
    a = abs(s)
    g = sign(s)
    n = -s
    lo = min(s, -3)
    hi = max(s, 4)
    e = if s < 0 { 7 } else { 9 }
    m = if s > 0 { Mode.busy } else { Mode.idle }
    r = rand(3, 9)
    s +%= 25
  }
  loop { yield }
}
start S
",
        &ticks(24),
    );
}
