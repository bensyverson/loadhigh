# Kernel audit: std.shmup

> **Ben's rulings (2026-11-22, session 83):** S1 (a): the shield and the ranks stay in std.shmup. The principle behind them: build what a game is likely to use, keep game rules (a response, a policy) out of the kernels or offered as a default built on a neutral part, and grow a kernel only when several games in its genre reach for the same thing, which rounds of agentic game design will show.

2026-11-22, leaf `q3mNuZ` (agent kern83). Part of the kernel audit; the principle, the model and the other kernels are in [the platformer's doc](2026-11-22-kernel-audit-platformer.md). Design: [05-kernel-shmup.md](design/05-kernel-shmup.md).

**Verdict:** std.shmup is a box of separate parts over the program's pools, and composes well: each pattern spawns into a pool the program names, `auto` fires from a `Gun` the program tables, and every button is the program's (`shield` takes `want`, not B). One question is about scope, not shape.

## Questions for Ben

**S1. Do the shield and the ranks belong in the kernel, or in the shmup game?** `Shield`, `ShieldSpec`, `shield`, `absorb`, `Rank` and `gain` came from one game's design (Ben's "push the envelope" direction for the shmup, leaf `Jj4eY1`), before the Ninety-first round ruled that a feature one game wants is written in that game. They hold no screen, word or button, and every number is a parameter, so they pass "kernels are general"; they fail "grows from repeated need" only if that applies to what is already built.
- (a) Keep them in std.shmup.
- (b) Move them into the shmup example when the example-games run (`TLRpK3`) builds it, and keep the kernel to bullets, patterns, `home`, `orbit`, `pulse`, `auto` and the angle helpers.
- **Recommend (a).** They are small, parameterized and general (any meter that drains, recovers and absorbs; any level curve), and moving them out costs a design pass for no new power. (b) if the Ninety-first round is meant to apply to built kernels too.

## What is already the caller's

- **The kinds and pools.** Any kind conforming to `Projectile`, in any pool, `recycle` or not; `stream` spawns into any pool of actors.
- **The patterns' numbers** (count, gap, pace, speed, phase) and **the weapons** (a `Gun` table, and which row the ship holds).
- **The buttons**: `auto` is called while the program's trigger is held; `shield` is given the program's `want`.
- **What a hit means**: `absorb` says whether the shield paid; killing, scoring, levels and what a level buys are the program's.
- **Which sprites stay solid**: `sprites cycle keep …` is the scene's declaration.

## What is baked in

| baked in | status |
|---|---|
| `advance` removes anything wholly off the screen, 16 px a side | fine: a bullet that wraps or bounces is the program's own three-line loop |
| `pulse` kills what it reaches | fine: a bomb that damages is the program's own loop over the pool |
| the screen's size (160×144) | parked (05-kernel-shmup ▸ SG-4) until a second target |
| byte angles, 256 a turn | ruled (rulings ▸ Twenty-sixth round 2) |

## Two uses

Both check clean (`cargo run -q -p ldh -- check FILE`) on `wt/kern83` at 229002c0. Neither carries a test: the interpreter does not yet run a built-in the firing path calls (a test that holds A stops with "the interpreter does not run this built-in call yet").

**Minimal: a ship that fires.** One gun, one pool, one call to move and cull.

```ldh
game Pew { target: dmg, edition: 1 }

use std.shmup { Projectile }

sprite ship 16x16 (idle)
sprite shot 8x8 (dot)

let PEA = shmup.Gun(pace: 8, speed: 4)

actor Ship 16x16 sprite ship {
  cool: u8 = 0
  every frame {
    if held.left { pos.x -= 1 }
    if held.right { pos.x += 1 }
    if held.a { shmup.auto(&cool, PEA, shots, pos + (4, -8), 192) }   // 192 is straight up
  }
}

actor Shot: Projectile 8x8 sprite shot { vel: vel2 = (0, 0) }
pool shots: Shot[8]

scene Stage {
  every frame { shmup.advance(shots) }       // move every shot, remove those off the screen
  spawn Ship(pos: (72, 120))
  loop { yield }
}

start Stage
```

**Sophisticated: a wave, a boss, homing missiles, orbiting options, a shield, a bomb and guns that level up.** The bomb's rule and what a level buys are the program's.

```ldh
game Swarm { target: dmg, edition: 1 }

use std.shmup { Projectile }

sprite ship 16x16 (idle)
sprite shot 8x8 (dot)
sprite missile 8x8 (dart)
sprite orb 8x8 (ball)
sprite dart 16x16 (fly)
sprite boss 32x32 (core)
sfx shoot_sfx boom_sfx level_sfx

table guns: shmup.Gun (pace, count, gap, speed) {
  PEA:    8 1 0 4
  TWIN:   8 2 6 4
  TRIPLE: 7 3 10 4.5
}
let SHIELD = shmup.ShieldSpec(full: 120, drain: 2, cost: 40, regen: 1, rest: 30)

var rank: shmup.Rank = shmup.Rank()
var bombs: u8 = 2

actor Ship 16x16 hitbox 4x4 at (6, 6) sprite ship {
  ward: shmup.Shield = shmup.Shield()
  gun: guns.Row = .PEA
  cool: u8 = 0
  spin: u8 = 0
  on hit EBullet as b {
    kill b
    let took = shmup.absorb(&ward, SHIELD)   // true: the shield paid for it
    if !took { kill }
  }
  every frame {
    if held.left { pos.x -= 1.5 }
    if held.right { pos.x += 1.5 }
    shmup.shield(&ward, SHIELD, held.b && !held.a)
    if held.a {
      let fired = shmup.auto(&cool, guns[gun], shots, pos + (4, -8), 192)   // 192 is straight up
      if fired { play shoot_sfx }
    }
    if pressed.select && bombs > 0 {         // the bomb is the program's rule: what it clears, and how many
      bombs -= 1
      shmup.pulse(ebullets, pos + (8, 8), 48)
      play boom_sfx
    }
    spin = shmup.turned(spin, 4)
    shmup.orbit(orbs, pos + (4, 4), 20, spin)
  }
  every 30 {                                 // a missile a half second, which homes on the nearest dart
    if missiles.count < 2 { spawn Missile(pos: pos + (4, 0), vel: (0, -2)) in missiles }
  }
}

actor Shot: Projectile 8x8 sprite shot {
  vel: vel2 = (0, 0)
  on hit Dart as d {
    kill d
    let up = shmup.gain(&rank, 3, 10)        // a level every 10 xp, 3 a dart
    if up { level_up() }
    kill
  }
}
actor Missile: Projectile 8x8 sprite missile {
  vel: vel2 = (0, 0)
  every frame {
    if let d = shmup.nearest(darts, pos) { shmup.home(self, d.pos, 4, 2) }
  }
}
actor EBullet: Projectile 8x8 sprite shot { vel: vel2 = (0, 0) }
actor Orb 8x8 sprite orb { }
actor Dart 16x16 sprite dart {
  every frame { pos.y += 0.75 }
  every 60 {
    if Ship.alive { shmup.aimed(ebullets, pos + (4, 12), Ship.pos + (8, 8), 1.25) }
  }
}
actor Boss 32x32 sprite boss {
  loop {
    await shmup.spiral(ebullets, pos + (12, 24), 0, 24, 11, 3, 1)
    wait 30
    shmup.burst(ebullets, pos + (12, 24), 12, 8, 1.5)
    wait 30
  }
}

pool shots: Shot[8] recycle
pool missiles: Missile[2]
pool ebullets: EBullet[32] recycle
pool orbs: Orb[2]
pool darts: Dart[6]

proc level_up() {                            // what a level buys is the program's: here, the next gun
  play level_sfx
  if !Ship.alive { return }
  if Ship.gun == .PEA { Ship.gun = .TWIN } else if Ship.gun == .TWIN { Ship.gun = .TRIPLE }
}

scene Stage {
  sprites cycle keep Ship
  every frame {
    shmup.advance(shots)
    shmup.advance(missiles)
    shmup.advance(ebullets)
  }
  spawn Ship(pos: (72, 120))
  spawn Orb(pos: (0, 0)) in orbs
  spawn Orb(pos: (0, 0)) in orbs
  wait 60
  await shmup.stream(darts, (24, -16), (24, 0), 5, 20)
  wait until darts.count == 0
  spawn Boss(pos: (64, 16))
  loop { yield }
}

start Stage
```
