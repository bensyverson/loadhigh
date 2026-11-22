# Kernel audit: std.platformer

> **Ben's rulings (2026-11-22, session 83):** P1 (b): a `Controls` value instead of reading the buttons, `try_jump` returning whether it jumped, `fn pad()`; P2 (a): `Hit.hazard`, `State.hurt` dropped, the plat traces re-frozen; P3 (b): pure camera functions in a small new module, the program assigning `camera`. The principle behind them: build what a game is likely to use, keep game rules (a response, a policy) out of the kernels or offered as a default built on a neutral part, and grow a kernel only when several games in its genre reach for the same thing, which rounds of agentic game design will show.

> **Applied (2026-11-22, leaf `PvAxmT`):** in std.platformer and 05 ▸ std.platformer (Revisions 1476, 1477). Two names differ from the questions below: `Controls`' jump release is `short`, since `cut` is reserved, and the camera module is **`std.framing`**, not `std.camera`, since a module named `camera` would hide the built-in `camera` wherever it is used (05 ▸ `std.framing`, Revision 1466). `touch` and `touch_row` no longer take the `State`. The frozen plat traces were edited, not re-run (fixtures/README.md ▸ traces/), and std/platformer.ldh is now tied to 05's blocks (leaf `YW2peP`).

2026-11-22, leaf `q3mNuZ` (agent kern83). One of five docs that audit each std kernel against the ruling "kernels are general; apps compose them" (rulings ▸ Eighty-fourth round 8; [05-runtime-kernels.md](design/05-runtime-kernels.md) ▸ Kernels), with Ben's 2026-11-14 addition that a caller "may have opinions about some things like camera control, physics, move types, etc.", and against its companion, "a kernel grows from repeated need" (rulings ▸ Ninety-first round 2): a feature one game wants is written in that game. The model is std.sequencer's split ([05-kernel-sequencer.md](design/05-kernel-sequencer.md) Revision 39: what is kept, what is the program's, what moved out, what is not the program's yet). The others: [grid](2026-11-22-kernel-audit-grid.md), [racer and bands](2026-11-22-kernel-audit-racer.md), [shmup](2026-11-22-kernel-audit-shmup.md), and [the unbuilt topdown, battle and blocks](2026-11-22-kernel-audit-unbuilt.md). `std.sound` and `std.hw.gb.reg` are out of scope: sound is the hardware service over the four voices (04 §7a), not a genre kernel, and reg is the Pan Docs register list.

**Verdict:** std.platformer already leans the right way. Its tuning, tile kinds, order of steps, camera and every response to what a step met are the program's. Three things are baked in that a caller may want to own; each changes the kernel's surface, so each is Ben's.

## Questions for Ben

**P1. Should the physics take the player's intent as a value, instead of reading the buttons?** Today `accelerate` reads `held.left`/`held.right` and `try_jump` reads `pressed.a`/`released.a`. So the jump is always A; an enemy, a replay, an attract-mode demo or a second character cannot use the kernel's physics; and `try_jump` does not say whether it jumped (the sophisticated use below has to infer it from `vel.y` to build a double jump). std.racer already does this (`drive` takes a `Controls`, so `autopilot` can drive).
- (a) Leave it.
- (b) A `Controls { dir: i8, jump: bool, cut: bool }` record; `accelerate(&vel, k, dir)`, `try_jump(&vel, &body, k, pad) -> bool`; `fn pad() -> Controls` reads the buttons, and `control(&vel, &body, k)` keeps its signature by calling `pad()`, so today's games do not change.
- (c) Only make `try_jump` return whether it jumped.
- **Recommend (b).** Behavior is unchanged and no example calls `accelerate` or `try_jump` directly (both games call `control` and `step`), so the frozen plat traces should reproduce. 05's bodies block and `platformer.ldh` change together (they match today, though no test ties them; see ▸ Seams).

**P2. Should a hazard be reported in `Hit`, like a pickup and the exit, instead of latched in `State.hurt`?** `touch` sets `body.hurt = true` and nothing in the kernel ever clears it: the game resets the whole `State`. What a hazard does (die, lose a heart, bounce, be ignored during mercy frames) is game policy, and every other overlap is already reported, not stored.
- (a) `Hit.hazard: bool`; `State` loses `hurt`; the two games set their own flag from `hit.hazard`.
- (b) Add `Hit.hazard` and keep `State.hurt` (two ways to read one fact).
- (c) Leave it.
- **Recommend (a).** Cost: `examples/platformer` and `examples/scroller` each change one `wait until body.hurt` line, and the frozen plat traces (`fixtures/traces/plat-{run,mash,exit}`) carry `hurt` in their layout and records, so they are re-frozen. If re-freezing S2's traces is not wanted, (c).

**P3. Should std offer a camera helper the program calls?** Three hand-written cameras in two games: the scroller's dead zone (`examples/scroller/scroller.ldh` ▸ `Play`, x 64 to 96) and its respawn centering, and the RPG's `place_camera`, which centers on both axes. Each clamps to the map with its size written as numbers (`128 * 8 - 160`, `40 * 16 - 160`). That is repeated need, but across genres, so it is not the platformer's.
- (a) Leave cameras in programs.
- (b) Pure functions in a small new module, say `std.camera`: `centered(target: v2, map) -> v2` and `trailed(camera: v2, target: v2, zone) -> v2`, the program writing `camera = …` itself, so the kernel never moves the camera for it.
- (c) The same functions in std.platformer.
- **Recommend (b).** A module name and its members are a new surface; look-ahead and room locks wait for a game that asks.

## What is already the caller's

- **The tuning**: `Body` (accel, decel, top speed, gravity, terminal speed, jump, release cut, coyote and buffer ticks, hitbox), a value the program passes each call. Water, ice or a heavy suit is a second `Body` the program picks per tick (the sophisticated use swims this way).
- **The order of the pieces.** `control` is `accelerate`, `apply_gravity`, `try_jump`; `step` is `move_x`, `move_y`, the ground bookkeeping and `touch`. A program calls the whole or the parts, skips one (a dash skips `accelerate` and gravity) or adds its own between them (a double jump after `try_jump`; the scroller's lift landing after `step`).
- **What a tile is.** The program's `tileprops` say which kinds are `solid`, `oneway`, `hazard`, `pickup` and `exit`; it may declare more of its own (`water`, `ladder`) and read them with `props_at`, as the kernel does (verified: the sophisticated use checks and its tests pass).
- **Every response.** `step` reports `Hit` (ground, exit, the first pickup); the program removes the coin, counts it, plays the sound, opens the door.
- **The camera.** The kernel never writes `camera` (Ben's 2026-11-14 note; confirmed by reading the source).
- **Enemies.** The walkers are the games' own; `solid_at` is the probe they use.

## What is baked in

| baked in | whose rule | status |
|---|---|---|
| reads the buttons (`held`, `pressed.a`, `released.a`) | the player's controls | P1 |
| `hurt` latched in `State` | game policy | P2 |
| 8-px tiles (`TILE_SHIFT`) | engine shape | ruled (rulings ▸ Twelfth round 11, PG-4), not re-asked |
| the five property names | engine vocabulary | ruled (Twelfth round 8, PG-1); a program adds its own beside them |
| one jump model: no slopes; one-way tiles only from above | mechanism | composable, below; slopes need a new `move_y` |
| the hitbox lives in `Body`, apart from the actor's `hitbox` | engine shape | not proposed; see the unbuilt doc's T1 |
| at most one pickup a tick ("another waits a tick") | mechanism | documented in `touch_row`; fine |

**Move types, piece by piece.** Composable today, with no kernel change: double jump (an air-jump count the program keeps, after `try_jump`), dash (skip `accelerate` and gravity for some ticks), swimming and low gravity (a second `Body`), ladders (skip `apply_gravity`, set `vel.y` from up and down; `move_y` still stops at solid cells), wall slide and wall jump (probe beside the box with `solid_at` or `col_blocks`; cap `vel.y` and push `vel.x` away). Not composable without writing a new `move_y` from the public helpers (`box_*`, `cell_of`, `cell_start`): slopes, and a ceiling one-way tile. No game asks for either.

## Not proposed, and why

- **A walker's edge-and-wall probe.** Both platformer games turn a walker with the same six lines (`solid_at` ahead at mid-height and at the feet). Not proposed: the scroller's walker is a copy of the platformer's, so this is one ask, not two, and it is six lines.
- **A landing primitive for moving platforms** (the scroller's `land`): ruled to wait for a second game (rulings ▸ Hundredth round 2, Ninety-first round 1).
- **Fewer map reads** (backlog ▸ 2026-11-19, which names this audit as its un-park trigger). It changes no surface and must keep the frozen traces; it is a cost lever, not a generality one. The audit finds no reason to un-park it before a game misses its frame; Hundred-sixth round 1 put it after edition 1.

## Two uses

Both check clean (`cargo run -q -p ldh -- check FILE`) and their tests pass (`cargo run -q -p ldh -- test FILE`: 1 and 2 pass), with `use std.platformer` as written, on `wt/kern83` at 229002c0.

**Minimal: a hero who runs and jumps.** The whole kernel in two calls a tick.

```ldh
game Hop { target: dmg, edition: 1 }

use std.platformer

sprite hero 16x16 (idle)
tiles t (empty, wall)
tileprops t { solid: [wall] }

map level cell 8 legend { '.': empty, '#': wall, '@': empty spawn Hero } """
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
{.*20}
@{.*19}
{.*20}
{#*20}
"""

let BODY = platformer.Body(
  accel: 0.125, decel: 0.25, max_x: 1.5, gravity: 0.25, max_fall: 4,
  jump: -4, release: -1, coyote: 6, buffer: 4,
)

actor Hero 16x16 hitbox 12x15 sprite hero {
  vel: vel2 = (0, 0)
  body: platformer.State = platformer.State()
  every frame {
    platformer.control(&vel, &body, BODY)
    platformer.step(&self.pos, &vel, &body, BODY, level)
  }
}

scene Main {
  map level
  loop { yield }
}

start Main

test M1 "the hero lands on the floor and stands" in Main {
  tick 60
  expect Hero.body.grounded
  expect Hero.pos.y == 120
}
```

**Sophisticated: double jump, dash, water and a dead-zone camera**, each the program's, built from the kernel's separate pieces. The `jumped` line is P1's evidence: without a result from `try_jump` the program guesses from `vel.y`.

```ldh
game Caves { target: dmg, edition: 1 }

use std.platformer

sprite hero 16x16 (idle, run1, run2, jump, fall)
tiles t (empty, wall, ledge, spike, coin, water)
tileprops t { solid: [wall], oneway: [ledge], hazard: [spike], pickup: [coin], water: [water] }
sfx coin_sfx hurt_sfx

// Wider than the screen: a ledge, spikes in the floor, and water at the right end.
map level cell 8 ram legend {
  '.': empty, '#': wall, '=': ledge, '^': spike, 'o': coin, '~': water,
} """
{.*32}
{.*32}
{.*32}
{.*32}
{.*32}
{.*32}
{.*32}
{.*32}
{.*12}o{.*19}
{.*10}====={.*17}
{.*32}
{.*32}
{.*32}
{.*20}o{.*11}
{.*32}
{.*24}{~*8}
{.*24}{~*8}
{#*16}{^*4}{#*12}
"""

// Two tunings: the program picks one each tick, so water is a Body, not a kernel feature.
let LAND = platformer.Body(
  accel: 0.125, decel: 0.25, max_x: 1.5, gravity: 0.25, max_fall: 4,
  jump: -4, release: -1, coyote: 6, buffer: 4,
)
let SWIM = platformer.Body(
  accel: 0.0625, decel: 0.125, max_x: 0.75, gravity: 0.0625, max_fall: 1,
  jump: -1.5, release: -1.5, coyote: 0, buffer: 0,
)
let START: v2 = (0, 112)
let DASH: fx = 3                             // px a tick for a dash's few ticks

var coins: u8 = 0

actor Hero 16x16 hitbox 12x15 sprite hero {
  vel: vel2 = (0, 0)
  body: platformer.State = platformer.State()
  air_jumps: u8 = 1                          // the program's double jump: one more jump in the air
  dash_left: u8 = 0                          // ticks of dash still to run
  dashed: bool = false                       // one dash per time in the air
  every frame { move(self) }
  loop {
    wait until body.hurt
    play hurt_sfx
    pos = START
    vel = (0, 0)
    body = platformer.State()
    yield
  }
}

// The kernel's pieces, called one by one: the program owns the order and what it skips.
proc move(h: Hero) {
  let k = if in_water(h.pos) { SWIM } else { LAND }
  if h.dash_left > 0 {                       // a dash skips accelerate and gravity: the speed holds
    h.dash_left -= 1
  } else {
    platformer.accelerate(&h.vel, k)
    platformer.apply_gravity(&h.vel, k)
  }
  let was_up = h.vel.y
  platformer.try_jump(&h.vel, &h.body, k)
  let jumped = h.vel.y == k.jump && was_up != k.jump
  if pressed.a && !jumped && !h.body.grounded && h.air_jumps > 0 {
    h.vel.y = k.jump                         // the second jump, in the air
    h.air_jumps -= 1
  }
  if pressed.b && !h.dashed && h.dash_left == 0 {
    h.vel = (if h.flip { -DASH } else { DASH }, 0)
    h.dash_left = 8
    h.dashed = !h.body.grounded
  }
  let hit = platformer.step(&h.pos, &h.vel, &h.body, k, level)
  if h.body.grounded {
    h.air_jumps = 1
    h.dashed = false
  }
  if hit.picked {
    settile(level, hit.pickup.x, hit.pickup.y, t.empty)
    coins += 1
    play coin_sfx
  }
  if held.left { h.flip = true }
  if held.right { h.flip = false }
  follow(h.pos)
}

fn in_water(p: v2) -> bool {                 // the program's own property, read the way the kernel reads `solid`
  let c = platformer.cell_of((p.x as i16) + 8)
  let r = platformer.cell_of((p.y as i16) + 8)
  return props_at(level, c, r).water
}

// The camera is the program's: a dead zone from x 64 to x 96, clamped to the map.
proc follow(p: v2) {
  let cx = p.x + 8
  var x = camera.x
  if cx > x + 96 { x = cx - 96 }
  if cx < x + 64 { x = cx - 64 }
  camera.x = clamp(x, 0, 32 * 8 - 160)
}

scene Main {
  map level
  spawn Hero(pos: START)
  loop { yield }
}

start Main

test S1 "a second press in the air jumps again" in Main {
  tick 30
  press a
  tick 10
  press a
  tick 2
  expect Hero.vel.y < 0
  expect Hero.air_jumps == 0
}

test S2 "the camera holds until the hero passes x 96" in Main {
  hold right until Hero.pos.x >= 100 within 200
  expect camera.x == Hero.pos.x + 8 - 96
}
```

## Seams, for whoever builds a ruling

- `crates/ldh-std/std/platformer.ldh` equals the two `ldh` blocks under 05-runtime-kernels.md ▸ std.platformer ▸ The bodies, apart from its two header comment lines and one blank line (checked 2026-11-22 with a scratch diff), but unlike grid, racer, bands, shmup, sound, sequencer and reg it is not in `crates/ldh-std/tests/it/design_blocks.rs`, so a drift would go unseen. Adding it there is a cheap guard to make with any P-change.
- The frozen traces `fixtures/traces/plat-*` must reproduce after P1; P2 re-freezes them.
- `ldh help std` is not built (`ldh: not_built: ldh help std is not built yet`), so agents learn kernels from 05 and the source today.
