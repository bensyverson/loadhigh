//! Leaf s0NPO7: a scalar fixed-point `*` by a constant power of two at most
//! 1 on the ROM, as a right shift (04 §6: the product shifted right
//! arithmetically, so it floors, as the shift does). The scroller's Lift
//! steps by `(sign(dx) as fx) * 0.5`. Built through gbcli and compared with
//! the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// Negative values whose halves are not exact (raw -3 halves to -2: floor),
/// a constant on either side, and the Lift's own step.
const HALVES: &str = r#"game FxHalves { target: dmg, edition: 1 }
var f: fx = -1.5
var g: fx = 0
var h: fx = 0
var k: fx = 0
var d: i16 = -48
var s: fx = 0
var e: fx = 0
scene S {
  every frame {
    f -= 0.01171875
    g = f * 0.5
    h = 0.125 * f
    k = f * 1.0
    s = (sign(d) as fx) * 0.5
    d = -d
    e = (f * 0.5) * 0.5
  }
}
start S
"#;

#[test]
fn a_fixed_point_product_by_a_power_of_two_agrees_with_the_interpreter() {
    must_agree("fxmul-halves", HALVES, &ticks(12));
}
