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

/// Leaf dxb8Ne: by a whole power of two (2, 4, 32), the product is the
/// other side shifted left, wherever the constant stands; negative and
/// fractional values, which the shift keeps exact.
const WHOLES: &str = r#"game FxWholes { target: dmg, edition: 1 }
var f: fx = -1.5
var g: fx = 0
var h: fx = 0
var p: px = -3.25
var q: px = 0
var r: px = 0
var n: u8 = 0
var m: px = 0
scene S {
  every frame {
    f += 0.1171875
    p += 1.375
    g = f * 2.0
    h = 4.0 * f
    q = p * 32.0
    r = 2.0 * p
    n = (n + 1) & 3
    m = 32.0 * (n as px)
  }
}
start S
"#;

#[test]
fn a_fixed_point_product_by_a_whole_power_of_two_agrees_with_the_interpreter() {
    must_agree("fxmul-wholes", WHOLES, &ticks(12));
}

#[test]
fn a_fixed_point_product_by_a_whole_power_of_two_calls_no_multiplication() {
    let asm = crate::built_roms::lowered("fxmul-wholes.ldh", WHOLES)
        .expect("it emits")
        .1;
    let code = &asm[asm.find("\nS0_B0:").expect("the first script")..];
    let code = &code[..code.find("\nSECTION").unwrap_or(code.len())];
    assert!(
        !code.contains("call Mul32"),
        "a whole power of two still multiplies"
    );
}
