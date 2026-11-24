# LoadHigh: raster bands in full, sprite scaling, and the racer kernel, `std.racer`

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md), under [05-runtime-kernels.md](05-runtime-kernels.md) ▸ Kernels. Written 2026-11-10 (leaf `VUhtxg`) for the example-games test (leaf `TLRpK3`; rulings ▸ Twenty-ninth round 13, "a pseudo-3D racer"), on the model of [05-kernel-shmup.md](05-kernel-shmup.md). It replaces 05's two-line sketch of `std.bands`.

**Status: a design with three rulings outstanding.** Raster bands, `raster NAME` as a scene setting, byte-sized tables in ROM and frames of a sprite are all in the design or ruled already. Three things here are new and are put to Ben as questions 69, 70 and 71 (▸ Questions for Ben): a way to write a computed table, what two bands in one scene mean, and one object per non-empty cell of a sprite frame. Until they are ruled, nothing here is in parts 02, 04, 06, 08 or 09; ▸ Where it lands lists what each would gain. The kernel's bodies parse today. Two forms do not, and are shown in `text` blocks or as comments: the scene setting `raster NAME`, which is ruled but not yet in the parser (leaf `MtMvWz`), and the table form of question 69. (**Revision 30 (2026-11-10, review rv12 L4, leaf `W60lgB`):** stale: `raster NAME` is in both syntax checkers and ldh-check since leaf `MtMvWz` (02 ▸ `raster`, 08 ▸ D-RASTER-TARGET-TWICE), and questions 69 to 71 are ruled (rulings ▸ Thirty-third round), so this status no longer describes the parts.)

Evidence markers are the design set's: **[V]** verified against a named source, **[I]** inference with the arithmetic shown, **[R]** recollection.

**What this part holds.**

| piece | what it is | new? |
|---|---|---|
| raster bands as a service | what a scene's bands are, what an expression may hold, what two targets cost per line | the two-target rule is question 70; the rest restates 04 §7, 06 ▸ Interrupts and spike S3(c) |
| computed tables | `[for i in 0..N: f(i)]`, an array built from a pure expression | question 69 (S4's gap G50) |
| sprite scaling | sizes are frames of one sprite; a frame costs one object per non-empty 8 × 16 cell | question 71; it retires S4's gap G47 |
| `std.bands` | table entries for waves and bowed roads, and the recipes for parallax, wobble and a split | two `fn`s; no new language |
| `std.racer` | the road's tables, the view, driving, the track, rivals, laps and checkpoints | this part |
| `std.timeline` | input record and replay | **deferred**, with the reason (▸ What the kernel does not do) |

## What it looks like in a game

A three-lap race against rivals, on a road that bends and rolls. The background is one picture, 256 pixels wide and 208 tall: sky, a strip of haze, the road, and the road again with its stripes swapped. Nothing in the picture ever changes. Two bands choose, for each screen line, which row of it to show and how far sideways.

```ldh
game Racer { target: dmg, edition: 1 }

use std.racer
use std.racer { Rival }

picture course 256x208 from "assets/bg/course.png"
sprite kart 32x16 (ahead)
sprite rival 32x16 (near, mid, far, dot)     // one car at four sizes, each left-aligned in its frame
sfx crash from "assets/sfx/game.sfx"

let TUNE = racer.Tune()
table track: racer.Segment (length, curve, hill, gate) {
  GRID:   300  0  0 false
  SWEEP:  200 -4  0 false
  CREST:  150  0  3 true
  HAIR:   250  8 -2 false
  HOME:   100  0  0 true
}

var view: racer.View = racer.View()

raster curve scroll.x {
  lines 16..72: view.sky_x
  lines 72..144: racer.SWAY[view.x_row + (line as u16)] as! u8
}
raster hills scroll.y {
  lines 16..72: view.sky_y
  lines 72..144: racer.ROLL[view.y_row + (line as u16)]
}

actor Kart 32x16 sprite kart {
  every frame { pos.x = racer.car_x(Race.me.lane, 32) }
}

actor Other: Rival 32x16 sprite rival {
  gap: px = 0
  lane: i8 = 0
  pace: fx = 2.5
  every frame { frame = rival.frames[racer.size(racer.row_of(gap))] }
}
pool others: Other[5]

scene Race {
  hud top 2
  raster curve                               // the scene shows both bands (rulings ▸ Twenty-sixth round 2)
  raster hills
  sprites cycle keep Kart
  me: racer.Car = racer.Car()
  run: racer.Run = racer.Run()
  done: bool = false
  every frame when !done {
    let pad = racer.Controls(gas: held.a, brake: held.b, steer: (held.right as i8) - (held.left as i8))
    racer.drive(&me, TUNE, pad, view.bend)
    let hit = racer.bump(&me, others)
    if hit { play crash }
    racer.cruise(others, me.speed)
    let passed = racer.travel(&run, track[run.seg], track.len, me.speed)
    if passed.lap && run.lap == 3 { done = true }
    racer.look(&view, track[run.seg], run.odo, me.speed)
    racer.show(others, view)
  }
  every 6 {                                  // the status line costs about 800 M, so not on every tick
    let rank = racer.place(others)
    text "LAP {run.lap}/3  P{rank}  {me.speed:.1}" at (0, 0)
  }
  blit(course, 0, 0)
  spawn Kart(pos: (64, 128))
  spawn Other(gap: 30, lane: -32, pace: 2.5) in others
  spawn Other(gap: 70, lane: 32, pace: 3) in others
  spawn Other(gap: 120, lane: 0, pace: 3.25) in others
  wait until done
  center("FINISH", 8)
  wait press start
  goto Race
}

start Race
```

> **Corrected 2026-11-10 (leaf `MtMvWz`).** The two `raster` lines stood as comments "until the parser has it"; the setting is now in 02 (Revision 28) and both checkers, and the scene checks with them.

> **Revision 33 (2026-11-12, leaf `1Kvtb8`).** The bands read `racer.SWAY[view.x_row + line]` and `racer.ROLL[view.y_row + line]`, a `u16` meeting `line`, which is a `u8` (rulings ▸ Sixty-second round 2); under 04 §6's hard line two integer types that meet are refused (rulings ▸ Fifty-second round; the elaborator gives D-MIXED-TYPES, remedy `view.x_row + (line as u16)`), the rule Revision 32 applied to `line_of`. Each now widens `line` with a written `as u16`, which the band rule's list allows (▸ What a band expression may hold) and which today's checker also accepts; the values are the same. Found when ldh-std embedded the kernel as `std/racer.ldh` and this game was checked with `use std.racer` as written, rather than concatenated with the kernel (▸ Where it lands).

> **Revision 34 (2026-11-12, the integrator, leaf `1Kvtb8`).** `c.pos = (mid - …, y - 15)` stored two `i16`s into a `v2`'s `px` components, which rulings ▸ Fifty-ninth round 2 refuses (an integer value never goes into an `fx` or `px` place implicitly; the elaborator gives D-TYPE-MISMATCH, remedy `as`); each component now casts with `as px`, and ▸ What the kernel leans on ▸ Tuples said "each converting exactly", which that ruling overturned. Today's checker accepted both forms.

Every effect is visible where it happens. `&me`, `&run` and `&view` name the records that get written, `others` the pool that gets moved and placed, and the buttons are the author's: `drive` takes a `Controls` value, so the same step drives the player, an attract-mode driver (`racer.autopilot`) or a recorded lap. The bands read `view`, a `var`, because a band is a top-level item and a scene's fields are not in its scope.

## Raster bands, in full

**What the design already says** (restated; nothing in this paragraph is new). A band is a top-level item, `raster NAME TARGET { lines A..B: EXPR … }`, whose target is `scroll.x` or `scroll.y` (04 §7; D-RASTER-TARGET). Its expressions are `fn`-pure, and `line` may be used only as an index, so that the per-line work is a lookup (D-BAND-NOT-TABLE). A scene shows a band by naming it, `raster NAME`, beside `hud` and `map` (ruled, rulings ▸ Twenty-sixth round 2; [triage](../2026-11-09-invented-names-triage.md)). On the `dmg` target a stretch of lines whose value is the same on every line is one LYC entry, and a stretch that varies by line is a table in RAM that phase 6 fills and the HBlank interrupt reads, one write a line (05 ▸ Raster bands; 06 ▸ Interrupts). A band keeps running while its scene is suspended (04 §5). A test reads a line's value with `scroll_x_at(line)` and `scroll_y_at(line)` (the same ruling).

**What one line costs** [V [S3(c)(d)](../2026-11-07-spike-s3cd-stat.md)]: 54 M-cycles for a line of a per-line band, measured, against the frame's 17,556. The write lands in the line's horizontal blank in all 600 frames measured, with 10 objects on the line. A band's first line costs one LYC entry more, which waits up to a line, 114 M.

The racer needs more than that text settles, in three places.

### Two bands in one scene (question 70)

The road's curve moves each line sideways, and its hills and stripes choose which row of the picture each line shows. That is a `scroll.x` band and a `scroll.y` band on the same lines. The triage that the ruling adopted left "two `raster` settings driving the same target" to "a new code", and did not say what two settings on different targets mean. Proposed:

1. **A scene names at most one band for each target.** With edition 1's two targets that is at most two bands. Two settings whose bands share a target are D-RASTER-TARGET-TWICE, on the model of D-ASM-TARGET-TWICE (08). A third option, later bands overriding earlier ones line by line, was weighed and dropped: it makes a scene's picture depend on the order of two lines. (**Revision 30 (2026-11-10, review rv12 L4, leaf `W60lgB`):** superseded: rulings ▸ Thirty-third round 4 relaxed this, so several bands may move one target where their lines do not overlap, and D-RASTER-TARGET-TWICE is two bands giving one target a value on the same line, or one band named twice (04 §7 ▸ Raster bands).)
2. **A line a band does not name keeps the scene's ordinary scroll**, the camera's, as if no band were declared. So a band under a two-row HUD starts at line 16 and says nothing about the lines above it.
3. **The two bands are one schedule.** The compiler cuts the screen at every range boundary of either band. Each stretch between cuts is one of four kinds, and costs:

   | stretch | mechanism | cost per line |
   |---|---|---|
   | both values fixed for the frame | one LYC entry at its first line less one, which writes whichever changed | none; 114 M at most for the entry [V S3(c): a band's start waits for the blank as a split does] |
   | `scroll.x` by line | as measured | 54 M [V S3(c)] |
   | `scroll.y` by line | the same handler; the interrupt's first three instructions still write the horizontal scroll, which is unchanged | ≈ 60 M [I: 54, plus the second write's 6, with the same table read] |
   | both by line | two writes and two table reads | ≈ 66 M [I: 54 + `ldh a,[hNextY]` 3 + `ldh [rSCY],a` 3 + `inc h` 1 + `ld a,[hl]` 2 + `ldh [hNextY],a` 3] |

4. **The second write must land before the next line is drawn**, and by arithmetic it does, with little to spare. Both scroll registers are read as a line's drawing starts: the fine bits of the horizontal one once, the vertical one at each tile fetch [R: Pan Docs ▸ Scrolling; the review verified the first half, raster/S:31]. S3(c) saw the first write land at ticks 820–828 of a 912-tick line that held 10 objects. The second follows a jump and two instructions later, 10 M-cycles, which is 80 ticks: ticks 900–908 [I: 8 ticks to an M-cycle, 912 ÷ 114]. The deadline is the next line's drawing, 160 ticks into it, tick 1,072 [I: the object scan is 80 dots]. S3(c)'s main loop was halted; a game's is not, so add the longest instruction, 6 M, and the longest stretch with interrupts off in main code, about 8 M: tick 1,020 [I: 908 + 48 + 64]. **That leaves about 6 M-cycles, on an estimate.** It needs S3(c)'s measurement repeated with two writes before the figure is trusted; if it fails, the fallback is a `scroll.y` band whose values are written one line ahead of where they show, which is legal for the vertical scroll and is not for the horizontal one. (**Revision 942 (2026-11-20, leaf `wjjtq3`; [patterns.md](patterns.md) Errata 299; 06 Revision 941):** measured on the built cartridge with ten objects on the line and a main loop that never halts: the second write landed at worst 14 M-cycles before the next line's drawing, its first write at dot 422 of the line, about 10 dots later than S3(c)'s; taking off the 8 M of a main loop's longest stretch with interrupts off, which the run did not meet for certain, leaves about 6 M, as estimated, so the fallback is not built. The per-line costs measured above the table's: 06 Revision 941.)
5. **RAM.** S3(c)'s handler keeps each per-line table on a 256-byte page of its own so that a one-byte decrement is the end test, and a table is double-buffered. Two per-line targets are then four pages, 1,024 of the 8,192 bytes of RAM [I: 2 × 2 × 256]. 05 says "a 144-byte table … double-buffered", which would be 576; the page layout is what was measured.

Why this is general and not the racer's alone: any scene that wobbles a picture both ways (heat haze, an underwater room, a boss that swims), or scrolls a split-screen's halves on both axes, declares two bands.

### What a band expression may hold

04 §7 says "`line` only as an index", with `road[line]` and `sin((line +% t) << 3)` as its examples (**Revision 36 (2026-11-13, rulings ▸ Sixty-seventh round 4 (2)):** 04's second example was `sin(line + t, 32)`, a second argument `sin` does not take), and S4's corpus has `WAVE[(line +% t) & 31]`. The racer's bands are `racer.SWAY[view.x_row + (line as u16)]`: the table is long, and a variable picks the 72 entries in use, so a curve needs no multiply per line. That form is inside the rule as written. Stated exactly, so the checker and the fill agree:

- A band expression is built from literals, top-level `let`s, `var`s, `as`, `+`, `-`, the bitwise operators, `if`, indexing and `sin`.
- `line` appears only inside an index or as `sin`'s first argument, where it may be added to, subtracted from and masked. An index may itself hold an index (`SHADE[STEP[line] + n]`).
- No `*`, `/` or `%` has an operand that depends on `line`, and no `fn` other than `sin` is called with one. That is D-BAND-NOT-TABLE.

The fill is then a lookup and at most an add per line, the 12 M-cycles a line 06 gives [I, 06 ▸ Band fill], and when the index is a variable plus `line` it is a block copy from ROM. A band is refilled only on a tick when a variable its expressions read has changed (06).

### Computed tables (question 69, S4's gap G50)

A band's table has 72 or 144 entries, and the racer's largest has 5,256. The language can type one (`let SWAY: i8[1296] = …`) and cannot write one: an array literal lists every element, there is no fill form, and a local `var t: i8[96]` without an initializer is a syntax error [V: `ldh check` on a probe, 2026-11-10; `[0; 4]` is refused too]. (A top-level `var a: u8[18]` with no initializer does parse [V: the same check, at integration]; what it starts as is not stated, which [05-kernel-sequencer.md](05-kernel-sequencer.md) records as TG-2.). S4 invented `bands.wave_table(2, 32)` for this and marked it a gap. Proposed, the smallest form that covers it (ruled in rulings ▸ Thirty-third round 1 with a narrowing: outside a top-level `let` the expression must be a constant that does not use the name, so the form there is a fill and never the charged loop described below; applied in 02 Revision 25 and 03 ▸ Arrays, Revision 29):

```ldh
let WAVE: i8[32]   = [for i in 0..32: bands.wave_at(i, 2)]
let SWAY: i8[1296] = [for i in 0..1296: sway_at(i)]
var grid: u8[144]  = [for i in 0..144: 0]
```

`[for NAME in A..B: EXPR]` is an array literal of B − A elements, the expression evaluated once for each value of the name, in order. The bounds are constants. The expression is pure, as every expression is (03 ▸ Callables), so the order cannot be observed. The name is a `u16`, or the type the context asks for. In a top-level `let` it is evaluated at compile time like any initializer (03 ▸ Scopes: "every top-level initializer is evaluated at compile time") and costs ROM only. As a `var`'s or a field's default it is a loop that `ldh budget` charges, and with a constant expression it is a fill. A length that does not match the declared type is D-TYPE-MISMATCH, as for a listed literal.

It is general: it is also the fill literal every buffer wants (the corpus writes `[0, 0, 0, 0]` by hand, and nothing larger is writable), and it builds any lookup table a game precomputes: easing curves, damage curves, a level's heights. The alternatives are in question 69. One of them parses today, a `fn` that returns an array it filled in a loop over a local declared `= []`; the scratch copy of this kernel uses it as a stand-in. It needs two things no part states: what `= []` means for a sized array, and that a `fn` may return an array. (*Applied 2026-11-10, leaf `Jhsmmz`:* the array rule parses and is checked, so the stand-in is no longer needed; the tables below are `ldh` blocks.)

## Sprite scaling by depth

**The decision: sizes are frames of one sprite, and a frame costs one object for each of its cells that holds a pixel** (question 71). A rival is `sprite rival 32x16 (near, mid, far, dot)`: the same car drawn 32, 16, 8 and 4 pixels wide. Its actor sets `frame` from its distance each tick. S4 had to declare three kinds per rival and toggle `visible`, because a kind's sprite and size are fixed (gap G47); frames remove the three kinds, and need nothing new, since a frame is already a per-tick field.

What frames alone do not fix is the object count. A 32 × 16 sprite is four 8 × 16 objects (09 ▸ Metasprites), and as the design stands a dot four pixels wide would still cost four. Far cars are the ones that bunch up: they all sit within a few lines of the horizon. Five far rivals at four objects each are 20 objects on lines that show 10.

**The rule proposed.** The object list is per frame, not per sprite: phase 6 writes one object for each 8 × 16 cell of the actor's current frame that has at least one pixel that is not transparent. gbcli already reports it: a sheet's fully transparent cell is `null` in the image's `tile_map` and takes no tile (09 ▸ What gbcli sends). So this changes what `ldh-assets` emits, a list of cells per frame where it emitted one per sprite, and one loop bound in the object-table build. A sprite's worst case, for W-OAM-OVERSUBSCRIBED, D-CYCLE-KEEP-OVER and `ldh budget`, is its largest frame. It is not the racer's alone: an explosion that grows, a boss with an empty corner, a door that slides open and any 16 × 16 sprite with an 8-pixel frame all draw fewer objects.

**The art rule that makes it pay.** Each size is drawn against the frame's left edge and its bottom edge. Then `near` fills four cells, `mid` two, `far` and `dot` one, and the kernel centers a size by its known width (`WIDTH`). Art centered in the frame would straddle two cells at every size.

**Against the limits** (04 §7 ▸ Sprites; the profile's 40 objects, 10 a line), for the example's five rivals and the player's car:

| | objects |
|---|---|
| the table's worst case | 24 of 40 [I: 4 + 5 × 4]; no W-OAM-OVERSUBSCRIBED |
| the horizon's lines, five rivals far | 5 of 10, where one object per sprite cell would be 20 |
| the player's lines, one rival alongside | 8 of 10 [I: 4 + 4] |
| the player's lines, two rivals alongside | 12: two objects are dropped |

The last row is why the example declares `sprites cycle keep Kart`. The car is kept, four objects, which is under the 10 that make "never flickers" a static guarantee, and rivals that crowd its lines take turns. The cycle's every-other-tick promise does not reach this case [I: with r = 6 free objects on the line, two 4-object rivals give n + K + h = 8 + 8 + 4 = 20 against 2r + 1 = 13; 05-kernel-shmup ▸ What it guarantees], so three cars abreast flicker unevenly. They do not vanish.

**Nearer cars are not always on top, and on this target that cannot be fixed by order.** On the DMG, where two objects overlap, the one with the smaller x is drawn on top, and table order decides only between objects at the same x [R: Pan Docs ▸ OAM ▸ Drawing priority; 04 §7 states the equal-x half]. A far rival to the left of a nearer one therefore shows over it where they overlap. The overlap is a few pixels at a car's edge, since a farther car is higher on the screen and narrower. The kernel does not sort and should not pretend to. A color target orders by table position alone, so a `sprites` order by depth would matter there; that is a note for the day a second target exists, not a proposal.

## The road model

**The picture.** One 256 × 208 picture, drawn once at the scene's start. It is the whole width of the hardware's background, so a line can slide any distance and wrap onto more grass.

| picture rows | what | shown where |
|---|---|---|
| 0–63 | sky and hills | screen lines 16–71, moved sideways by curves and up or down with the horizon |
| 64–79 | haze, one plain shade | under the sky; also at the top of the road's lines when the horizon dips |
| 80–143 | the road, straight, in perspective, 128 px wide at the bottom and centered on x = 80 | lines 72–143 |
| 144–207 | the same road with its light and dark stripes swapped | the same lines |

The haze must be plain because on a dip it is shown on lines that carry the road's sideways sway, where any detail would shear.

**The layout is the kernel's fixed shape in edition 1** (**Revision 1468 (2026-11-22, the kernel audit's R1 (a), [project/2026-11-22-kernel-audit-racer.md](../2026-11-22-kernel-audit-racer.md), leaf `PvAxmT`):** unstated). The horizon at line 80, the road on lines 72 to 143 in 64 rows, rivals drawn up to 255 units ahead in four sizes 32, 16, 8 and 4 px wide, and this picture's layout are constants of the kernel, and its tables (`SWAY`, `ROLL`, `ROW_OF`, `LINE`) are built at compile time from them, as a sequencer part's sixteen steps are (question 470, rulings ▸ Eighty-sixth round 2). A racer with its HUD at the bottom, a taller sky or other car art cannot use it; a `Road` geometry record passed to table builders and to every read (the audit's R1 (b)) waits for a second layout a game asks for.

**Three tables in ROM hold everything that would need a multiply per line.**

- **`SWAY`, the curve.** For each of 17 bends (−8 to 8) and each of the 72 road lines, the scroll that puts that line `bend × far² ÷ 512` pixels to the right, `far` being the lines up from the bottom of the screen. The nearest line never moves, so the road stays under the car, and the farthest lines move most: 62 px at the flat horizon and 78 on the band's top line, at the hardest bend [I: 8 × 63² ÷ 512; 8 × 71² ÷ 512]. Spec 9's road, `curve × (143 − line)² ÷ 256`, is the same curve at `bend = 2 × curve`.
- **`ROLL`, the hill and the stripes.** For each of 9 horizon heights (the horizon 8 lines down to 8 lines up, in steps of 2), each of 8 stripe phases and each of the 72 lines: the picture row to show, less the line. Above the horizon it is the haze. Below, the road's 64 rows are stretched or squeezed over the lines the horizon leaves, and each line takes its row from the first road or the second according to how far away that row is, plus how far the car has gone, so the stripes come toward the driver.
- **`ROW_OF` and `LINE`, for cars.** `ROW_OF[gap]` is the road row of something `gap` units ahead, 63 under the car and 2 at 255 units. `LINE` gives the screen line that row is drawn on under each hill.

They cost 7,384 bytes of ROM [I: 1,296 + 5,256 + 256 + 576], less than half of one 16 KB bank. Each of `SWAY` and `ROLL` begins with 72 unused entries so that a band's index is a variable plus `line` with no subtraction, lines being 72 to 143.

**Depth.** A road row r (0 at the horizon, 63 under the car) is `1024 ÷ (r + 1) − 16` units ahead, so the nearest row is the car's own place and the horizon is 1,008 units out [I]. A car's art is `(r + 1) ÷ 2` pixels wide at row r if drawn to scale; the four sizes switch at rows 47, 23 and 11, which are the midpoints between the widths drawn (32, 16, 8, 4), and those rows are 5, 26 and 69 units ahead [V: `python3 -B -I scripts/racer_tables_model.py`, a model of the table arithmetic].

**The track** is the author's `table` of `Segment` rows: a length in units, a curve (−8 to 8), a hill (−4 to 4) and whether the segment ends at a checkpoint. The lap is the table's total. `Run` keeps which row the car is in and how far into it, so finding the current segment is no search. The view does not jump at a segment's edge: `look` moves the shown curve and hill one step toward the segment's every four ticks.

## The kernel

Records configure, procs step, `fn`s read; the kernel owns no state and no loop (05 ▸ Kernels). The tables first, in the form of question 69 (ruled, rulings ▸ Thirty-third round 1; 03 ▸ Arrays):

```ldh
let SWAY: i8[1296]  = [for i in 0..1296: sway_at(i)]     // scroll.x by bend and line: 72 unused, then 17 × 72
let ROLL: u8[5256]  = [for i in 0..5256: roll_at(i)]     // scroll.y by hill, phase and line: 72 unused, then 9 × 8 × 72
let ROW_OF: u8[256] = [for i in 0..256: row_at(i)]       // the road row of a car `gap` units ahead
let LINE: u8[576]   = [for i in 0..576: line_at(i)]      // the screen line of a road row, by hill: 9 × 64
```

```ldh
// std.racer. Distances along the road are in units (px); a lane is in pixels on the road's nearest row.
let CENTER: i16 = 80                         // the road's middle on screen, on its nearest row
let HORIZON: i16 = 80                        // the horizon's screen line on flat ground
let FAR: i16 = 255                           // rivals farther ahead than this are not drawn
let ROAD_HALF: px = 64                       // half the road's width on its nearest row
let LANE_MAX: px = 72                        // how far a car may leave the middle
let CAR_LEN: px = 8                          // a car's length in units
let CAR_WIDE: px = 24                        // two cars this close across are in each other's way
let EASE: u8 = 3                             // ticks skipped between steps of the shown curve and hill
let SKY_DRIFT: fx = 0.015625                 // sky pixels per unit of speed × bend: a quarter of Tune.drift
let WIDTH: u8[4] = [32, 16, 8, 4]            // the art's width at each size, left-aligned in its frame

record Segment { length: u16, curve: i8 = 0, hill: i8 = 0, gate: bool = false }
record Tune {
  top: fx = 4, accel: fx = 0.05078125, coast: fx = 0.01953125,   // units a tick; 13/256 and 5/256 a tick
  brake: fx = 0.125, steer: fx = 1,          // per tick; lane pixels a tick
  drift: fx = 0.0625, rough: fx = 1,         // lane pixels per unit of speed × bend; the cap off the road
}
record Controls { gas: bool = false, brake: bool = false, steer: i8 = 0 }
record Car { speed: fx = 0, lane: px = 0, off: bool = false }
record Run { seg: u8 = 0, into: px = 0, lap: u8 = 0, odo: fx = 0 }
record Passed { gate: bool = false, lap: bool = false }
record View {
  bend: i8 = 0, tilt: i8 = 0, hold: u8 = 0,  // the curve shown, -8 to 8; the hill shown, -4 to 4
  sky: px = 0,
  sky_x: u8 = 0, sky_y: u8 = 0,              // what the bands read above the road
  x_row: u16 = 576, y_row: u16 = 2304,       // where this bend, and this hill and phase, start in SWAY and ROLL
}
protocol Rival { gap: px, lane: i8, pace: fx }   // units ahead of the player; lane; units a tick
```

```ldh
// ---- every tick -------------------------------------------------------------------

proc drive(inout car: Car, k: Tune, pad: Controls, bend: i8) {
  if pad.brake {
    car.speed = max(car.speed - k.brake, 0)
  } else if pad.gas {
    car.speed = min(car.speed + k.accel, k.top)
  } else {
    car.speed = max(car.speed - k.coast, 0)
  }
  car.lane += k.steer * (pad.steer as fx)
  car.lane -= car.speed * (bend as fx) * k.drift   // a curve pushes the car outward
  car.lane = clamp(car.lane, -LANE_MAX, LANE_MAX)
  car.off = abs(car.lane) > ROAD_HALF
  if car.off { car.speed = min(car.speed, k.rough) }
}

proc travel(inout run: Run, s: Segment, count: u8, speed: fx) -> Passed {
  var p = Passed()
  run.odo += speed                           // the stripes' place, round a 64-unit pair
  if run.odo >= 64 { run.odo -= 64 }
  run.into += speed
  if run.into < (s.length as px) { return p }
  run.into -= s.length as px
  p.gate = s.gate                            // the segment just finished ended at a checkpoint
  run.seg += 1
  if run.seg == count {
    run.seg = 0
    run.lap +|= 1
    p.lap = true
  }
  return p
}

proc look(inout v: View, s: Segment, odo: fx, speed: fx) {
  if v.hold > 0 {
    v.hold -= 1
  } else {
    v.hold = EASE
    v.bend += sign(s.curve - v.bend)         // one step toward the segment's curve and hill
    v.tilt += sign(s.hill - v.tilt)
  }
  v.sky += speed * (v.bend as fx) * SKY_DRIFT
  v.sky_x = (v.sky as i16) as! u8
  v.sky_y = pitch_of(v.tilt) as! u8
  v.x_row = sway_row(v.bend)
  v.y_row = roll_row(v.tilt, (odo as u8) >> 3)
}

proc cruise(cars: pool Rival, speed: fx) {   // each rival gains or loses ground on the player
  for c in cars { c.gap += c.pace - speed }
}

proc show(cars: pool Rival, v: View) {       // place each rival on the road, or hide it
  for c in cars {
    let g = c.gap as i16
    if g < 0 || g > FAR {
      c.visible = false
    } else {
      let row = ROW_OF[g as u8]
      let y = line_of(row, v.tilt)
      let mid = road_mid(v, y) + div64((c.lane as i16) * ((row as i16) + 1))
      c.pos = ((mid - ((WIDTH[size(row)] / 2) as i16)) as px, (y - 15) as px)
      c.visible = true
    }
  }
}

fn rams(car: Car, c: Rival) -> bool {        // true when the car has run into c's back: just behind it, and across from it
  return c.gap > 0 && c.gap < CAR_LEN && abs((c.lane as px) - car.lane) < CAR_WIDE
}

fn rammed(car: Car, cars: pool Rival) -> Rival? {   // the first rival the car has run into, or none; changes nothing
  for c in cars {
    if rams(car, c) { return c }
  }
  return none
}

proc bump(inout car: Car, cars: pool Rival) -> bool {   // the default answer to a ram: each rival rammed slows the car to half the rival's pace (never faster) and stays a car's length ahead; true when any was
  var hit = false
  for c in cars {
    if rams(car, c) {
      car.speed = min(car.speed, c.pace * 0.5)
      c.gap = CAR_LEN                        // the rival stays a car's length ahead
      hit = true
    }
  }
  return hit
}
```

**Detection apart from the response** (**Revision 1469 (2026-11-22, the kernel audit's R2 (b), [project/2026-11-22-kernel-audit-racer.md](../2026-11-22-kernel-audit-racer.md), leaf `PvAxmT`):** `bump` both found a rear-end hit and applied one game's rule, the car's speed halved to the rival's pace; Ben: "I just don't want the behavior 'we drop to 50% speed' to be hardcoded"). `rams(car, c)` says whether the car has run into rival `c`'s back (just behind it, and across from it), `rammed(car, cars)` gives the first rival rammed, or `none`, and changes nothing, so a game can crash at once, count damage and crash at a maximum, or answer any other way. `bump` stays as the default answer, built on `rams`: each rival rammed slows the car to half the rival's pace (never faster) and stays a car's length ahead. It tests `rams` in its own walk rather than calling `rammed`, so two rivals rammed in one tick are both answered in one pass, as before (crates/ldh-std/tests/racer_rammed.ldh).

```ldh
// ---- reads ------------------------------------------------------------------------

fn place(cars: pool Rival) -> u8 {           // the player's place: 1 for the lead
  var n: u8 = 1
  for c in cars {
    if c.gap > 0 { n += 1 }
  }
  return n
}

fn autopilot(car: Car, bend: i8) -> Controls {   // a driver for attract mode: holds the middle, lifts in hard curves
  let hard = abs(bend) >= 6 && car.speed > 3
  return Controls(gas: !hard, brake: false, steer: -sign(car.lane))
}

fn car_x(lane: px, wide: u8) -> px { return lane + (CENTER as px) - ((wide / 2) as px) }   // pos.x for the player's sprite

fn size(row: u8) -> u8 {                     // 0 the nearest size … 3 a dot
  return if row >= 47 { 0 } else if row >= 23 { 1 } else if row >= 11 { 2 } else { 3 }
}

fn row_of(gap: px) -> u8 { return ROW_OF[clamp(gap as i16, 0, FAR) as u8] }

fn line_of(row: u8, tilt: i8) -> i16 {       // the screen line a road row is drawn on
  return LINE[((((tilt as i16) + 4) << 6) as u16) + (row as u16)] as i16
}

fn road_mid(v: View, y: i16) -> i16 {        // the road's middle on screen line y, 72 to 143
  return CENTER - (SWAY[v.x_row + (y as u16)] as i16)
}

fn pitch_of(tilt: i8) -> i16 { return (tilt as i16) << 1 }               // screen lines the horizon rises
fn sway_row(bend: i8) -> u16 { return (((bend as i16) + 8) * 72) as u16 }
fn roll_row(tilt: i8, phase: u8) -> u16 { return ((((tilt as i16) + 4) * 8 + (phase as i16)) * 72) as u16 }
fn div64(n: i16) -> i16 { return n >> 6 }                                // floor(n / 64), negatives too
```

```ldh
// ---- the tables' entries, evaluated at compile time ---------------------------------

fn sway_at(i: u16) -> i8 {                   // the scroll that puts the road bend × far² / 512 px to the right
  if i < 72 { return 0 }
  let j = i - 72
  let bend = ((j / 72) as i32) - 8
  let far = 71 - ((j % 72) as i32)           // lines up from the bottom of the screen
  return (-bend * far * far / 512) as i8
}

fn roll_at(i: u16) -> u8 {                   // the picture row shown on a line, less the line
  if i < 72 { return 0 }
  let j = i - 72
  let pitch = (((j / 576) as i16) - 4) << 1
  let phase = ((j / 72) % 8) as i16
  let y = 72 + ((j % 72) as i16)
  let top = HORIZON - pitch                  // the horizon's line under this hill
  if y < top { return pitch as! u8 }         // above it: the haze, moved with the sky
  let row = (y - top) * 64 / (64 + pitch)    // 0 at the horizon to 63 under the car
  let dark = ((ahead_of(row as i16) + phase * 8) / 32) & 1
  return (HORIZON + row + dark * 64 - y) as! u8
}

fn line_at(i: u16) -> u8 {                   // the first line that shows road row i % 64 under hill i / 64
  let pitch = (((i / 64) as i16) - 4) << 1
  let row = (i % 64) as i16
  return min(HORIZON - pitch + (row * (64 + pitch) + 63) / 64, 143) as u8
}

fn ahead_of(row: i16) -> i16 { return 1024 / (row + 1) - 16 }            // road units from the car to a row
fn row_at(gap: u16) -> u8 { return (1024 / (gap + 16) - 1) as u8 }       // and back: 63 at 0, 2 at 255
```

**`std.bands`** is two table entries and four recipes. The entries, for question 69's form (`let WAVE: i8[32] = [for i in 0..32: bands.wave_at(i, 2)]`), are embedded as `std/bands.ldh`, byte for byte (`crates/ldh-std/tests/it/design_blocks.rs`) (**Revision 35 (2026-11-13, rulings ▸ Sixty-seventh round 4 (2), leaf `1Kvtb8`):** `wave_at` called `sin(i as u8, 32)`, a second argument `sin` does not take; `sin` keeps its one signature, `sin(a: u8) -> fx`, and a period of 32 is the angle times 256 / 32, `sin((i << 3) as! u8)`):

```ldh
fn wave_at(i: u16, amp: i8) -> i8 { return floor((amp as fx) * sin((i << 3) as! u8)) as i8 }   // amp × sin, period 32

fn bow_at(i: u16, k: i8) -> i8 {             // k × (143 − line)² / 256: spec 9's road, i the line
  let far = 143 - (i as i32)
  return ((k as i32) * far * far / 256) as! i8
}
```

The recipes need no library code, which is why the module is small; `ldh help raster` should carry them:

- **Wave** (water, heat): `lines 96..144: WAVE[(line +% t) & 31] as! u8` on `scroll.x`, with `t` counted up each tick and wrapping on purpose (`t +%= 1`). On `scroll.y` the same line is a **wobble**.
- **Parallax:** one range per layer, each a variable: `lines 16..48: far_x` and `lines 48..80: near_x`, the variables moved at different speeds. Each range is one LYC entry and costs nothing per line.
- **Split:** a range whose value is a constant holds part of the screen still while the camera scrolls the rest: `lines 0..16: 0`.
- **Road:** `std.racer`, above. Spec 9's simpler road is `BOW[(pick as u16) * 144 + line]` over three bows built with `bow_at`.

**What the kernel does not do.**

- **It installs no handlers and ships no actors.** A rival's kind, its sprite and what a crash sounds like are the author's (rulings ▸ Twenty-sixth round 6).
- **It does not set `frame`.** A frame is typed by its sprite (03 ▸ Asset handles), and a kernel reaches an actor through a protocol, which names no sprite. `size` returns 0 to 3 and the author's kind writes `frame = rival.frames[…]` (the grid kernel met the same wall, 05 ▸ `face`).
- **It keeps no clock.** Lap times, a countdown that a checkpoint tops up (`if passed.gate { left +|= 600 }`) and the finish are the scene's.
- **It does not sort by depth** (▸ Sprite scaling, above).
- **`std.timeline` is deferred.** Recording a lap for a ghost or an attract mode is close to free here, because `drive` takes its buttons as a `Controls` value and every step is deterministic: a ghost is a second `Car` and `Run` driven from a recording. What is missing is where to keep the recording. It is an array, a kernel's parameter must name the array's length in its type, and there is no parameter that takes an array of any length, so `timeline.record(&tape, pad)` cannot be written for the author's own buffer. That is a language question larger than this game, and a tape of fixed size inside a kernel would be the kernel owning state. Attract mode does not need it: `racer.autopilot` returns a `Controls` from the car's state. A ghost can be written by the author in a dozen lines against an array of their own. Un-defer it when a second program wants replay, and settle the array parameter then.

### Typing notes

(Parts 3 and 4 as written, with 03's pool parameter rules; each step that is not obvious.)

- *Records and places.* `drive(&me, TUNE, pad, view.bend)` writes `me` and reads a `let`, a local and a field of a `var` it does not write. `travel(&run, track[run.seg], track.len, me.speed)` passes a ROM row by value; the index `run.seg` is read before the call, and the row is not a place the callee writes, so 03's exclusivity rule has nothing to refuse. `look` takes `run.odo` and not `run`, to keep its reads narrow.
- *Pool parameters.* `cruise`, `show` and `bump` take `pool Rival` and write the protocol's fields and the root `Actor`'s `pos` and `visible`. `place` and `rammed` only read, so they are `fn`s; `rammed` returns a reference into the pool, `Rival?`, as std.shmup's `nearest` returns an `Actor?` (Revision 1469). None spawns or kills, so no kind becomes killable by these calls.
- *Fixed point.* An integer beside fixed point is cast, exactly (04 §6): `k.steer * (pad.steer as fx)` and `car.speed * (bend as fx)` are `fx × fx`, an `fx`, and so is `speed * (v.bend as fx)`. `car.speed * bend` reaches 32 at the defaults and must stay under 128, so `Tune.top` is at most 15 (a precondition). `car.lane += …` is `px += fx`, exact. `abs((c.lane as px) - car.lane)` is a `px`, and `car_x` casts `CENTER` and `wide / 2` to `px`. `c.gap += c.pace - speed` is `px += fx`.
- *Widths.* An integer `*` keeps its operands' type and the interpreter stops on an overflow (04 §6), so each product is taken in a type that holds it: `((bend as i16) + 8) * 72` and `roll_row`'s product are `i16`, narrowed with a checked `as u16`; the largest values are 1,152 and 5,112 [I: 16 × 72; 71 × 72], and 72 more is the table's last block. `sway_at` and `bow_at` work in `i32`, since bend × far² reaches 8 × 71² = 40,328 and k × far² 127 × 143², both past `i16`. `(c.lane as i16) * ((row as i16) + 1)` is at most 127 × 64 in size, so the `i16` product holds it (its closing `as i16`, which the checker's old rows needed since they widened the product to `i32`, went with leaf `cl5jx3`). `line_of` widens `row` to `u16` before adding it to a `u16`. `i - 72` on a `u16` would underflow below 72, which is why the entry `fn`s test `i < 72` first.
  > **Revision 32 (2026-11-11, rulings ▸ Fifty-second round 1 to 4, question 384, leaf `ajGZFM`):** the kernel's blocks follow the hard line. `drive` read `k.steer * pad.steer` and `car.speed * bend * k.drift`, `look` `speed * v.bend * SKY_DRIFT`, `bump` `abs(c.lane - car.lane)`, `car_x` `lane + CENTER - (wide / 2)` and `wave_at` `amp * sin(…)`, each an integer meeting fixed point, now a written cast; `line_of` added a `u8` row to a `u16` uncast; and `sway_at` and `bow_at` took bend × far² in `i16` operands, which the old rows widened to `i32` and the hard line would overflow. This bullet said "Every `*` on integers widens" and that `i - 72` "is an `i32` by the unsigned-minus rule", and the one above that `fx × i8` is an `fx`. Each rewritten line checks clean under the old rows too, with the same values. The S4 corpus's water line, quoted three times in this part, now reads `WAVE[(line +% t) & 31]`: a `u8` frame count past 255 would stop the interpreter under a plain `+`.
- *Wrapping on purpose.* A scroll value is a `u8` that wraps round the 256-pixel background, so the negative ones are narrowed with `as!`: `SWAY[…] as! u8` in the band, `(v.sky as i16) as! u8`, `pitch as! u8` and `roll_at`'s result.
- *Floors.* `div64` is a `fn` whose body is one shift, the accepted spelling of a floor division (rulings ▸ Twelfth round 10). `pitch_of` and `line_of` shift left, which no warning covers.
- *Tuples.* `c.pos = ((mid - …) as px, (y - 15) as px)` builds a `v2` from two `i16`s, each cast to `px` (Revision 34).
- *The implicit `if`.* `size` returns an `if` expression; its literals take the result's `u8`.
- *Order in the tick.* The scene runs before its actors (04 §3), so `cruise` and `show` have moved and placed a rival before the rival's own `every frame` picks its frame from the same `gap`. The player's kind reads `Race.me.lane`, a scene field named from outside its scene, which is legal while that scene is current (03 ▸ Naming a scene's field).
- *No task.* Nothing here waits, so [open question 66](11-open-questions.md) (is a task's argument copied) touches nothing in this kernel.
- *Preconditions, not checked:* a segment's `curve` is −8 to 8 and its `hill` −4 to 4 (outside, `sway_row` and `roll_row` index past their tables, which the interpreter stops on); `speed` is less than every segment's length and less than 64; `Tune.top` is at most 15; a rival's `lane` is −64 to 64; the scene's bands cover lines 72–143 with the two expressions shown.

**Bit-determinism.** Integers and fixed point only, with 04 §6's one rounding rule per operation; the tables are ROM, built once by pure `fn`s that both executors evaluate; no `rand`; pool walks go in slot order. Spec Q5, the same finishing time on both sides, rests on that.

### Cost, and what fits in a frame

A frame is 17,556 M-cycles. The raster figures stand on S3(c)'s measurement; the kernel's are estimates [I: composed from `project/design/patterns.md`'s rows as 05-kernel-shmup ▸ Cost composes them, an `fx` product at about 150 M and a 24-bit add at 45; not measured; ±40%].

| piece | cost | from |
|---|---|---|
| the two bands, 72 lines | ≈ 4,750 M, 27% of the frame | 72 × 66 [I on V: 54 measured, 12 counted] |
| the band's start and the HUD's split | ≤ 228 M | two LYC entries that wait up to a line each [V S3(c)(d)] |
| refilling one band's table | ≈ 860 M | 72 × 12 [I, 06 ▸ Band fill]; `scroll.y` when the stripes step, every second tick at speed 4; `scroll.x` when the bend steps, at most every fourth tick |
| `drive` | ≈ 750 M | three products, three 24-bit adds, a clamp |
| `travel` | ≈ 200 M | ≈ 300 on a tick that ends a segment |
| `look` | ≈ 800 M | two products, two 16-bit multiplies by a constant |
| `cruise`, `bump`, `place`, per rival | ≈ 90, 100, 40 M | |
| `show`, per rival drawn | ≈ 430 M | two table reads, one 8 × 8 multiply, two 24-bit stores; ≈ 80 M when hidden |
| a rival's own `every frame` | ≈ 180 M | `row_of`, `size`, the frame store, the walk's 20 M |
| the object table | ≈ 100 M an object | [V S7, halved: 05-kernel-shmup ▸ Cost] |
| the status line | ≈ 800 M | three numbers formatted and one queue entry; rough |
| the VBlank handler and the music | ≈ 800 M typical, 2,500 worst | [V S3(d): the audio tick 357–1,287 M, mean 412; the handler at most 1,295] |

**A tick of the example at top speed, with five rivals in view** [I]:

| part of the tick | M-cycles |
|---|---|
| the bands' interrupts and entries | 5,000 |
| one table refilled | 860 |
| `drive`, `travel`, `look` | 1,750 |
| five rivals: `cruise`, `bump`, `show`, their own handlers | 4,000 |
| the object table, 13 objects (4 + 4 + 2 + 3 × 1) | 1,300 |
| the scheduler's walk, the VBlank handler, music | 950 |
| **total** | **≈ 13,900, 79% of a frame** |

A tick that also draws the status line is about 84%. The worst tick, with both tables refilled, all five rivals near (24 objects) and the music's densest row, is about a frame [I: 13,900 + 860 + 1,100 + 800 + 1,700 ≈ 18,400, 105%]: the game then runs a tick late, which the tick model makes a slowdown and not a glitch (04 §1). With three rivals the typical tick is about 70% [I: 13,900 − 2 × 800 − 2 × 100].

Levers, in the order to try them: fewer rivals in view (a rival beyond `FAR` or behind costs about 450 M, not 800 [I: 90 + 100 + 80 + 180]); the status line on change only; a shorter road (each line not banded saves 66 M; the kernel's 72 is its constants); `scroll.x` alone, without hills or stripes, at 54 M a line and no second refill, which saves about 1,300 to 1,700 M [I: 72 × 12, plus a refill on half the ticks or all]; and 16-bit positions ([open question 67](11-open-questions.md)), which would shrink `show`'s stores and the object build.

### Checked against the spec

Spec 9 ([specs.md](../bakeoff/specs.md) ▸ 9) is a probe of raster effects, not a racing game, so the kernel goes beyond it (hills, stripes, eased curves, four sizes) and matches its figures where they overlap. By reading the bodies [I: no model has run the kernel; its `test` blocks are the check when it is built]:

- **Status bar, Q1:** `hud top 2` is the window, split at line 15 (05 ▸ HUD); no band names lines 0–15.
- **Sky:** `look` moves it by `speed × bend × SKY_DRIFT`, a quarter of the default drift, as the spec's "1/4 of the road's curve drift".
- **Road, Q2:** the spec's `curve × (143 − line)² ÷ 256` is `SWAY` at `bend = 2 × curve`, exactly, since both truncate toward zero [I: 2c × f² ÷ 512 = c × f² ÷ 256]. The value on a line is `scroll_x_at(120) == racer.SWAY[view.x_row + 120] as! u8`, true by construction once the bend has finished easing, which is 4 ticks a step. The spec's road has no easing, and `std.bands`' `bow_at` reproduces it to the letter for a program that wants spec 9 itself.
- **Track:** the author's table; the spec's five segments are five rows with `curve` doubled.
- **Car:** `Tune`'s defaults are the spec's, with its two inexact figures made exact: +13/256 a tick for 0.05, −5/256 for 0.02, top 4, steering 1 px a tick, outward drift `bend × speed ÷ 16`, which is the spec's `curve × speed ÷ 8`, and a cap of 1 off the road. S4 found the rounding of 0.05 moved Q5 by 14 frames (03 ▸ Literals), so the defaults say which value they are.
- **Rivals:** fixed speeds as `pace`. The spec's three sprites by distance (beyond 60, 20–60, under 20) become four frames by road row, at 5, 26 and 69 units; an author who wants the spec's thresholds compares `gap` directly.
- **Q3** (no write during a line's drawing) is the toolchain's guarantee, not a game's test (ruled, Twenty-sixth round 2). The two-target handler must be measured to keep it (▸ Two bands, 4).
- **Q4** (the title's water): `WAVE[(line +% t) & 31]`, by `std.bands`' recipe.
- **Q5:** ▸ Bit-determinism.

### What was checked, and how

- **The bodies parse and their names resolve.** The kernel and the example were joined into one program and checked with `cargo run -q -p ldh -- check racer-whole.ldh` (clean) and `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 scripts/ldh_grammar_check.py racer-whole.ldh` ("parsed: 1 failed: 0"), on 2026-11-10. Two stand-ins were needed: `use_raster(curve)` for the ruled scene setting, and array-returning `fn`s for the four tables.
- **Today's checker does not prove the typing notes.** Four seeded errors in a copy all passed: a `bool` field set to 3 through a pool member, a missing `&`, a `px` stored in a `u16`, and `* line` in a band. An array's length is not checked either (a 95-entry annotation on a 96-entry value passed). The notes above are by hand against 03 and 04 §6.
- **The table arithmetic** was modeled in Python (`python3 -B -I scripts/racer_tables_model.py`): sway −78 to 78, road rows 0 to 63, picture rows 64 to 207, and no `LINE` entry pointing at a line that shows a farther row.
- **Not checked:** every cost marked [I]; the second write's timing; that a `picture` may be 256 × 208 (09 shows only 160 × 144); `sin`'s signature in `wave_at`, taken from spec 9's `sin(line + t, 32)` (**Revision 35:** `sin` takes one byte angle, 05 ▸ Math tables; the period is now the angle's scale).

### Where it lands

Each row is for the integrator, and waits on the question named.

| part | gains | waits on |
|---|---|---|
| 02 and `scripts/ldh.lark` | `array_lit: "[" "for" NAME "in" expr ".." expr ":" expr "]"` beside the listed literal | 69; *applied 2026-11-10 (leaf `Jhsmmz`) as `array_rule`, its bounds at `bit_expr`, 02 Revision 25* |
| 03 ▸ Arrays | "**An array may be written as a rule**, `[for i in 0..N: e]`: N elements, `e` evaluated for each `i` in order, `i` a `u16` unless the context asks otherwise, the bounds constant. In a top-level `let` it is evaluated at compile time; elsewhere it is a loop `ldh budget` charges." | 69; *applied 2026-11-10 (leaf `Jhsmmz`), 03 Revision 29, narrowed by the ruling: outside a top-level `let` it is a fill, not a charged loop* |
| 04 §7 ▸ Raster bands | "A scene shows a band by naming it, `raster NAME`, at most one for each target; a line no band names keeps the scene's own scroll. Where two bands cover a line, both values are written in that line's blank." Then the three bullets of ▸ What a band expression may hold, replacing "may use `line` only as an index". | 70; the first clause is leaf `MtMvWz`'s; *the rest applied 2026-11-20 (leaf `VUhtxg`), 04 §7 Revision 955, as ruled: several bands for one target where their lines do not overlap (rulings ▸ Thirty-third round 4), not "at most one for each target"; the three bullets are its statement of what a band expression may hold* |
| 04 §7 ▸ Sprites | after "a sprite is one or more 8×16 objects": "**one for each cell of the actor's current frame that holds a pixel**; a sprite's worst case is its largest frame" | 71; *applied 2026-11-20 (leaf `VUhtxg`), 04 §7 Revision 956* |
| 05 ▸ Raster bands | the four kinds of stretch and their costs (▸ Two bands, 3); one 256-byte page per per-line target, double-buffered, in place of "a 144-byte table" | 70; *applied 2026-11-20 (leaf `VUhtxg`), 05-runtime-kernels.md Revision 957; the 60 and 66 M figures are marked estimated there* |
| 05 ▸ Kernels | the `raster` bullet becomes: "**bands** and **racer:** designed in [05-kernel-racer.md](05-kernel-racer.md)"; the coverage table's Raster row names `racer` and `bands` as its kernels | none; *applied 2026-11-20 (leaf `VUhtxg`), 05-runtime-kernels.md Revision 957 (the bullet itself already said it, Revision 15)* |
| 05 ▸ Sprites and OAM; 09 ▸ Metasprites | the object list per frame, from `tile_map`'s `null` cells; "a 16×16 frame is 2 hardware objects" becomes "at most 2" | 71; *applied 2026-11-20 (leaf `VUhtxg`): 05 ▸ Sprites and OAM, Revision 957; 09 ▸ Metasprites, Revision 959; both executors already read the per-frame list (ldh-interp art.rs ▸ `frame_objects`, ldh-assets sheets.rs)* |
| 06 ▸ Interrupts ▸ STAT handler | "54 M-cycles per line", measured, for the estimated 50 (S3(c) asked for this already); the two-target path at ≈ 66 M [I] and its landing arithmetic; a successor to S3(c) that measures it | 70; *applied 2026-11-20 (leaf `VUhtxg`), 06 Revision 958: the 54 M is S3(c)'s measurement; the 60 and 66 M and the landing arithmetic are marked estimated, to be measured; the successor spike is not yet run* |
| 06 ▸ Budgets | `ldh budget` charges each stretch at its kind's cost, and a sprite at its largest frame | 70, 71; *applied 2026-11-20 (leaf `VUhtxg`), 06 Revision 958 (design text; `ldh budget` charges as built today)* |
| 08 | D-RASTER-TARGET-TWICE: `scene Race names two bands for scroll.x (curve at :40, sway at :41)`, remedy `keep one, or merge their lines into one band`. D-BAND-NOT-TABLE's text gains "or calls a fn with `line`" | 70; *D-RASTER-TARGET-TWICE applied by leaf `MtMvWz` (08 Revision 36, as the ruling relaxed it); D-BAND-NOT-TABLE's clause applied 2026-11-20 (leaf `VUhtxg`), 08 Revision 959, in its provenance column, since the catalog's example message and remedy are unchanged* |
| 10 ▸ S4 | G47 retired by frames and question 71; G50 by question 69; G51 already ruled | 69, 71; *applied 2026-11-20 (leaf `VUhtxg`), 10 ▸ S4 Revision 959 (the gap table itself is in the spike report, a point-in-time record, and stands)* |
| `ldh help raster` | the four recipes of `std.bands`; a line on the cost of each kind of stretch | none; *applied 2026-11-20 (leaf `VUhtxg`), crates/ldh-help/text/topics/raster.md* |
| `ldh-std` | `std/racer.ldh` and `std/bands.ldh`, from the blocks above | 69 for the tables; *`std/racer.ldh` applied 2026-11-12 (leaf `1Kvtb8`): the five blocks of ▸ The kernel before `std.bands`, byte for byte (`crates/ldh-std/tests/it/design_blocks.rs`); `std/bands.ldh` applied 2026-11-13 (leaf `1Kvtb8`): the block after the `std.bands` paragraph, byte for byte, once `wave_at` took `sin`'s one signature (Revision 35)* |

### Gaps these bodies hit

Each is a design question. The bodies use the recommended answer.

- **RG-1. A computed table cannot be written.** *Recommend:* the array rule. Question 69.
- **RG-2. Two bands in one scene are undefined.** *Recommend:* one per target, one schedule. Question 70.
- **RG-3. A small frame of a large sprite costs the large sprite's objects.** *Recommend:* one object per non-empty cell. Question 71.
- **RG-4. A kernel cannot set a frame.** Frames are typed by sprite and a protocol names none, so `show` cannot pick the size it centers for; the author's kind does, from the same `gap`. *Recommend:* leave it; the same answer as the draw kernel's DG-3.
- **RG-5. A kernel cannot take an array, or a table, of any length.** `travel` takes one row and the row count where it would take the track, and `std.timeline` is deferred for want of a tape parameter. *Recommend:* leave it for this game; it is the first thing to settle if a second kernel wants it. Not filed as a question, since nothing here is blocked.
- **RG-6. Nearer-on-top cannot be had on the `dmg` target.** Above. *Recommend:* accept it.
- **RG-7. The kernel's geometry is constants.** The horizon's line, the road's 72 lines and its 128-pixel width are fixed in the tables, as `std.shmup` fixes the screen's size (SG-4), because an array's length is part of its type. A game with a different road copies the module. *Recommend:* leave it.
- **RG-8. The nested-array type `i8[72][17]` parses and no part gives it a meaning.** The tables here are flat, with a row offset kept in the view, so nothing depends on it. *Recommend:* say in 03 whether it is legal; this part does not need it. (**Revision 31 (2026-11-11, leaf `szXrFg`):** 03 ▸ Arrays now says it, rulings ▸ Forty-fifth round 1: the sizes read in the order the indexes are written, so `i8[72][17]` is 72 rows of 17. No block here writes a nested type, so nothing in this part changes.)

## Questions for Ben

Questions 69 to 71 are in [11-open-questions.md](11-open-questions.md), moved there at integration (2026-11-10). This leaf was given 69 to 73 and used three.
