//! `sin` and `cos` of a constant in an array rule, folded at build time
//! (leaf DBSJsf): a `let` array built by `[for i in a..b: … sin(…) …]`
//! needs no generator script. The interpreter folds through the same
//! ldh-tables `SIN`, so the ROM's table and its reads agree.

use crate::rv114_probes::{must_agree, ticks};

const RULES: &str = r#"game SinRules { target: dmg, edition: 1 }
let WAVE: i8[64] = [for i in 0..64: (sin(i as u8 * 4) * 32) as i8]
let RING: vel2[16] = [for i in 0..16: (cos(i as u8 * 16) * 1.5, sin(i as u8 * 16) * 1.5)]
let SWAY: i8[64] = [for i in 0..64: round(sin((i * 4) as u8) * 32) as i8]
let FLOORS: i8[64] = [for i in 0..64: floor(sin((i * 4) as u8) * 32) as i8]
let CEILS: i8[64] = [for i in 0..64: ceil(cos((i * 4) as u8) * 32) as i8]
var t: u8 = 0
var s: i8 = 0
var f: i8 = 0
var c: i8 = 0
var w: i8 = 0
var r: vel2 = (0, 0)
scene S {
  every frame {
    t +%= 5
    w = WAVE[t % 64]
    s = SWAY[t % 64]
    f = FLOORS[t % 64]
    c = CEILS[t % 64]
    r = RING[t % 16]
  }
  loop { yield }
}
start S
"#;

#[test]
fn array_rules_over_sin_and_cos_fold_and_agree() {
    must_agree("sin-rules", RULES, &ticks(40));
}
