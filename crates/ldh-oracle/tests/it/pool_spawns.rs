//! A spawn into a pool parameter on the ROM (leaf DBSJsf; 03 ▸ Pool
//! parameters): `spawn Shot(…) in into` and `spawn Projectile(…) in into`,
//! the group chosen at run time by the parameter's byte, the actor made of
//! that group's kind. std.shmup's `fan`, `burst` and `aimed` are this.
//! Built through gbcli and compared with the interpreter tick by tick.

use crate::rv114_probes::{must_agree, ticks};

/// A protocol spawn into pools of two kinds (the fields set by the
/// protocol's names, a kind's own default left alone), a kind's spawn into
/// a `Shot` pool parameter, the result of a protocol spawn as `P?` counted
/// with `if let`, a pool that fills up, and one passed to a proc that
/// passes it on.
const SPAWNS: &str = r#"game PoolSpawns { target: dmg, edition: 1 }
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
var made: u8 = 0
var t: u8 = 0
proc advance(into: pool Projectile) {
  for b in into {
    b.pos += b.vel
  }
}
proc fire(into: pool Projectile, from: v2, dx: i8) -> u8 {
  var n: u8 = 0
  repeat 2 {
    if let b = spawn Projectile(pos: from, vel: (dx as fx, 1)) in into { n += 1 }
  }
  return n
}
proc plain(into: pool Shot, at: v2) {
  spawn Shot(pos: at, hp: 9) in into
}
proc through(into: pool Projectile) {
  fire(into, (40, 40), 2)
}
scene S {
  every frame {
    t += 1
    advance(shots)
    advance(bolts)
    advance(spare)
  }
  made = fire(shots, (8, 8), 1)
  made += fire(bolts, (16, 8), -1)
  made += fire(shots, (24, 8), 3)
  plain(spare, (80, 80))
  through(bolts)
  wait 2
  made += fire(spare, (8, 24), 2)
  loop { yield }
}
start S
"#;

#[test]
fn spawns_into_pool_parameters_agree() {
    must_agree("pool-spawns", SPAWNS, &ticks(12));
}

/// A `par` whose branch awaits is refused by name, and the name says
/// `par`, not `race` (the report's "reported as race"): the ROM does not
/// build an `await` in a branch of either.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_par_branch_that_awaits_is_refused_as_a_par() {
    crate::rv114_probes::agrees_or_is_refused(
        "par-awaits",
        r#"game ParAwaits { target: dmg, edition: 1 }
var a: u8 = 0
task w(n: u8) {
  wait n
  a += 1
}
scene S {
  par { await w(3) } with { await w(5) }
  loop { yield }
}
start S
"#,
        &ticks(10),
        "a `par` branch that awaits or cuts",
    );
}
