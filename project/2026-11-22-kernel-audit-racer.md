# Kernel audit: std.racer and std.bands

> **Ben's rulings (2026-11-22, session 83):** R1 (a): the road's layout stays fixed for edition 1, said so in 05. **R2 (b), changed from the recommendation:** split detection from response: `fn rammed(car, cars) -> Rival?` reports the rival hit and changes nothing, and `bump` stays as the default response built on it, so a game can crash at once, count damage and crash at a maximum, or respond any other way without the kernel's halving of speed. Ben: "I just don't want the behavior 'we drop to 50% speed' to be hardcoded." std.bands: no question. The principle behind them: build what a game is likely to use, keep game rules (a response, a policy) out of the kernels or offered as a default built on a neutral part, and grow a kernel only when several games in its genre reach for the same thing, which rounds of agentic game design will show.

> **Applied (2026-11-22, leaf `PvAxmT`):** 05-kernel-racer.md Revisions 1468 and 1469. `bump` is built on a third member, `rams(car, c) -> bool`, which `rammed` uses too, so `bump` still answers every rival rammed in one tick in one pass.

2026-11-22, leaf `q3mNuZ` (agent kern83). Part of the kernel audit; the principle, the model and the other kernels are in [the platformer's doc](2026-11-22-kernel-audit-platformer.md). Design: [05-kernel-racer.md](design/05-kernel-racer.md).

**Verdict:** std.racer already separates the driving from the player: `drive` takes a `Controls` value, so the same step drives the player, `autopilot` or a recorded lap, and laps, gates, bumps and places are reported for the program to act on. What is baked in is the screen's shape: one road layout, as the sequencer's sixteen steps were. std.bands is two general table helpers, in scope, with no question.

## Questions for Ben

**R1. Should the road's screen layout be the program's?** The kernel fixes the horizon at line 80, the road on lines 72 to 143 in 64 rows, rivals drawn up to 255 units ahead in four sizes 32, 16, 8 and 4 px wide, and the 256×208 picture's layout (sky, haze, road, the road again with its stripes swapped). Its tables (`SWAY`, `ROLL`, `ROW_OF`, `LINE`) are built at compile time from those constants, and `show`, `line_of` and `road_mid` read them. A racer with its HUD at the bottom, a taller sky or other car art cannot use it.
- (a) Keep it fixed for edition 1, and say so in 05 as the kernel's fixed shape (the precedent: question 470, a sequencer part's sixteen steps, rulings ▸ Eighty-sixth round 2).
- (b) A `Road` geometry record the program passes to table builders (`let SWAY = [for i in 0..N: racer.sway_for(ROAD, i)]`) and to every read.
- **Recommend (a).** (b) reaches every read and every table, for a second layout no game has asked for; un-park it when one does.

**R2. Should `bump` leave the response to the program?** `bump` both finds a rear-end hit and applies one game's rule: the player's speed drops to half the rival's pace and the rival is put a car's length ahead.
- (a) Leave it.
- (b) Add `fn rammed(car: Car, cars: pool Rival) -> Rival?` (shmup's `nearest` shows the shape is expressible) and keep `bump` as the default response built on it.
- **Recommend (a)** until a racer asks for another response: (b) adds to the surface without breaking anything, so it can come later at no extra cost, and a program can already write its own response from `gap` and `lane`.

## What is already the caller's

- **The controls** (`Controls`), and so who drives: the player, `autopilot`, a replay.
- **The tuning** (`Tune`: top speed, acceleration, coasting, braking, steering, drift, the off-road cap) and **the track** (a table of `Segment`s: length, curve, hill, gate).
- **The rivals**: the program's kind conforms to `Rival` and lives in the program's pool; their pace each tick is the program's (the sophisticated use rubber-bands it).
- **What a lap, a gate or a bump means**: `travel` reports `Passed`, `bump` returns whether it hit; laps to win, a clock extended at gates, sounds and the HUD are the program's.
- **The bands themselves**: the `raster` declarations, which lines and which register, are the program's (the minimal use shows only the road's rows).

## What is baked in

| baked in | status |
|---|---|
| the screen layout and the tables built from it | R1 |
| `bump`'s response | R2 |
| `EASE` (ticks between steps of the shown curve) and `SKY_DRIFT` | not proposed: tuning no game has asked to change |

## std.bands

`wave_at(i, amp)` (a sine `amp` px deep, 32 lines long) and `bow_at(i, k)` (a road's bend, `k × (143 − line)² / 256`) are pure functions for building a band's table at compile time. Both are general. One limit, worth a comment in the source: `bow_at` wraps silently (`as! i8`) past 127, which on lines 72 to 143 means |k| ≤ 6, and above line 72 sooner (|k| ≤ 1 at line 0). The comment is not made here: bands.ldh is tied byte for byte to 05-kernel-racer.md, so it means editing both and re-freezing `fixtures/parse/design` on main.

## Two uses of std.racer

Both check clean (`cargo run -q -p ldh -- check FILE`) on `wt/kern83` at 229002c0. Neither carries a test.

**Minimal: one car on a straight road**, one band, no rivals.

```ldh
game Cruise { target: dmg, edition: 1 }

use std.racer

picture course 256x208 from "assets/bg/course.png"
sprite kart 32x16 (ahead)

let TUNE = racer.Tune()
table track: racer.Segment (length) {
  STRAIGHT: 400
}

var view: racer.View = racer.View()
var me: racer.Car = racer.Car()
var run: racer.Run = racer.Run()

raster stripes scroll.y {                    // one band: the road's rows, flat; no curve, no sky
  lines 72..144: racer.ROLL[view.y_row + (line as u16)]
}

actor Kart 32x16 sprite kart {
  every frame { pos.x = racer.car_x(me.lane, 32) }
}

scene Drive {
  raster stripes
  every frame {
    let pad = racer.Controls(gas: held.a, steer: (held.right as i8) - (held.left as i8))
    racer.drive(&me, TUNE, pad, 0)
    racer.travel(&run, track[run.seg], track.len, me.speed)
    racer.look(&view, track[run.seg], run.odo, me.speed)
  }
  blit(course, 0, 0)
  spawn Kart(pos: (64, 128))
  loop { yield }
}

start Drive
```

**Sophisticated: an attract mode, rubber-banded rivals, and a clock that gates extend.** The attract mode and the race run the same tick, `lap_tick`, with different `Controls`.

```ldh
game Rally { target: dmg, edition: 1 }

use std.racer { Rival }

picture course 256x208 from "assets/bg/course.png"
sprite kart 32x16 (ahead)
sprite rival 32x16 (near, mid, far, dot)
sfx crash_sfx gate_sfx

let TUNE = racer.Tune(top: 4.5, rough: 0.75)
table track: racer.Segment (length, curve, hill, gate) {
  GRID:   300  0  0 false
  SWEEP:  200 -4  0 false
  CREST:  150  0  3 true
  HAIR:   250  8 -2 false
  HOME:   100  0  0 true
}

var view: racer.View = racer.View()
var me: racer.Car = racer.Car()
var run: racer.Run = racer.Run()
var time: u16 = 0                            // ticks left in a race

raster curve scroll.x {
  lines 16..72: view.sky_x
  lines 72..144: racer.SWAY[view.x_row + (line as u16)] as! u8
}
raster hills scroll.y {
  lines 16..72: view.sky_y
  lines 72..144: racer.ROLL[view.y_row + (line as u16)]
}

actor Kart 32x16 sprite kart {
  every frame { pos.x = racer.car_x(me.lane, 32) }
}
actor Other: Rival 32x16 sprite rival {
  gap: px = 0
  lane: i8 = 0
  pace: fx = 2.5
  base: fx = 2.5                             // the program's rubber band: rivals ease off when far ahead
  every frame {
    pace = if gap > 200 { base - 0.5 } else if gap < -50 { base + 0.5 } else { base }
    frame = rival.frames[racer.size(racer.row_of(gap))]
  }
}
pool others: Other[3]

// One tick of the race, for the player or for the attract mode's driver: the kernel takes a
// Controls value either way.
proc lap_tick(pad: racer.Controls) -> bool {
  racer.drive(&me, TUNE, pad, view.bend)
  let hit = racer.bump(&me, others)
  if hit { play crash_sfx }
  racer.cruise(others, me.speed)
  let passed = racer.travel(&run, track[run.seg], track.len, me.speed)
  if passed.gate { time +|= 600 }       // a checkpoint extends the clock: the program's rule
  if passed.gate { play gate_sfx }
  racer.look(&view, track[run.seg], run.odo, me.speed)
  racer.show(others, view)
  return passed.lap && run.lap == 3
}

scene Attract {
  raster curve
  raster hills
  every frame {
    let done = lap_tick(racer.autopilot(me, view.bend))
    if done { goto Attract }
  }
  blit(course, 0, 0)
  spawn Kart(pos: (64, 128))
  spawn Other(gap: 40, lane: -32, pace: 2.5, base: 2.5) in others
  wait press start
  goto Race
}

scene Race {
  hud top 2
  raster curve
  raster hills
  over: bool = false
  every frame when !over {
    let pad = racer.Controls(gas: held.a, brake: held.b, steer: (held.right as i8) - (held.left as i8))
    let done = lap_tick(pad)
    time -|= 1
    if done || time == 0 { over = true }
  }
  every 6 {
    let rank = racer.place(others)
    text "P{rank}  LAP {run.lap}/3  T{time / 60:2}" at (0, 0)
  }
  time = 1800
  me = racer.Car()
  run = racer.Run()
  view = racer.View()
  blit(course, 0, 0)
  spawn Kart(pos: (64, 128))
  spawn Other(gap: 30, lane: -32, pace: 2.5, base: 2.5) in others
  spawn Other(gap: 70, lane: 32, pace: 3, base: 3) in others
  spawn Other(gap: 120, lane: 0, pace: 3.25, base: 3.25) in others
  wait until over
  center(if time == 0 { "TIME UP" } else { "FINISH" }, 8)
  wait press start
  goto Attract
}

start Attract
```

## Two uses of std.bands

Both check clean, as above.

**Minimal: heat haze**, one band from `wave_at`.

```ldh
game Haze { target: dmg, edition: 1 }

use std.bands

picture desert 256x144 from "assets/bg/desert.png"

let WAVE: i8[32] = [for i in 0..32: bands.wave_at(i, 3)]   // a sine 3 px deep, 32 lines long

var phase: u8 = 0

raster haze scroll.x {                       // the lower half wobbles like heat over sand
  lines 72..144: WAVE[((line as u16) + (phase as u16)) & 31] as! u8
}

scene Main {
  raster haze
  every frame { phase +%= 1 }
  blit(desert, 0, 0)
  loop { yield }
}

start Main
```

**Sophisticated: hills, a rolling sea and a bending road**, two bands on two registers, the road's table built from `bow_at` for seven bends.

```ldh
game Coast { target: dmg, edition: 1 }

use std.bands

picture coast 256x208 from "assets/bg/coast.png"

// A road that bends: for each bend -3 to 3, the shift of each of the 72 road lines, built
// once at compile time from bands.bow_at (at most 59 px at the nearest line, inside an i8).
let BOW: i8[504] = [for i in 0..504: bands.bow_at(72 + (i % 72), ((i / 72) as i8) - 3)]
let SWELL: i8[32] = [for i in 0..32: bands.wave_at(i, 2)]   // the sea's slow roll

var bend: i8 = 0                             // -3 to 3, the program's to steer
var sky: u8 = 0                              // the far hills' scroll
var tide: u8 = 0

raster sideways scroll.x {
  lines 0..40: sky                           // hills: one scroll for the whole band
  lines 40..72: 0                            // the sea does not move sideways
  lines 72..144: BOW[(((bend + 3) as u16) * 72) + (line as u16) - 72] as! u8
}
raster updown scroll.y {
  lines 40..72: SWELL[((line as u16) + (tide as u16)) & 31] as! u8
}

scene Main {
  raster sideways
  raster updown
  every frame {
    tide +%= 1
    if held.left && bend > -3 { bend -= 1 }
    if held.right && bend < 3 { bend += 1 }
    sky +%= (if bend > 0 { 1 } else if bend < 0 { 255 } else { 0 })
  }
  blit(coast, 0, 0)
  loop { yield }
}

start Main
```
