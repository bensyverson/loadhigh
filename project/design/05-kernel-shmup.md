# LoadHigh: the shmup kernel, `std.shmup`

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md), under [05-runtime-kernels.md](05-runtime-kernels.md) ▸ Kernels. Written 2026-11-09 (sixteenth session, leaf `k4N9jX`) for the example-games test (leaf `TLRpK3`), on the model of ▸ `std.platformer` ▸ The bodies. It replaces 05's four-line sketch of the shmup.

Evidence markers are the design set's: **[V]** verified against a named source, **[I]** inference with the arithmetic shown, **[R]** recollection.

**What this part holds.** Ben's direction for the shmup was "push the envelope" (leaf `Jj4eY1`, note of 2026-11-09): at the bullet limit the oldest bullet is recycled so the screen stays full, the ship has a recovering shield on B, and weapons stack and evolve as the player levels. That needs three pieces of language and runtime that edition 1 does not build, and one kernel:

| piece | what it is | where its meaning lands |
|---|---|---|
| pool parameters | a callee may spawn into, walk and kill in a pool the caller passes | [03-types.md](03-types.md) ▸ Callables ▸ Pool parameters (rulings ▸ Twenty-eighth round 6, Thirty-first round 3) |
| recycling pools | `pool shots: Shot[32] recycle`: a spawn into a full pool replaces the oldest member | [04-semantics.md](04-semantics.md) §3 ▸ Recycling pools (Thirty-first round 1) |
| sprite cycling | `sprites cycle keep Ship`: more objects than the machine draws take turns | 04 §7 ▸ Sprites (Thirty-first round 2); ▸ Sprite cycling below |
| byte angles | `rotated` and `angle_of`, in 256ths of a turn | already ruled (rulings ▸ Twenty-sixth round 2; [triage](../2026-11-09-invented-names-triage.md)); the kernel adds no built-in |
| `std.shmup` | moving and culling bullets, patterns, homing, orbits, a pulse, the shield, auto-fire, ranks, wave helpers | this part |

## What it looks like in a game

The paper shmup ([`fixtures/parse/s4/shmup.ldh`](../../fixtures/parse/s4/shmup.ldh)) written against this kernel. A bullet is now **data**: a kind with a velocity and no script, moved by one kernel loop.

```ldh
use std.shmup { Projectile }

let SHIELD = shmup.ShieldSpec(full: 120, drain: 2, cost: 40, regen: 1, rest: 30)
table guns: shmup.Gun (pace, count, gap, speed) {
  PEA:    8 1 0 4
  TWIN:   8 2 6 4
  TRIPLE: 7 3 10 4.5
}

actor Ship 16x16 hitbox 4x4 at (6, 6) sprite ship {
  ward: shmup.Shield = shmup.Shield()
  gun: guns.Row = .PEA
  cool: u8 = 0
  hit: bool = false
  on hit EBullet as b {
    kill b
    let took = shmup.absorb(&ward, SHIELD)        // true: the shield paid for it
    if !took { hit = true }
  }
  every frame {
    shmup.shield(&ward, SHIELD, held.b)
    if held.a {
      let fired = shmup.auto(&cool, guns[gun], shots, pos + (4, -8), 192)   // 192 is straight up
      if fired { play shoot_sfx }
    }
  }
}

actor Shot: Projectile 8x8 sprite shot { vel: vel2 = (0, 0) }
actor EBullet: Projectile 8x8 sprite ebullet { vel: vel2 = (0, 0) }
pool shots: Shot[8] recycle
pool ebullets: EBullet[32] recycle

actor Turret 16x16 sprite turret {
  every 45 {
    if Ship.alive { shmup.aimed(ebullets, pos + (4, 12), Ship.pos + (8, 8), 1.5) }
  }
}
pool turrets: Turret[2]

scene Stage {
  hud top 1
  map sky
  sprites cycle keep Ship
  every frame {
    shmup.advance(shots)                          // move, and remove what left the screen
    shmup.advance(ebullets)
  }
  spawn Ship(pos: (72, 120))
  wait 60
  await shmup.stream(darts, (24, -16), (24, 0), 5, 20)   // five darts, 24 px apart, 20 ticks apart
  wait until darts.count == 0
}
```

Every effect is visible where it happens: `shots` and `ebullets` name the pools that get spawned into and culled, `&ward` and `&cool` the records that get written, and `held.b` the button, which is the author's choice and not the kernel's.

## The language and runtime under it

Each is stated in full in the part named in the table above; this section is the summary a kernel author needs, and the reasons.

**Pool parameters.** `into: pool Projectile` takes one of the caller's pools whose kind conforms to the protocol. Inside, `spawn Projectile(pos: p, vel: v) in into` spawns a member, setting the protocol's fields and the root `Actor`'s; `for b in into`, `any`, `all` and `into.count` read it; **`kill b` removes a member reached through it** (ruled, Thirty-first round 3); and the pool may be passed on to another callee. A pool is a parameter only: never a field, a local or a result. The proposal's two unverified lowering points check out against the pattern table as far as it goes: a spawn site stores only its arguments after `call __spawn` (patterns ▸ K3), so a kind's defaults are the routine's, reached through the pool descriptor, and a protocol spawn needs nothing a concrete one lacks [I: the row lists no default stores at the site; the routine's body is not in the table]; and `__spawn` returns the slot base in `HL`, which with the generation is a `P?` (03 ▸ Protocols, cost).

**Recycling pools.** In a pool declared `recycle`, a spawn that finds no free slot replaces the pool's **oldest member**, the one spawned earliest. The old member dies at the statement and the new one takes its slot, so the spawn cannot fail and its result is not optional. It suits anything where the newest matters most: bullets, particles, afterimages, damage numbers. Cost: two bytes a slot for the spawn order, and no scan [I].

**Sprite cycling.** The Game Boy draws 40 objects, and the first 10 on any line. A scene that declares `sprites cycle` rebuilds the object table in a different order each tick, so that when there are too many, actors take turns and none is permanently invisible. `keep K, …` names kinds that never take a turn out: they go into the table first on every tick. ▸ Sprite cycling below.

**Byte angles.** An angle is a `u8`, 256 to a turn, 0 pointing right and 64 down: the index of the `SIN` table (04 §6). It is already ruled (rulings ▸ Twenty-sixth round 2, answering S4's G43), with two built-ins: `angle_of(v: vel2) -> u8` and `rotated(v: vel2, by: u8) -> vel2`. With `aim(from, to, speed, dirs)` they are all the kernel needs, and it wraps them in two small `fn`s of its own, `heading(a, speed)` and `bearing(from, to)` (▸ The kernel, angles).

> **Corrected 2026-11-09, the same session.** This paragraph first proposed three new built-ins, `angle`, `direction` and `heading`, as open question 65, having missed that the Twenty-sixth round had ruled the unit and `rotated` and `angle_of`. The bodies are rewritten onto the ruled built-ins and the question is withdrawn.

## Sprite cycling

**The declaration.** `sprites cycle` or `sprites cycle keep Ship, Boss`, in a scene's body beside `hud` and `map`. It is a fixed fact about the scene, so the checker and `ldh budget` know it, and W-OAM-OVERSUBSCRIBED does not fire for a scene that declares it. It replaces the sketch's `shmup.flicker()`, a call the checker could not see and that had no way to name what must stay solid.

**What is fixed here** (the contract; 04 §7 states it normatively):

1. **Kept kinds first.** Each tick, phase 6 places the visible actors of kept kinds in slot order, then the rest, the **cycled** actors, in the order the cycle rule gives. Actors are placed whole: an actor whose objects do not all fit the table is not drawn that tick.
2. **Kept kinds are checked at compile time.** Their worst case is the sum over kept kinds of capacity × objects per sprite. Over the table's 40 it is D-CYCLE-KEEP-OVER. At 10 or fewer, no line can drop a kept object, so "never flickers" is a static guarantee. Between 11 and 40 it is W-CYCLE-KEEP-LINE: a line that holds more than 10 kept objects still drops one.
3. **One rule, shared.** The order of the cycled actors is one function of a small per-scene state and the tick's visible actors, which the interpreter and the ROM's `std` build both call, as they share the write queue's shaping function (04 §7). The state is in the trace's `display` and compared, so a pixel test means the same on both sides.
4. **What the rule must guarantee.** Spec H6 exactly: 12 one-object actors on a line are each drawn in at least one of every two ticks. And no actor that stays on screen goes undrawn forever, whatever the arrangement.
5. **A side effect.** Where two sprites overlap at the same x, the one earlier in the table is on top [R: Pan Docs ▸ OAM ▸ Drawing priority], so with cycling on, which of two cycled sprites is on top can change from tick to tick. Kept sprites are always above cycled ones at equal x.

**The rule: sweep and reverse** (chosen by leaf `alb2e9` against a model of the hardware limits, [`scripts/sprite_cycle_sim.py`](../../scripts/sprite_cycle_sim.py), whose `Cycle.order` is the reference the runtime's build must reproduce). The cycled actors have **ordinals**: their slots' places in the scene's walk, Q of them, fixed at compile time. The state is four bytes a scene: an anchor `a`, a cut `c`, a flag `back`, and `dist`, how far the current sweep has come. **D** is the largest step of 8 or less that shares no factor with Q, also fixed at compile time. Each tick:

1. Walk the ordinals forward from `c`, wrapping at Q, placing each live cycled actor whole while it fits the room the kept actors left. Stop at the first that does not fit; `v` is the number of ordinals passed before it, or Q if all fitted.
2. Write the placed actors after the kept ones: in walk order on a forward tick, in reverse on a backward one.
3. After a forward tick: `c += D`, `dist += D`, and the next tick is backward. After a backward tick: `dist += v`; if `dist >= Q` the sweep is over, so `a += D`, `c = a`, `dist = 0`; otherwise `c += v`. The next tick is forward.

So when everything fits the table, ticks alternate forward and reversed, and the start moves on by D each pair. Over the table, each backward tick also moves past what was just placed, and every sweep restarts at the anchor.

**What it guarantees** (figures from `python3 -B -I scripts/sprite_cycle_sim.py`; "run" is the longest stretch of ticks an actor goes undrawn):

- **Every other tick, on a line that is not too crowded.** Each actor on a line is drawn in at least one of two consecutive ticks when the scene fits the table on both, no actor joins the line between them, and n + K + h ≤ 2r + 1: n the cycled objects on the line, K the most of them any D consecutive ordinals hold, h the widest actor's objects on the line, and r = 10 less the kept objects on the line. [I: under an exact reversal an actor is drawn in one of the two ticks when the objects up to it, counted from the front or the back, are at most r, and the two counts sum to n + h; moving the start by D puts at most K more ahead. A random search of 766 fitting scenes that meet the condition found no violation, `scripts/sprite_cycle_search.py`, seed 7.] For spec H6, 12 + 7 + 1 = 20 ≤ 21, and the model's run is 1. In practice the condition is 12 or 13 one-object actors on a line with nothing kept on it.
- **Nothing starves, in any arrangement.** Each sweep begins with a forward tick at the anchor, whose actor is first in the table and so is drawn; the anchor moves D a sweep, and D shares no factor with Q, so it reaches every ordinal within Q sweeps. The proven bound is loose (2PQ − 1 ticks, P the pairs a sweep can last: 23 for H6's scene, 79 for 40 on a line). **Search evidence, not a guarantee:** over 1,088 scenarios (every total from 41 to 120 on one to six lines, mixed 1-, 2- and 8-object actors, actors spawning and dying every tick) the worst run was 49 and nothing starved (`python3 -B -I scripts/sprite_cycle_search.py`).
- **Typical figures** (worst run, with the best any rule could do in brackets): the paper shmup with its darts clear of the bullets 1 [1]; its fullest tick, darts on the bullets' line, 4 [2]; 20 on one line 2 [1]; 30 on one line 6 [2]; 40 on one line 8 [3]; 48 on two lines 4 [2]; 120 on one line 28 [11]; 100 drifting bullets 5 [2].
- **Where it is weak:** far over the table with most actors on one line, or 8-object actors on crowded lines. Doing better needs a count of objects per line at run time, which costs more than the build itself.

**No rule that cannot see positions can promise every other tick up to 20 on a line** and also starve nothing at 21 [I: argued in leaf `alb2e9`'s note, not searched], so the condition above stops short of 2r.

**Rejected** (figures from `scripts/sprite_cycle_search.py --rule X`): no anchor, 26 of the 1,088 scenarios starve; a half-window step over the table, worst run 84; the first rule tried (the start drifting 8 every 16 ticks), 17 on the paper shmup.

**Cost** [I: instruction counts, not measured]: about 15–20 M-cycles per slot visited and 16–24 per object written, so about 2,000–2,500 M with 72 cycled slots and a full table; the state update is a few adds and compares, with no multiply or divide. (**Revision 862 (2026-11-20, leaf `jGCy30`):** measured on the cartridge as built (ldh-gb sprites.asm ▸ `CycleOrder`, Errata 245): a scene of 32 cycled slots, 40 objects of 42 placed and a kept ship, worst tick 16,877 M against 13,391 M for the same scene without `sprites cycle`, about 3,500 M more, roughly 110 M a slot visited (`ldh measure … --logic-ticks 90` on crates/ldh-oracle/tests/it/sprite_cycle_rom.rs's program with flat black art). The estimate above was low by about half: each slot visit recomputes its entry's address and reads the walk's state from WRAM, which a tighter loop would keep in registers.) An actor larger than the room the kept kinds leave can never be placed; the checker refuses it, D-CYCLE-ACTOR-TOO-BIG. (Corrected 2026-11-20 by review rv177: this said "not yet a code" after the code existed.)

**Hardware facts** [V Pan Docs ▸ OAM, read 2026-11-09 by leaf `alb2e9`]: the table holds 40 objects; a line shows the first 10 in table order; an object off the sides of the screen still counts toward its lines' 10.

**Objects are 16 lines tall.** Every object is 8×16 on the `dmg` target (05 ▸ Sprites and OAM), so an 8×8 bullet covers 16 scanlines for the 10-per-line count though it draws on 8. A band of bullets crowds a line sooner than its art suggests; the simulator models it.

## The kernel

Records configure, procs step, tasks run over ticks; nothing here is syntax, and the kernel owns no state (05 ▸ Kernels). ldh-std embeds these blocks as `std/shmup.ldh`, byte for byte (`crates/ldh-std/tests/it/design_blocks.rs`), so a game reaches them with `use std.shmup` (**Revision 3 (2026-11-13, leaf `1Kvtb8`):** new; the module was listed unembedded until a spawn through a pool parameter's protocol typed, leaf `ggrXPO`).

```ldh
// std.shmup. Angles are u8, 256 to a turn: 0 points right, 64 down. Speeds are fx.
let SCREEN_W: i16 = 160                      // the dmg screen; the profile's when a second target exists
let SCREEN_H: i16 = 144

protocol Projectile { vel: vel2 }            // anything the kernel fires and moves

record Gun {                                 // one level of one weapon: a fan of `count`, `gap` apart
  pace: u8,                                  // ticks between volleys, 1 or more
  count: u8 = 1, gap: u8 = 0,
  speed: fx,
}
record ShieldSpec {
  full: u8 = 120,                            // the most energy
  drain: u8 = 2, cost: u8 = 40,              // per tick held up; per hit absorbed
  regen: u8 = 1, rest: u8 = 30,              // per tick down; ticks before it starts to refill
}
record Shield { energy: u8 = 120, up: bool = false, resting: u8 = 0 }
record Rank { xp: u16 = 0, level: u8 = 1, next: u16 = 10 }

// ---- every tick -----------------------------------------------------------------

proc advance(into: pool Projectile) {        // move every member; remove those off the screen
  for b in into {
    b.pos += b.vel
    if offscreen(b) { kill b }
  }
}

fn offscreen(a: Actor, margin: u8 = 16) -> bool {   // wholly off, for a sprite up to `margin` px a side
  let x = (a.pos.x as i16) - (camera.x as i16)
  let y = (a.pos.y as i16) - (camera.y as i16)
  let m = margin as i16
  return x <= -m || x >= SCREEN_W || y <= -m || y >= SCREEN_H
}
```

```ldh
// ---- patterns: each spawns into the caller's pool ---------------------------------

proc aimed(into: pool Projectile, from: v2, at: v2, speed: fx) {
  spawn Projectile(pos: from, vel: aim(from, at, speed, 256)) in into
}

proc fan(into: pool Projectile, from: v2, toward: u8, count: u8, gap: u8, speed: fx) -> u8 {
  var a = fan_first(toward, count, gap)      // `count` shots centered on `toward`
  var n: u8 = 0
  repeat count {
    if let b = spawn Projectile(pos: from, vel: heading(a, speed)) in into { n += 1 }
    a = turned(a, gap)
  }
  return n                                   // how many the pool took
}

proc burst(into: pool Projectile, from: v2, count: u8, phase: u8, speed: fx) -> u8 {
  let gap = (256 / (count as u16)) as! u8    // `count` shots evenly round the circle
  var a = phase
  var n: u8 = 0
  repeat count {
    if let b = spawn Projectile(pos: from, vel: heading(a, speed)) in into { n += 1 }
    a = turned(a, gap)
  }
  return n
}

task spiral(into: pool Projectile, from: v2, first: u8, count: u8, gap: u8, pace: u8, speed: fx) {
  var a = first                              // one shot every `pace` ticks, turning `gap` each time
  repeat count {
    spawn Projectile(pos: from, vel: heading(a, speed)) in into
    a = turned(a, gap)
    wait pace
  }
}

task stream(into: pool Actor, from: v2, step: v2, count: u8, pace: u8) {
  var p = from                               // a wave: `count` actors, `step` apart, `pace` ticks apart
  repeat count {
    spawn Actor(pos: p) in into
    p += step
    wait pace
  }
}
```

```ldh
// ---- weapons ----------------------------------------------------------------------

proc auto(inout cool: u8, g: Gun, into: pool Projectile, from: v2, toward: u8) -> bool {
  if cool > 0 {                              // call it on every tick the trigger is held
    cool -= 1
    return false
  }
  cool = g.pace -| 1                         // a volley every `pace` ticks: 0, pace, 2·pace, …
  let n = fan(into, from, toward, g.count, g.gap, g.speed)
  return n > 0
}

proc home(b: Projectile, at: v2, turn: u8, speed: fx) {    // steer b toward `at`, `turn` at most per call
  let cur = angle_of(b.vel)
  let want = bearing(b.pos, at)
  let off = ((want as i16) - (cur as i16)) as! i8          // the short way round, -128 to 127
  let d = clamp(off as i16, -(turn as i16), turn as i16)
  b.vel = heading(((cur as i16) + d) as! u8, speed)
}

fn nearest(of: pool Actor, to: v2) -> Actor? {             // by |dx| + |dy|; the first on a tie
  var best: Actor? = none
  var best_d: i16 = 32767
  for a in of {
    let d = abs((a.pos.x as i16) - (to.x as i16)) + abs((a.pos.y as i16) - (to.y as i16))
    if d < best_d {
      best_d = d
      best = a
    }
  }
  return best
}

proc orbit(orbs: pool Actor, center: v2, radius: u8, phase: u8) {   // place the members evenly on a circle
  if orbs.count == 0 { return }
  let gap = (256 / (orbs.count as u16)) as! u8
  var a = phase
  for o in orbs {
    let u = heading(a, 1)
    o.pos = (center.x + (u.x as px) * (radius as px), center.y + (u.y as px) * (radius as px))
    a = turned(a, gap)
  }
}

proc pulse(victims: pool Actor, center: v2, radius: u8) -> u8 {     // remove every member in the box; how many
  let r = radius as i16
  var n: u8 = 0
  for v in victims {
    let dx = abs((v.pos.x as i16) - (center.x as i16))
    let dy = abs((v.pos.y as i16) - (center.y as i16))
    if dx <= r && dy <= r {
      kill v
      n += 1
    }
  }
  return n
}
```

```ldh
// ---- the shield, and ranks ----------------------------------------------------------

proc shield(inout s: Shield, k: ShieldSpec, want: bool) {   // every tick; `want` is the author's button
  if want && s.energy > 0 {
    s.up = true
    s.energy -|= k.drain
    s.resting = k.rest
  } else {
    s.up = false
    if s.resting > 0 { s.resting -= 1 } else { s.energy = min(s.energy +| k.regen, k.full) }
  }
}

proc absorb(inout s: Shield, k: ShieldSpec) -> bool {       // on a hit: true when the shield took it
  if !s.up { return false }
  s.energy -|= k.cost
  s.resting = k.rest
  if s.energy == 0 { s.up = false }
  return true
}

proc gain(inout r: Rank, n: u16, step: u16) -> bool {       // true on the call that reaches a level
  r.xp +|= n
  if r.xp < r.next { return false }
  r.level +|= 1
  r.next +|= step
  return true
}

// ---- angles ---------------------------------------------------------------------------

fn heading(a: u8, speed: fx) -> vel2 { return rotated((speed, 0), a) }         // `speed` along angle a

fn bearing(from: v2, to: v2) -> u8 { return angle_of(aim(from, to, 1, 256)) }  // the angle from one point to another

fn turned(a: u8, by: u8) -> u8 { return ((a as u16) + (by as u16)) as! u8 }   // a + by, round the circle

fn fan_first(toward: u8, count: u8, gap: u8) -> u8 {        // toward - gap·(count - 1)/2
  let half = (((gap as u16) * ((count -| 1) as u16)) / 2) as! u8
  return turned(toward, turned(~half, 1))
}
```

**How the pieces answer Ben's three directions.**

- *The screen stays full.* The author declares the bullet pools `recycle`. Every pattern spawns through the pool it is passed, so at the limit each new bullet replaces the oldest one and no pattern has a failure path to write.
- *A shield on B that recovers.* `shield` is called every tick with `held.b` and `absorb` from the ship's `on hit`. Held up it drains `drain` a tick; a hit it absorbs costs `cost`; down, it waits `rest` ticks and then refills by `regen` a tick. With the defaults a full shield holds 60 ticks, or three hits, and refills in two seconds after half a second's rest [I: 120 ÷ 2; 120 ÷ 40; 120 ÷ 1 ticks at 60 a second; 30 ticks].
- *Weapons that stack and evolve.* A weapon level is a `Gun` row in the author's own table, so the game's feel is data the author owns. A ship carries a few rows and a cooldown each, and calls `auto` once per weapon per tick: weapons stack by being several calls, and evolve by a slot naming a better row. `gain` turns points into levels; the level-up choice is the author's `menu` inside `suspend others`. The other weapon shapes are `orbit` (members of a pool circling the ship), `home` with `nearest` (missiles), `burst` and `spiral` (area fire), and `pulse` (clear what is near).

**What the kernel does not do.** It installs no handlers (rulings ▸ Twenty-sixth round 6): what a bullet does when it hits is the author's `on hit`. It ships no actors: kinds carry sprites, and assets are the author's. And it holds nothing it spawned across a wait.

### Typing notes

(Parts 3 and 4 as written, with the pool parameter rules of 03; each step that is not obvious.)

- *Pool parameters.* `advance(shots)` passes a pool of `Shot`, which conforms to `Projectile`; `stream(darts, …)` and `orbit`, `pulse`, `nearest` take `pool Actor`, which every pool satisfies. `spawn Projectile(pos: …, vel: …) in into` sets one protocol field and one root field; every other field of the author's kind takes its default, so a kind that needs more (the paper dart's `x0`) sets it in its own script from `pos`. `auto` passes its pool on to `fan`.
- *Spawn results.* A spawn through a pool parameter is a `P?` whether or not the pool passed is `recycle`, since the callee cannot know; `fan` and `burst` count with `if let`, and `aimed`, `spiral` and `stream` use the statement form, which may fail silently.
- *Kills.* `advance` and `pulse` kill members of the pool they are passed, so at each call the pool's kind counts as killed for D-REF-ACROSS-WAIT (03 ▸ Actor references). That is no new restriction for bullets, which a recycling pool already makes killable.
- *Angles wrap on purpose.* Angle sums are written in `u16` or `i16` and narrowed with `as!`, which is never checked, so going round the circle is not reported as an overflow by the interpreter's debug check: `turned`, `home`'s `off` (the difference taken as `i8` is the short way round) and its new heading. `~half` then `turned(…, 1)` is the two's-complement negation, for the same reason.
- *Widths.* `(gap as u16) * ((count -| 1) as u16)` is taken in `u16`, at most 255 × 254, since a `u8` product would overflow, which stops the interpreter (04 §6); `-|` keeps `u8`, so a `count` of 0 gives 0, not −1. `256 / (count as u16)` is `u16`; a `count` of 0 divides by zero, which the interpreter stops on (a precondition, below). `cool = g.pace -| 1` stays `u8`. `(a.pos.x as i16) - (camera.x as i16)` is `i16 − i16`, an `i16`; both conversions floor and fit, since a `px`'s integer part is an `i16`. `-(turn as i16)` is a minus on a signed value (D-NEGATE-UNSIGNED does not apply).
- *Fixed point.* `b.pos += b.vel` is `v2 += vel2`, exact. `heading(a, 1)` takes the literal as `fx`; `(u.x as px) * (radius as px)` is `px × px`, a `px`, so a radius up to 255 is exact; an integer meets fixed point only through a written cast (04 §6).
  > **Revision 2 (2026-11-11, rulings ▸ Fifty-second round 1 and 2, question 384, leaf `ajGZFM`):** `orbit` read `(u.x as px) * radius`, a `px` times a `u8`, and `fan_first` `gap * (count -| 1)`, a `u8` product the old rows widened to `u16`; under the hard line the first is D-MIXED-TYPES and the second would overflow, so both casts are written, in forms that check clean under the old rows too with the same values. These two bullets said `gap * (count -| 1)` "is `u8 × u8`, a `u16` that cannot wrap" and `(u.x as px) * radius` "is `px × u8`, a `px`". The cost is a `px × px` product (04 §6 ▸ Rounding) where the old row named `px × int`; it is per member per call, at most a pool's size.
- *Angles from the ruled built-ins.* `heading` passes `(speed, 0)` where `rotated` expects a `vel2`, so the tuple and its literal take that type. `bearing` asks `aim` for a unit-speed velocity at 256 directions, which is the unsnapped angle's cosine and sine, and reads its angle back; it costs a lookup more than a built-in two-point angle would, which is the price of adding none.
- *Callables and effects.* Everything that spawns, kills or writes through `inout` or an actor is a `proc`; `spiral` and `stream` wait, so they are tasks and take no `inout`; `offscreen`, `nearest`, `turned` and `fan_first` only read. Each proc call is a statement or a whole right-hand side (`let n = fan(…)`, `let took = shmup.absorb(…)`). No proc calls `rand`, so patterns are the same on every run.
- *Exclusivity.* `orbit` and `pulse` write or kill through `pool Actor`, which can reach any actor's `pos`. So `shmup.orbit(orbs, Ship.pos, 24, t)` is refused: it passes by value a place the callee can write (03 ▸ Parameters; D-EXCLUSIVITY). The author passes a computed center, `Ship.pos + (4, 4)`, or a local, which names no place. `home(m, Ship.pos, …)` is legal as written: `home` writes only `Projectile.vel`.
- *Loops.* `for` over a pool and `repeat count` are bounded by construction. `count` is bound to a literal or a table cell at each call, so the compiler specializes it (06 ▸ Optimization passes 2) and `ldh budget` charges the exact figure; a `count` it cannot evaluate is charged 255.
- *A task's arguments.* `spiral` and `stream` read `from` after a wait. A task's by-value arguments are copied into its frame at the call, so a pattern keeps the origin it was given while its caller moves ([open question 66](11-open-questions.md), ruled in rulings ▸ Thirty-third round 3; 03 ▸ Callables ▸ Parameters).
- *Preconditions, not checked:* `burst`'s `count` and `Gun.pace` are at least 1; `spiral`'s and `stream`'s `pace` is at least 1 (`wait 0` is D-WAIT-ZERO for a constant, and stops the interpreter for a variable, a debug check, [04-semantics.md](04-semantics.md) §4; **Revision 1 (2026-11-11, leaf `cLnmx7`):** the interpreter waited one tick there, as `yield` does, until rulings ▸ Fiftieth round 2 made this sentence true); `home`'s `turn` is at most 127; a sprite passed to `offscreen` is no wider or taller than its `margin`.

**Bit-determinism.** Integers and fixed point only, one rounding rule per operation (04 §6); `aim`, `rotated` and `angle_of` are table lookups from `ldh-tables`, shared by both executors; no `rand`; pool walks visit slots in index order; and a recycling pool's victim is fixed by spawn order, which is compared state (04 §3 ▸ Recycling pools).

### Cost, and what fits in a frame

All figures here are estimates [I: composed from `project/design/patterns.md`'s rows and S7's measurements, not measured; ±40%], for S7's successor to test. A frame is 17,556 M-cycles.

| piece | per unit | source |
|---|---|---|
| `advance`, per live member | ≈ 170 M | two 24-bit adds of a sign-extended 16-bit value ≈ 45 M each, `offscreen` ≈ 60 M inlined, the loop's slot test 20 M [V 06 ▸ Resume] |
| `advance`, per free slot | 11 M | the slot test, skipped [V 06 ▸ Resume] |
| a collision pair that misses on x | 58–63 M | [V S7 ▸ FVf] |
| a pair that overlaps on x | 95–100 M | [V S7 ▸ FVf] |
| the object table, per one-object actor | ≈ 100 M | half of S7's ≈ 200 M per two-object actor [V S7 ▸ Where a worst tick goes], halved [I] |
| the table's clear | 960 M, or the tail only | [V S7] |
| `heading` | ≈ 300 M | `rotated` of a vector whose y is the constant 0: two table reads and two `fx × fx` products once the zero terms fold (four products, ≈ 600 M, if they do not) |
| `angle_of`, and `aim` at 256 directions | ≈ 350 M, ≈ 650 M | `angle_of`: one 16-bit divide (S7 measured a `u16 / u8` at 260 M) and a table read; `aim` adds two products. `bearing` is both, ≈ 1,000 M |
| `aimed` | ≈ 900 M | `aim` and `__spawn` |
| `home` | ≈ 1,650 M | `angle_of`, `bearing`, `heading`; call it every few ticks, not every tick |

**The full envelope does not fit at 24-bit positions.** A tick of the example at its fullest, with 32 enemy bullets, 8 shots, 8 two-object foes and the ship:

| part of the tick | M-cycles [I] |
|---|---|
| `advance` over 32 + 8 live members | 6,800 |
| ship × 32 bullets, 32 pairs, mostly missing | ≈ 2,000 |
| 8 shots × 8 foes, 64 pairs | ≈ 4,000 |
| the object table, full at 40 objects | ≈ 4,000 |
| the ship, eight foes' own logic, the walk, the VBlank handler | ≈ 2,500 |
| **total** | **≈ 19,300, 110% of a frame** |

So at that load the game drops below 60 ticks a second: the tick model makes that a slowdown, not a glitch (04 §1), which is what the hardware's own shmups did. With 64 bullets it is about 150%. Three levers, in the order to try them:

1. **16-bit positions per kind** (backlog, 2026-11-07, "would be un-parked by S7's figure"). A bullet never leaves the screen's neighborhood, so 8.8 would do; S7 put a missing pair at about 40 M against 60 [I, S7 ▸ FVf], and the adds in `advance` halve. The table above becomes about 13,700 M, 78% [I: 40 × 90 + 96 × 40 + 4,000 + 2,500]. [Open question 67](11-open-questions.md) asks whether to un-park it for this game.
2. **Fewer pairs.** Collision pairs are per `on hit` declaration, so 8 shots against three foe kinds is every shot against every foe. A game at the limit keeps the shot pool small.
3. **`asm` with a `model`** for `advance`, which is one tight loop.

`ldh budget` reports the static bound and `ldh measure` the truth; no cycle figure is an error (rulings ▸ Twelfth round 25).

### Checked against the spec

Specs H1–H8 ([specs.md](../bakeoff/specs.md) ▸ 5), by reading the bodies [I: no model has been run on them; the kernel's `test` blocks are the check when it is built]:

- **H1** (a shot on frames 0, 8, 16, …, never more than 4): `auto` with `pace: 8` fires on the first held tick and every 8th after. "Never more than 4" is a pool of 4 that is not `recycle`: `fan` then counts 0 and `auto` returns false, so no sound plays for a shot that was not fired (the bake-off's shmup CANNOT, 01 ▸ Fallible spawn).
- **H2** (the fifth dart at t = 60 + 4 · 20): `stream(darts, (24, -16), (24, 0), 5, 20)` spawns at ticks 0, 20, 40, 60 and 80 of its call. The sine sway is the dart's own script.
- **H3** (aim error at most 360°/16): `aimed` is `aim` at 256 directions, unsnapped. The octant table is exact to half a byte angle, 0.7° [I: `ATAN` rounds to the nearest of 256 directions; 360 ÷ 256 ÷ 2], plus the whole-pixel rounding of the two points.
- **H4**, **H7**, **H8**: scene script, the author's invulnerability counter and `suspend others`; no kernel piece.
- **H5** (a three-way spread at ±20°): `fan(ebullets, from, shmup.bearing(from, ship), 3, 14, 1.5)`. A gap of 14 byte angles is 19.7° [I: 14 × 360 ÷ 256].
- **H6** (12 bullets on a line, each drawn in one of every two frames): `sprites cycle`, whose rule must meet it (▸ Sprite cycling 4).

### Gaps these bodies hit

Each is a design question. The bodies use the recommended answer.

- **SG-1. Withdrawn.** It asked for an angle unit and three built-ins; both were already ruled (above, corrected).
- **SG-2. Is a task's by-value argument copied at the call?** Rulings ▸ Twenty-eighth round 8 made a by-value argument a reference for the length of the call, which for a task spans waits. *Ruled* (rulings ▸ Thirty-third round 3): a task copies its by-value arguments into its frame at the call; only procs and fns borrow. [Open question 66](11-open-questions.md).
- **SG-3. The budget needs 16-bit positions.** Above. *Recommend:* un-park the backlog item for kinds that opt in. [Open question 67](11-open-questions.md). (**Revision 1562 (2026-11-22, leaf `k4N9jX`):** ruled 2026-11-10, rulings ▸ Thirty-fourth round 6, [question 67](11-answered-questions.md) (c): measure first, then un-park if the measurement agrees; the condition is on the backlog entry, and positions stay 24-bit. Nothing else here waits on a ruling: pool parameters, recycling pools and `sprites cycle` are in 02, 03, 04 and 08 and built in ldh-check, the interpreter and the cartridge, and question 66 is applied.)
- **SG-4. A kernel cannot name the screen's size.** `offscreen` writes 160 and 144, the `dmg` profile's figures, as module constants. *Recommend:* leave it until a second target exists, then read them from the profile (the portability audit's rule for `std`).
- **SG-5. Calls the integrator made in the recycling rule,** which Ben may overrule (04 §3 ▸ Recycling pools): the victim is the oldest member even when another member was killed earlier in the tick and still holds its slot; the victim's `finally` bodies run at the replacing statement; and the spawn order is compared state in the trace.
