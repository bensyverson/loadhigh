//! The byte-angle built-ins on the ROM (leaf DBSJsf; 04 ▸ 6 ▸ Byte
//! angles): `angle_of`, `rotated` and `aim` read ldh-tables' `SIN` and
//! `ATAN`, so the ROM's lookups, products and one 24-bit divide must give
//! the interpreter's numbers bit for bit, over every quadrant and octant.
//! Built through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A different vector every tick (a step of 29 round the byte, so 60 ticks
/// meet 60 distinct values in every quadrant), its angle, its rotation by
/// that byte, and an `aim` at it from a point at three direction counts.
const ANGLES: &str = r#"game Angles { target: dmg, edition: 1 }
var t: u8 = 0
var vx: fx = 0
var vy: fx = 0
var ang: u8 = 0
var turned: vel2 = (0, 0)
var full: vel2 = (0, 0)
var eight: vel2 = (0, 0)
var four: vel2 = (0, 0)
var gap: u8 = 0
scene S {
  every frame {
    t +%= 29
    vx = ((t as! i8) as fx) * 0.75
    vy = (((t *% 7) as! i8) as fx) * 0.5
    ang = angle_of((vx, vy))
    turned = rotated((vx, vy), t)
    let to: v2 = (((t as! i8) as px) + 40, (((t *% 7) as! i8) as px) + 40)
    full = aim((40, 40), to, 2.0, 256)
    eight = aim((40, 40), to, 1.5, 8)
    four = aim((40, 40), to, 3.25, 4)
    gap = angle_of(full) -% ang
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_angle_builtins_agree_over_every_quadrant() {
    must_agree("angles", ANGLES, &ticks(70));
}

/// The two forms the std module's `heading` and `bearing` take: a vector
/// built from a constant zero, and `angle_of` of an `aim` result, through
/// a `fn` (a K1 routine, so the built-ins run in a frame).
const IN_FNS: &str = r#"game AngleFns { target: dmg, edition: 1 }
var t: u8 = 0
var a: u8 = 0
var v: vel2 = (0, 0)
fn heading(a: u8, speed: fx) -> vel2 { return rotated((speed, 0), a) }
fn bearing(from: v2, to: v2) -> u8 { return angle_of(aim(from, to, 1, 256)) }
scene S {
  every frame {
    t +%= 23
    v = heading(t, 1.5)
    a = bearing((80, 72), (((t as! i8) as px) + 80, (((t *% 3) as! i8) as px) + 72))
  }
  loop { yield }
}
start S
"#;

#[test]
fn heading_and_bearing_through_fns_agree() {
    must_agree("angle-fns", IN_FNS, &ticks(70));
}
