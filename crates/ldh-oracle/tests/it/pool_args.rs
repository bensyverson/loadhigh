//! Pool parameters on the ROM (leaf 8jXhZR; patterns.md Errata 223): a
//! call passes a pool as its slot group's index, one byte in the callee's
//! frame, and a `for` over the parameter walks the group the byte names,
//! the body lowered once for each group the parameter's type admits.
//! Built through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// std.shmup's `advance(into: pool Projectile)` over two kinds' pools, a
/// kind's pool parameter passed on through a second `proc`, a `fn`
/// counting through one, a pool argument chosen by an `if`, and a `break`
/// out of a parameter's walk.
const ADVANCE: &str = r#"game PoolArgs { target: dmg, edition: 1 }
protocol Projectile { vel: vel2 }
actor Shot: Projectile 8x8 {
  vel: vel2 = (0, 0)
  hp: u8 = 1
}
actor Bolt: Projectile 8x8 {
  hp: u8 = 3
  vel: vel2 = (0, 0)
}
pool shots: Shot[3]
pool bolts: Bolt[2]
pool spare: Shot[2]
var t: u8 = 0
var n: u8 = 0
var big: u8 = 0
proc advance(into: pool Projectile) {
  for b in into {
    b.pos += b.vel
  }
}
proc heal(xs: pool Shot, by: u8) {
  for s in xs {
    s.hp +%= by
  }
}
proc heal_twice(xs: pool Shot) {
  heal(xs, 1)
  heal(xs, 2)
}
fn strong(xs: pool Shot) -> u8 {
  var k: u8 = 0
  for s in xs {
    if s.hp > 20 {
      k += 1
      break
    }
  }
  return k
}
scene S {
  every frame {
    t += 1
    advance(shots)
    advance(bolts)
    heal_twice(if t % 2 == 0 { shots } else { spare })
    big = strong(shots)
    n = strong(spare)
  }
  spawn Shot(pos: (8, 8), vel: (1, 0)) in shots
  spawn Bolt(pos: (16, 8), vel: (0, 1)) in bolts
  wait 2
  spawn Shot(pos: (8, 24), vel: (2, 1)) in shots
  spawn Bolt(pos: (24, 8), vel: (1, 1)) in bolts
  loop { yield }
}
start S
"#;

#[test]
fn pools_passed_to_procs_and_fns_agree() {
    must_agree("pool-args", ADVANCE, &ticks(24));
}
