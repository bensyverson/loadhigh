//! std.shmup on the ROM (leaf DBSJsf): every member the module has, run by
//! a scene, built through gbcli and compared with the interpreter tick by
//! tick. `ldh help std shmup` presents the module as the way to build the
//! genre, so each member must reach a ROM.

use crate::rv114_probes::{must_agree, ticks};

const HEAD: &str = r#"game StdShmup { target: dmg, edition: 1 }
use std.shmup { Projectile }
actor Shot: Projectile 8x8 { vel: vel2 = (0, 0) }
actor Foe 8x8 { hp: u8 = 1 }
pool shots: Shot[12] recycle
pool foes: Foe[4]
var n: u8 = 0
var a: u8 = 0
var cool: u8 = 0
var hits: u8 = 0
var level: bool = false
var near: u8 = 0
var shield: shmup.Shield = shmup.Shield()
var rank: shmup.Rank = shmup.Rank()
let GUN: shmup.Gun = shmup.Gun(pace: 3, count: 3, gap: 10, speed: 1.5)
let SPEC: shmup.ShieldSpec = shmup.ShieldSpec()
"#;

/// `fan`, `burst`, `aimed`, `auto` and `advance` into a `recycle` pool.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_volleys_and_weapons_agree() {
    let src = format!(
        "{HEAD}{}",
        r#"scene S {
  every frame {
    shmup.advance(shots)
    let fired = shmup.auto(&cool, GUN, shots, (80, 100), 192)
    if fired { hits += 1 }
  }
  n = shmup.fan(shots, (80, 20), 64, 3, 12, 1.5)
  n += shmup.burst(shots, (40, 40), 5, 7, 1.25)
  shmup.aimed(shots, (20, 20), (100, 120), 2.0)
  wait 4
  shmup.aimed(shots, (140, 10), (30, 130), 0.75)
  loop { yield }
}
start S
"#
    );
    must_agree("std-shmup-volleys", &src, &ticks(40));
}

/// `spiral` and `stream`, the module's tasks, and the angle helpers.
#[test]
fn tasks_and_angles_agree() {
    let src = format!(
        "{HEAD}{}",
        r#"scene S {
  every frame {
    shmup.advance(shots)
    a = shmup.bearing((80, 72), (shots_x(), 20))
  }
  await shmup.spiral(shots, (80, 40), 0, 6, 11, 2, 1.5)
  await shmup.stream(foes, (16, 16), (24, 0), 3, 3)
  loop { yield }
}
fn shots_x() -> px { return 100 }
start S
"#
    );
    must_agree("std-shmup-tasks", &src, &ticks(40));
}

/// `home`, `nearest`, `orbit`, `pulse`, `shield`, `absorb`, `gain`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_homing_orbits_pulses_shields_and_ranks_agree() {
    let src = format!(
        "{HEAD}{}",
        r#"scene S {
  every frame {
    for s in shots { shmup.home(s, (60, 100), 6, 1.5) }
    shmup.advance(shots)
    shmup.shield(&shield, SPEC, hits < 20)
    if let f = shmup.nearest(foes, (80, 80)) { near = f.pos.x as! u8 }
    shmup.orbit(foes, (80, 72), 24, a)
    a +%= 5
    hits += 1
    if hits % 7 == 0 {
      let took = shmup.absorb(&shield, SPEC)
      if took { n += 1 }
    }
    let up = shmup.gain(&rank, 3, 5)
    if up { level = !level }
    if hits == 30 { n += shmup.pulse(foes, (80, 72), 30) }
  }
  spawn Foe(pos: (10, 10), hp: 4) in foes
  spawn Foe(pos: (70, 90)) in foes
  spawn Foe(pos: (120, 40), hp: 2) in foes
  shmup.fan(shots, (80, 20), 64, 3, 12, 1.5)
  loop { yield }
}
start S
"#
    );
    must_agree("std-shmup-misc", &src, &ticks(40));
}
