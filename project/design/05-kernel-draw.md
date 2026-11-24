# LoadHigh: the canvas service and the drawing kernel, `std.draw`

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md), under [05-runtime-kernels.md](05-runtime-kernels.md) ▸ Kernels. Written 2026-11-09 (sixteenth session, leaf `oEJ1fu`) for the example-games test (leaf `TLRpK3`), on the model of [05-kernel-shmup.md](05-kernel-shmup.md).

**Status: ruled and applied to the parts; the front end and both executors are built, `stamp` too** (**Revision 1861 (2026-11-24, leaf `bclJUH`):** this read "`stamp` aside"; ▸ Cost, 04 Revision 1860, 06 Revision 1862) (Revision 1595, below; **Revision 1633 (2026-11-23, leaf `rGCEBO`):** this read "the executors are not"; the cartridge builds canvases too, 06 Revision 1630). Ben chose the drawing app and the canvas under it (rulings ▸ Twenty-ninth round 13), and ruled the canvas's surface, one new declaration and seven built-ins, as proposed here ([question 68](11-answered-questions.md), rulings ▸ Thirty-fourth round 7), with three calls: drawing off the edge clips silently; the built-in that sets every pixel is `fill`, not `wipe`, which read like `std.wipes`; and a canvas declared beyond what is possible is a compile-time error (D-CANVAS-SIZE). The normative text is now in the parts (▸ Where it lands): 04 §7 ▸ Canvases states the meaning, and this part keeps the design's reasons, its figures and the kernel. The declaration parses and both checkers type the canvas (**Revision 1595 (2026-11-22, leaves `VGS1vH` and `cL6CyI`):** this said the bodies parsed only because `canvas` read as a type name, and the declaration not at all); the kernel below, its members declared at the top level, and the program fragment with `pad` declared check clean (ldh-check tests/it/canvas.rs ▸ the_draw_kernel_checks_clean), the ring's size written `todo.size()`, the method 03 ▸ Types names (it read `todo.size`, which the checker cannot type). Neither executor runs a canvas yet: the interpreter stops a program that declares one, and `ldh build` refuses it. (**Revision 1622 (2026-11-23, leaf `562IbZ`):** the interpreter runs canvases now, every built-in but `stamp`, which stops as unsupported because `ldh test` and `ldh trace` hand the interpreter no sprite pixels (crates/ldh-interp/src/canvas.rs); `ldh build` still refuses a canvas, now with `ldh run` as the remedy, until leaf `rGCEBO` (**Revision 1633:** it builds them now, a `saved` canvas's save record too, `stamp` aside, which is leaf `bclJUH`; 06 Revision 1630). The trickle follows text's variable rate, rulings ▸ Hundred-twenty-eighth round 1, 04 Revision 1620, so ▸ How pixels reach the screen's static k below is history. **Revision 1623 (2026-11-23, leaf `khhSKi`):** ▸ The kernel's blocks are embedded as `std.draw`, byte for byte (crates/ldh-std/tests/it/design_blocks.rs), so an edit to them is an edit to the module.) (**Revision 1548 (2026-11-22, rulings ▸ Thirty-fourth round 7, leaf `oEJ1fu`):** this read "a design with one ruling outstanding … Until it is ruled, nothing here is in parts 02, 04, 06 or 08". The ruling's rename means two more changes here: `wipe(c, ink)` is `fill(c, ink)` throughout, and the kernel's flood fill, which was the task `fill`, is now `flood`, so that the module does not declare a name the built-in has; that rename is the applying leaf's, a two-way door.)

Evidence markers are the design set's: **[V]** verified against a named source, **[I]** inference with the arithmetic shown, **[R]** recollection.

## What a canvas is

A **canvas** is a rectangle of pixels the program draws into: a buffer in RAM, shown on the background as tiles the canvas owns. It is the one place in LoadHigh where a program sets pixels; everything else places tiles and sprites that were drawn beforehand. The [kernel catalog](../2026-11-09-kernel-catalog.md) ▸ What the use cases ask of the runtime names it as the biggest single enabler: the drawing app, glitch effects, dissolves, a cellular automaton, wireframe 3D and a raycaster all sit on it.

**The declaration** (ruled; 02 Revision 1541), a top-level item beside `map` and `picture`:

`canvas pad 128x96 saved`

- The size is in pixels, each side a multiple of 8 from 8 to 248, the most a `u8` width holds. `pad` above is 16 × 12 tiles. **A canvas declared beyond what is possible is D-CANVAS-SIZE** (ruled): a side that is not such a multiple; more tiles than the background has left in a scene that names the canvas; or, for a `saved` canvas, more bytes than one slot of the save holds (08 Revision 1546).
- `saved` is the word a `var` takes: the canvas's pixels join the SRAM record, so `save` keeps the picture and `restore` brings it back.
- `pad` is then an asset handle of type `canvas`, passed like a `picture` (03 ▸ Asset handles). **`blit(pad, col, row)` shows it**, as it shows a picture: it writes the canvas's tile numbers into the background at that cell, once. From then on drawing changes pixels, never the map.

**Six built-ins draw and read.** Coordinates are canvas pixels, `u8`, with (0, 0) at the top left; ink is 0 to 3, the four shades.

| built-in | does | kind |
|---|---|---|
| `plot(c, x, y, ink)` | sets one pixel | proc-level, like `settile` |
| `hline(c, x0, x1, y, ink)` | sets a horizontal run, ends included | proc-level |
| `vline(c, x, y0, y1, ink)` | sets a vertical run, ends included | proc-level |
| `stamp(c, s, frame, x, y)` | draws frame `frame` of sprite `s` with its top left at (x, y); the frame's shade 0 is clear | proc-level |
| `ink_at(c, x, y) -> u8` | the pixel's ink | `fn` |
| `extent(c, x, y, step) -> u8` | the last x of the run of pixels with (x, y)'s ink, going right (`step` 1) or left (−1) | `fn` |

and `fill(c, ink)` sets every pixel (ruled; it was `wipe` until Revision 1548). Three read-only fields: `c.width` and `c.height` in pixels (`u8`), and `c.pending`, true while drawn pixels are still waiting to reach the screen.

**Clipping is the rule, not an error** (ruled: "Drawing off the edge: clip silently"). A pixel outside the canvas is not drawn: `plot` there does nothing, and `hline`, `vline` and `stamp` draw the part inside. So a tool near an edge needs no bounds code, and a scatter tool can throw pixels anywhere. Reading is strict: `ink_at` and `extent` outside the canvas are a precondition the interpreter checks (it stops), as `tile_at` is (05 ▸ PG-1).

## How pixels reach the screen

Drawing writes the RAM buffer at once, so `ink_at` sees a pixel in the statement after `plot`. The screen follows by one of two paths, and the author writes the same calls for both:

**The trickle, with the display on.** Each drawing call marks the tiles it touched **dirty**. In phase 6 the runtime queues dirty tiles through the write queue (04 §7), each a 16-byte visible-lane entry charged 16 + E = 21 against B = 170 [I: E = 5 measured]. It queues at most **k tiles a tick, a static share per scene**: k = ⌊(B − H − W) ÷ 21⌋, where H = 8 is the group header and W is the scene's worst other writes in one tick (**corrected 2026-11-10, question 93, rulings ▸ Thirty-seventh round 4:** the group header H = 8 is part of the charge; this read ⌊(B − W) ÷ 21⌋, which at W = 0 queued 8 tiles and, with the header, 176 against B = 170). This is the share rule variable-width text already uses for `speed max` (04 §7 ▸ Fonts in text ▸ Speed), for the same reason: the canvas never starves a HUD or a message of its writes. (**Revision 1548 (2026-11-22, leaf `oEJ1fu`):** text's `speed max` has since left the static share, rulings ▸ Hundred-twenty-second round 10 making it take whatever room each tick leaves (04 Revision 1170); that ruling names text alone, so the canvas keeps the static share it was ruled with, and 04 §7 ▸ Canvases states it on its own terms. Whether the canvas should follow text is put to Ben by the applying leaf's report.) (**Revision 1622 (2026-11-23, rulings ▸ Hundred-twenty-eighth round 1):** Ben ruled that it does: the dirty tiles take whatever room each tick leaves, 7 a tick when nothing else is written, so the figures below hold for an otherwise quiet tick and shrink beside a HUD or a message rather than reserving room for them.) With W = 0, k = 7 tiles a tick [I: ⌊162 ÷ 21⌋]. It takes dirty tiles in tile order from a cursor that moves on each tick, so steady drawing in one corner cannot hold back a tile elsewhere. A pen stroke dirties one or two tiles and shows on the next frame. A `fill`, or a flood of the whole of `pad`, dirties 192 tiles and shows over 28 ticks [I: ⌈192 ÷ 7⌉], sweeping across the picture; that is a visible effect, and the bomb tool is built on it. Nothing tears in 04's sense: each tick's entries are a group that fits B by construction.

**All at once, inside a `cut`.** A `cut` body's writes go straight to video memory with the display off (04 §7). When a cut's body ends with dirty tiles, the runtime copies every dirty tile there, unbudgeted. A whole `pad` is 3,072 bytes, about 28,000 M-cycles or 1.6 frames with the display off [I: 3,072 × the 9.2 M per body byte S3(e) measured], so a cut that redraws it shows about three white frames [I: `lcd_off` 2, plus 1]. A scene's first tick runs behind the implicit cut, so a scene that `restore`s and `blit`s its picture pays the same once.

`wait until !pad.pending` waits for the picture to be whole, as `well.pending` does for a `double` map's flip (04 §7).

**The limits, in the author's units** (`ldh budget` reports each):

| limit | figure | why |
|---|---|---|
| tiles | the canvas's tiles plus the scene's other background tiles are at most 256 | the background reaches 256 tile slots at a time [V 09 ▸ Budgets, citing Pan Docs ▸ LCDC bit 4]. `pad` uses 192, leaving 64 for a toolbar and the glyphs the scene's strings use (fonts are subset to those, 09 ▸ Fonts) |
| RAM | 16 bytes a tile, plus a dirty bit a tile | `pad`: 3,072 + 24 bytes, 38% of the 8 KB [I: 3,096 ÷ 8,192] |
| save | the same 16 bytes a tile in the SRAM record | `pad` takes 3,072 of an 8 KB cartridge save |
| full screen | not in this design | 20 × 18 is 360 tiles, over the 256; it needs the tile-data area switched mid-frame, a raster effect ([backlog](../backlog.md), with this part's date) |

There is no undo buffer: a second copy of `pad` would not leave room for much else. The drawing app's undo is **`restore`**: it saves before each destructive tool and restores on undo, one level deep, for the cost of one SRAM copy.

## What it looks like in a program

A fragment of the drawing app. `pad` is the canvas declared above.

```ldh
use std.draw

actor Brush 8x8 sprite brush_tip {
  pen: draw.Pen = draw.Pen()
  shaky: bool = false
  on press b { await draw.bomb(pad, pen.x, pen.y, 24) }
  on press select { await draw.flood(pad, pen.x, pen.y, pen.ink, 4) }
  every frame {
    if held.left { pen.x -|= 1 }
    if held.right { pen.x = min(pen.x +| 1, pad.width -| 1) }
    if held.up { pen.y -|= 1 }
    if held.down { pen.y = min(pen.y +| 1, pad.height -| 1) }
    if shaky { draw.wobble(&pen, 2) }
    pos = ((pen.x as px) + 16, (pen.y as px) + 8)        // the canvas sits at cell (2, 1)
    if held.a { draw.dab(pad, pen) }
  }
}

scene Easel {
  map desk
  blit(pad, 2, 1)
  spawn Brush(pos: (80, 56))
  loop {
    wait press start
    await draw.line(pad, 0, 0, 127, 95, 3, 16)
  }
}
```

The cursor is a sprite, so moving it costs no pixels. A shape the user is still dragging out is a sprite too, or a few of them; it becomes pixels when it is committed.

## The kernel

`std.draw` is LoadHigh over the six built-ins. Small marks are procs. **A shape that can be large is a task with a `rate`**, the amount of it drawn per tick, because a tick cannot hold a full-height shape: the author picks how fast it appears, and the game keeps running while it does.

```ldh
// std.draw. Coordinates are canvas pixels, u8, (0, 0) at the top left; ink is 0 to 3.
record Pen { x: u8 = 0, y: u8 = 0, ink: u8 = 3, size: u8 = 1 }
record Seed { x: u8, y: u8 }

// ---- marks: one call, one tick ---------------------------------------------------

proc dab(c: canvas, p: Pen) {                // a square of p.size, its top left at the pen
  var r: u8 = 0
  while r < p.size max 8 {
    hline(c, p.x, p.x +| (p.size -| 1), p.y +| r, p.ink)
    r += 1
  }
}

proc box(c: canvas, x0: u8, y0: u8, x1: u8, y1: u8, ink: u8) {   // an outline; x0 <= x1, y0 <= y1
  hline(c, x0, x1, y0, ink)
  hline(c, x0, x1, y1, ink)
  vline(c, x0, y0, y1, ink)
  vline(c, x1, y0, y1, ink)
}

proc put(c: canvas, x: i16, y: i16, ink: u8) {              // plot, for coordinates that may be off the canvas
  if x >= 0 && y >= 0 && x < 256 && y < 256 { plot(c, x as u8, y as u8, ink) }
}
```

```ldh
// ---- shapes: tasks, `rate` units a tick ---------------------------------------------

task line(c: canvas, x0: u8, y0: u8, x1: u8, y1: u8, ink: u8, rate: u8) {   // `rate` pixels a tick
  let dx = abs((x1 as i16) - (x0 as i16))
  let dy = abs((y1 as i16) - (y0 as i16))
  let sx: i16 = if x0 < x1 { 1 } else { -1 }
  let sy: i16 = if y0 < y1 { 1 } else { -1 }
  var x = x0 as i16
  var y = y0 as i16
  var err = dx - dy
  var left = rate
  while x != (x1 as i16) || y != (y1 as i16) max rate {
    plot(c, x as u8, y as u8, ink)
    let e2 = err + err
    if e2 > -dy {
      err -= dy
      x += sx
    }
    if e2 < dx {
      err += dx
      y += sy
    }
    left -= 1
    if left == 0 {
      yield
      left = rate
    }
  }
  plot(c, x1, y1, ink)
}

task block(c: canvas, x0: u8, y0: u8, x1: u8, y1: u8, ink: u8, rate: u8) {   // filled; `rate` rows a tick
  var y = y0
  var left = rate
  while y <= y1 max rate {
    hline(c, x0, x1, y, ink)
    if y == 255 { return }
    y += 1
    left -= 1
    if left == 0 {
      yield
      left = rate
    }
  }
}

task circle(c: canvas, cx: u8, cy: u8, r: u8, ink: u8) {    // an outline; 32 pixels a tick
  var x: i16 = r as i16
  var y: i16 = 0
  var err: i16 = 1 - x
  while x >= y max 4 {
    plot8(c, cx as i16, cy as i16, x, y, ink)
    y += 1
    if err < 0 {
      err += y + y + 1
    } else {
      x -= 1
      err += (y - x) + (y - x) + 1
    }
    if (y & 3) == 0 { yield }
  }
}

proc plot8(c: canvas, ox: i16, oy: i16, x: i16, y: i16, ink: u8) {   // one step's eight mirror points
  put(c, ox + x, oy + y, ink)
  put(c, ox - x, oy + y, ink)
  put(c, ox + x, oy - y, ink)
  put(c, ox - x, oy - y, ink)
  put(c, ox + y, oy + x, ink)
  put(c, ox - y, oy + x, ink)
  put(c, ox + y, oy - x, ink)
  put(c, ox - y, oy - x, ink)
}
```

```ldh
// ---- flood fill: by rows, from a stack of seeds --------------------------------------

task flood(c: canvas, x: u8, y: u8, ink: u8, rate: u8) {     // `rate` rows a tick
  let old = ink_at(c, x, y)
  if old == ink { return }
  var todo: ring<Seed, 32> = []
  todo.push(Seed(x: x, y: y))
  var left = rate
  while todo.size() > 0 max rate {
    let s = todo.pop() else { break }
    if ink_at(c, s.x, s.y) == old {                         // not filled since it was pushed
      let xl = extent(c, s.x, s.y, -1)
      let xr = extent(c, s.x, s.y, 1)
      hline(c, xl, xr, s.y, ink)
      if s.y > 0 { seed_row(c, &todo, xl, xr, s.y -| 1, old) }
      if s.y +| 1 < c.height { seed_row(c, &todo, xl, xr, s.y +| 1, old) }
    }
    left -= 1
    if left == 0 {
      yield
      left = rate
    }
  }
}

proc seed_row(c: canvas, inout todo: ring<Seed, 32>, xl: u8, xr: u8, y: u8, old: u8) {
  var x = xl                                 // one seed for each run of `old` between xl and xr
  while x <= xr max 160 {
    let end = extent(c, x, y, 1)
    if ink_at(c, x, y) == old && todo.size() < 32 { todo.push(Seed(x: x, y: y)) }
    if end == 255 { return }
    x = end + 1
  }
}
```

```ldh
// ---- playful tools ---------------------------------------------------------------------

proc wobble(inout p: Pen, reach: u8) {       // an unsteady hand: move the pen up to `reach` each way
  let dx = rand(0, reach + reach)
  let dy = rand(0, reach + reach)
  p.x = clamp((p.x as i16) + (dx as i16) - (reach as i16), 0, 255) as u8
  p.y = clamp((p.y as i16) + (dy as i16) - (reach as i16), 0, 255) as u8
}

proc spray(c: canvas, p: Pen, reach: u8, count: u8) {       // `count` dots scattered round the pen
  repeat count {
    let dx = rand(0, reach + reach)
    let dy = rand(0, reach + reach)
    put(c, (p.x as i16) + (dx as i16) - (reach as i16), (p.y as i16) + (dy as i16) - (reach as i16), p.ink)
  }
}

proc confetti(c: canvas, count: u8) {        // the randomizer: short dashes of any ink, anywhere
  repeat count {
    let x = rand(0, c.width -| 1)
    let y = rand(0, c.height -| 1)
    let n = rand(1, 6)
    let ink = rand(0, 3)
    hline(c, x, x +| n, y, ink)
  }
}

task bomb(c: canvas, x: u8, y: u8, reach: u8) {             // blow a hole: debris flies out, a crater is left
  var r: u8 = 2
  while r <= reach max 1 {
    spray(c, Pen(x: x, y: y, ink: 3), r, 8)                 // dark sparks at this radius
    spray(c, Pen(x: x, y: y, ink: 0), r, 24)                // and the picture eaten away
    r +|= 2
    wait 2
  }
  await block(c, x -| (reach >> 1), y -| (reach >> 1), x +| (reach >> 1), y +| (reach >> 1), 0, 4)
}
```

**The tools Ben asked for** (rulings ▸ Twenty-ninth round 13: "bombs, erratic drawing tools, and randomizers"; an original design, not a recreation of any program): `bomb` eats the picture outward from a point over a dozen ticks and leaves a crater; `wobble` makes any tool erratic by shaking the pen it is given; `spray` scatters; `confetti` is the randomize button. A stamp tool is `stamp` itself with the author's sprite frames. Each is a few lines over the built-ins, which is the point of the example: a tool the kernel lacks is one the author can write.

### Typing notes

- *Coordinates.* The built-ins take `u8`. Arithmetic that can leave the canvas is done in `i16` and goes through `put`, whose test makes its two `as u8` narrowings exact. Pen movement uses `-|` and `+|`, which stay `u8` and clamp at 0 and 255; the canvas's own clip does the rest, since no canvas is 255 pixels a side.
- *Bresenham in `i16`.* `dx` and `dy` are at most 255, `err` stays within ±510 and `err + err` within ±1,020. `e2` is written as a sum because `err * 2` would be `i32` by the product rule (04 §6). `-dy` is a minus on a signed value.
- *The circle.* `err`, `x` and `y` stay within ±3·r, under 800 for any `u8` radius. `y & 3` is `i16` with a literal, an integer mask.
- *`rand`.* Each call is the whole right-hand side of a `let` (03 ▸ Callables), with `u8` bounds, so it is `u8`; `reach + reach` wraps past a reach of 127, a precondition. The tools draw from the scene's default stream, so a seeded test pins what a bomb destroys.
- *Callables and effects.* Drawing is a proc-level effect, so everything that draws is a `proc` or a `task` and each call is a statement; `ink_at` and `extent` are `fn`s and stand in conditions. `seed_row` takes the seed stack `inout`, which a proc may and a task may not (D-INOUT-IN-TASK): `flood` owns the ring in its frame and lends it for the length of each call.
- *Loops.* Every task loop carries `max`, which counts iterations since the last wait (04 §4): `line`, `block` and `flood` count down `left` and yield at 0, so `max rate` is exact; `circle` yields when `y` reaches a multiple of 4; `bomb` waits on every pass. `dab`'s bound is its largest brush, 8; `seed_row`'s is the widest canvas, 160.
- *The ring.* `todo.push` is guarded by `todo.size() < 32`, so the bodies never push on a full ring, whose meaning was S4's open G22 (ruled since: it drops the oldest item, DG-2). `let s = todo.pop() else { break }` narrows the optional result.
- *Exclusivity.* `draw.dab(pad, pen)` passes the pen by value to a callee that writes only the canvas; `draw.wobble(&pen, 2)` passes it `inout` alone.
- *Preconditions, not checked:* `rate` is at least 1; a brush `size` is at most 8; `box` and `block` are given `x0 <= x1` and `y0 <= y1`; `wobble`'s and `spray`'s `reach` is at most 127.

**A flood can stop short.** The seed stack holds 32 rows. A region so tangled that more than 32 runs wait at once loses the ones that do not fit, and the flood leaves gaps. The user sees an unfilled pocket and fills again there. A stack that could never overflow would need a seed per row of the canvas for every run on it, which no fixed size gives.

**Bit-determinism.** Integers only; each built-in is defined pixel by pixel, so the buffer after any call is a function of the buffer before and the arguments; the tools' randomness is the scene's stream, compared state already; and which tiles the trickle queues on which tick comes from the shared shaping function (04 §7), as text's and `animtiles`' do.

### Cost

**Revision 1670 (2026-11-23, leaf `3THajO`; review rv264 F3):** measured, on canvas.asm as rewritten then. This read "Estimates [I: instruction counts for routines that are not yet written …; ±40%]", with the third column's estimates alone; the first cartridge build (leaf `rGCEBO`) drew pixel by pixel, with a multiply loop and a shift loop for every pixel, and cost 10 to 150 times them (the "before" figures below). The rewrite draws a byte of 8 pixels at a time, finds a pixel's column of tiles in a ROM table, and keeps the descriptor between calls. Three estimates cannot hold, each for a reason the estimate predates:

- *Dirty marks.* Revision 1620 (04 §7) marks a tile only where its bytes change, so every byte is compared before it is written, and each changed tile sets its dirty bit. A row's tiles are `rows` apart in the column-by-column numbering, so `hline` finds each tile's bit afresh (≈ 60 M); a column's tiles are consecutive, so `vline` and `fill` walk theirs.
- *The layout.* A row's bytes are a column of tiles apart (`rows × 16` bytes), so each tile an `hline` or `extent` crosses costs a 16-bit add, not the next byte.
- *The queue.* A tile the trickle queues costs the write queue's `QAppendEntry` ≈ 375 M and its drain ≈ 100 M (queue.asm), not the ≈ 136 M this table assumed for "the copy `animtiles` makes"; the canvas's own share is ≈ 210 M a tile.

Measured with `ldh measure m.ldh --logic-ticks 80` on dmg (M-cycles, so independent of the host's load), each program `canvas pad 128x96`, `wait 40`, then the statement, which the worst tick (tick 40) holds with the trickle of up to 7 of the tiles it dirtied; an idle tick 40 is 604 M. The routine's own span is `gbcli measure <Routine>..<its end label>` on the same ROM. A frame is 17,556 M-cycles.

| piece | estimate | worst tick before | worst tick after | the routine alone, after |
|---|---|---|---|---|
| `plot` that changes nothing | ≈ 110 M | 1,644 | 1,092 | ≤ 312 (to the trickle's start) |
| `plot` that changes a pixel | ≈ 110 M | 6,678 | 3,156 | ≤ 402 |
| `ink_at` | ≈ 80 M | 1,598 | 1,046 | ≤ 272 |
| `hline(pad, 0, 127, 50, 3)` | ≤ 540 M | 57,725 | 8,018 | 1,764: ≈ 200 + ≈ 100 a tile crossed and changed |
| `vline(pad, 60, 0, 95, 3)` | ≈ 1,200 M | 41,945 | 7,942 | 2,605: ≈ 16 a pixel + ≈ 70 a tile |
| `extent` across 128 px, either way (a line drawn in tick 0) | ≈ 220 M | 33,081 / 32,700 | 1,436 / 1,425 | 524 / 513: ≈ 15 M a byte of 8 pixels |
| `fill(pad, 2)` on ink 0 | ≈ 9,000 M | 67,633 | 19,927 | ≤ 15,172: ≈ 3 M a byte written, ≈ 20 a tile; a fill that changes nothing is ≈ 19,030 (the compare is ≈ 5 M a byte), and its tick 19,634 |
| `stamp`, 8 × 8 at x 20, y 20 (**Revision 1861**) | ≈ 450 M | not built | 8,747 (tick 40, with the trickle of the tiles it dirtied) | 4,224 |
| the trickle, 7 tiles a tick (a `goto T seamless` to a scene naming the dirty pad) | ≈ 1,100 M | 7,751 | 5,934 | 4,106 for the canvas, of which 7 × ≈ 375 is `QAppendEntry` |
| tick 0, the display off, landing the whole pad (tile copies straight to video memory) | ≈ 28,000 M | 84,722 | 36,092 | ≈ 185 a tile: 80 the copy |

`stamp`'s row is **Revision 1861 (2026-11-24, leaf `bclJUH`)**: measured on the same program shape (`canvas pad 128x96`, `fill(pad, 1)`, `wait 40`, then `stamp(pad, ball, 0, 20, 20)` of an `8x8` sprite, `ldh measure --logic-ticks 80`, and `gbcli measure CanvasStamp..CanvasStamp.done` on its ROM), so the estimate above was about ten times low, as the others' were before Revision 1670: the frame's object is 8 rows kept of 16, each row shifted into two bytes of two columns of tiles, and each changed byte marks its tile. A row of color 0 is skipped before any shifting (not measured; the `ball` art has none). The programs and the scripts that run them were scratch (target/c87 in the leaf's worktree); each is the statement in the row's first column on the program above.

So per tick: a held pen (`dab` at size 2) is about 250 M; `line` at 16 pixels a tick about 2,300 M; `block` at 4 rows a tick across `pad` about 2,200 M; `flood` at 4 rows a tick about 4,000 M on open ground [I: per row, two `extent`s, an `hline` and two `seed_row`s of one run each]; a `bomb` tick about 4,300 M [I: 32 `put`s and 64 `rand`s]. Each fits beside the trickle's 1,100 M with room for the app's own work. The author's lever is `rate`. (**Revision 1670 (2026-11-23, leaf `3THajO`):** these sums are the estimates', not measured; with the table's measured figures a tick that trickles 7 tiles spends ≈ 5,300 M on them, about a third of the frame, and a `flood` row of two `extent`s and an `hline` across `pad` ≈ 2,800 M, so `flood` at 4 rows a tick is nearer two thirds of a frame than a quarter; `rate` is still the lever, and a lower one keeps a tick in its frame. `fill` across `pad` is ≈ 15,000 M, most of a frame by itself: fill inside a `cut`, as above.)

### Where it lands

When [question 68](11-open-questions.md) is ruled, each part gains:

> **Applied 2026-11-22 (leaf `oEJ1fu`; rulings ▸ Thirty-fourth round 7).** 02 Revision 1541 (the item, and `canvas` among the contextual keywords; `scripts/ldh.lark` is retired, so the grammar is ldh-syntax's); 03 Revision 1542 (▸ A canvas, beside the asset handles: the handle, its fields and the seven built-ins' signatures); 04 Revision 1543 (§7 ▸ Canvases, the normative text; §8, a `saved` canvas and `restore`; §11, the compared checksum); 05 Revision 1544 (▸ Canvas among the services, ▸ Save/SRAM, ▸ Kernels); 06 Revision 1545 (▸ Memory layout, ▸ Budgets, ▸ Trace format); 08 Revision 1546 (D-CANVAS-SIZE, with its catalog row); 09 Revision 1547 (▸ Budgets). The rows below are the proposal as it stood; where a part says more (the ruled save case of D-CANVAS-SIZE, the 248-pixel side, what a canvas holds at power-on), the part is the rule.

| part | gains |
|---|---|
| 02 and `scripts/ldh.lark` | the item `canvas NAME SIZE ["saved"]`; `canvas` among the asset handle types |
| 03 ▸ Asset handles | the `canvas` handle and its three read-only fields |
| 04 §7, beside *Logic-readable maps* | this part's ▸ What a canvas is and ▸ How pixels reach the screen, as the normative text; the built-ins' pixel-exact definitions |
| 04 §8 and 05 ▸ Save/SRAM | a `saved` canvas in the save record; `restore` marks every tile dirty |
| 05 ▸ The services | "Canvas": the buffer and the built-ins as `std.hw` with a model; the trickle as `std`, a routine like `animtiles` |
| 06 ▸ Memory layout, Budgets, Trace | the buffer and dirty bits in the scene union (or with the `var`s when `saved` or shared between scenes); the tile and RAM lines of `ldh budget`; and in the trace a 16-bit checksum of each canvas with its count of dirty tiles, compared, so a divergence names the tick without a 3 KB record |
| 08 | D-CANVAS-SIZE (a side not a multiple of 8, or more tiles than the background has); the write-budget and VRAM reports name the canvas |
| 09 ▸ Budgets | the canvas's tiles in the 256 |

### Gaps these bodies hit

- **DG-1. The surface itself.** A declaration, a handle type, and built-ins that set pixels are new language. *Recommend:* as above. [Open question 68](11-open-questions.md). (**Ruled 2026-11-10 (rulings ▸ Thirty-fourth round 7), as recommended, with `wipe` renamed `fill`; applied 2026-11-22, ▸ Where it lands.**)
- **DG-2. What `push` does on a full ring** is still S4's G22. The bodies avoid it; `flood` (then `fill`) would be simpler if `push` returned whether it fit. *Recommend:* rule G22 that way. (**Superseded 2026-11-15 (rulings ▸ Ninety-second round 7, [question 600](11-answered-questions.md) (a), leaf `qLq2C9`):** G22 is ruled the other way: a `push` on a full ring drops the oldest item and gives no value (03 ▸ Types, Revision 241), so the bodies keep their `todo.size < 32` guard, which is what keeps a seed from being lost.)
- **DG-3. A sprite frame as an argument.** `stamp` takes a sprite handle and a frame number, because no part gives "a frame of any sprite" a type name (03 has one type per sprite's frames). *Recommend:* leave it; the number is checked by the interpreter, as `block.frames[k]` is.
- **DG-4. A full-screen canvas** needs the tile-data switch mid-frame. Parked in the backlog; un-parked by a program that needs more than 256 canvas-and-background tiles.
