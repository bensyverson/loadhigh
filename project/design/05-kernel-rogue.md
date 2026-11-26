# LoadHigh: the roguelike's runtime pieces: wipes, tile animation, a big boss

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md), under [05-runtime-kernels.md](05-runtime-kernels.md) ▸ Kernels. Written 2026-11-10 (seventeenth session, leaf `ETnBkt`) for the example-games test (leaf `TLRpK3`), on the model of [05-kernel-shmup.md](05-kernel-shmup.md) and [05-kernel-draw.md](05-kernel-draw.md).

**Status: ruled and applied to the parts; the two modules are embedded as `std.wipes` and `std.bigsprite` (Revision 1650, below), and `show` and `reseed` are built only in part (`show` is built on both executors since 05 Revision 1791, and `show_at` in the runner on both since 07 Revision 1922, leaf `qMT4Z1`; ~~what is not built is `show_at` in the runner~~)** (▸ Where it lands). Questions 79 to 81 were ruled as recommended (rulings ▸ Thirty-fourth round 2 and 3, Thirty-fifth round 2 and 3): the raster target `show`, with its two conditions (a band that shows every line costs nothing that frame, and `show` is refused beside a `double` map for now); question 80's four sentences as first worded, sentence 4 included, so the streamer draws a `ram` map from its shadow; and `NAME.reseed(n)`, its argument 1 to 65535. One piece of new language, the target, and one built-in; everything else is two small `std` modules written in LoadHigh as it stands. (**Revision 1559 (2026-11-22, leaf `ETnBkt`):** this read "a proposal with three questions outstanding … Nothing here is in parts 01–04, 06–09 or 11 yet".)

> **Revision 1650 (2026-11-23, leaf `32pC47`):** ▸ `std.wipes` and ▸ `std.bigsprite`'s blocks are embedded as crates/ldh-std/std/wipes.ldh and std/bigsprite.ldh, byte for byte (crates/ldh-std/tests/it/design_blocks.rs ties them, so an edit to the blocks is an edit to the module), each with an `ldh help std` page (`ldh help std wipes`, `ldh help std bigsprite`) whose example is checked. `std.wipes` checks clean, and its example, with a `show` band, runs on the interpreter (`ldh run`; veil reaches 0 in 32 ticks); ~~`ldh build` of it is Unsupported until the cartridge lowers `show`~~ **[the cartridge lowers `show` since Revision 1791 (05 ▸ Raster bands): the example builds and agrees with the interpreter, crates/ldh-oracle/tests/it/show_rom.rs ▸ the_wipes_help_example_builds_and_agrees]**. `std.bigsprite` does not check clean through today's checker: the two `mend` lines, `settile(level, … tile_at(level, …))`, give D-CHECKER-GAP (the result of `tile_at`; no type for `settile`'s `tile`) whenever the module is checked as a module, including from a program with one tileset that `use`s it, though the same source pasted into such a program checks clean and its tasks run on the interpreter (`stride` and `vanish` moved the ogre and set `shown`). Both gaps are pinned in crates/ldh-std/tests/it/check.rs and crates/ldh-help/tests/it/examples_check.rs, exactly, so fixing the checker fails them. `ldh build` of a program using it is Unsupported for another reason, a use of `self`. **A correction to ▸ What it looks like in a game:** the module declares its own `record Cell`, so `bigsprite.fits`, `stride` and the rest take a `bigsprite.Cell`, not `std.grid`'s, and the example's `use std.grid { Cell, Gridded }` with `Cell(x: 4, y: 1)` given to them is D-TYPE-MISMATCH and D-PROTOCOL-FIELD-MISSING; a game that uses both imports `Cell` from one and names the other `bigsprite.Cell` or `grid.Cell`, or the module should `use std.grid { Cell }` as its first comment says (the module's own `record Cell` line is the design's, left as written). **[Corrected by Revision 1691 below: the module now uses std.grid's `Cell`, and this paragraph's second half is what was done.]** **[Also corrected by Revision 1704 below: `mend` now calls `repaint`, so `std.bigsprite` checks clean, alone and from any program that uses it, and the two gaps and their pins are gone.]**

> **Revision 1691 (2026-11-23, leaf `av7bXi`; Ben: "no same name for different things"):** the module no longer declares its own `record Cell`; its first line after the comment is `use std.grid { Cell }`, as its comment always said, so a game's grid and its big sprites share one `Cell` (03 Revision 22: an imported type is the module's type, a name two modules bring is D-AMBIGUOUS-NAME; no new feature). **This corrects Revision 1650's paragraph above** (the "correction to ▸ What it looks like in a game", whose last clause left the module's own `record Cell` "as written"): `bigsprite.fits`, `stride` and the rest take `std.grid`'s `Cell`, so the example's `use std.grid { Cell, Gridded }` with `Cell(x: 4, y: 1)` checks, with no D-TYPE-MISMATCH or D-PROTOCOL-FIELD-MISSING (crates/ldh-check/tests/it/bigsprite_cell.rs), and the module's `ldh help std` page imports `Cell` from std.grid. The block and crates/ldh-std/std/bigsprite.ldh changed together (design_blocks.rs). **The D-CHECKER-GAP's cause** (rv265; leaf `av7bXi`'s probes): it is std_modules.rs's standalone check of the module, kept as a constant and reported to every program that uses the module, in a context of no tileset, where a bare `map` has no tile kind to type `tile_at`'s result or `settile`'s `tile` by; a program of no tileset hits the same two gaps with the same lines written in it. Not fixed here: typing the module's body by the using program's tilesets cannot reach a program of several tilesets (D-TILE-AT-TILESETS), and the standalone check is what is reported. The question is on the leaf (a per-cell mend built-in beside `settile` and `clear_edits` would leave `bigsprite` no `tile_at` or `settile` at all). **[Settled by Revision 1704 below: ruling (a), a per-cell built-in.]** **Revision 1704 (2026-11-23, leaf `av7bXi`; Ben's ruling (a) on the question above):** `std.bigsprite` has no `tile_at` or `settile` any more: `mend` redraws a cell with the new built-in `repaint(level, x, y)` (05 ▸ The one map read, Revision 1700), which puts the map's own current tile back as `settile(level, x, y, tile_at(level, x, y))` did, with no tile type to name. So the module checks clean when checked alone (std_modules.rs's standalone check, in a context of no tileset, reports nothing), from a program of one tileset and from a program of several (it is no D-TILE-AT-TILESETS), and the pins of the two D-CHECKER-GAP are deleted (crates/ldh-std/tests/it/check.rs, crates/ldh-help/tests/it/examples_check.rs, crates/ldh-check/tests/it/rv52_probes.rs and bigsprite_cell.rs, the last of which now asserts a game of two tilesets uses the module with no refusal); `ldh run` runs the help example (300 logic ticks: the ogre ends on cell (4, 2) with `shown` set). **Not fixed here, and the cause still stands for other code:** a std module that calls `tile_at` or `settile` through a bare `map` parameter still has no tile kind in the standalone check (any program of no tileset has the same gap with the same lines written in it, and typing a module's body per using program cannot reach a program of several tilesets). The block and crates/ldh-std/std/bigsprite.ldh changed together (design_blocks.rs); `ldh build` of a program using the module is still Unsupported for a use of `self` (the example's `bigsprite.stride(self, …)`), which `repaint` does not touch. **Revision 1714 (2026-11-23, leaf `av7bXi`, item 3; corrects Revision 1650's "Unsupported for another reason, a use of `self`"):** the lowering takes `self` as a value now (a task's argument, a stored reference; ldh-lower equality.rs ▸ `base_ref`, calls.rs ▸ `store_args`; ldh-oracle tests/it/self_values.rs), and a program using `std.bigsprite` with its tasks builds and agrees (crates/ldh/tests/it/bigsprite_build.rs: `stride(self, level, cell)`, `ldh test --on both`). The help example still does not build, for two other limits of the backend that its `mend` meets: `repaint` (as `settile`) through a map handle needs an `edits` log and no `ram` map in the program, and the example's map is `ram`; and an `edits` map of `cell 16` is not lowered, which is what the module's 16-pixel cells want. Neither is a language question.

> **Revision 1720 (2026-11-23, leaves `DDhKVq` and `MbIu2X`; corrects Revision 1714's last two sentences, that the help example does not build):** `std.bigsprite`'s help example builds with `ldh build` (crates/ldh/tests/it/bigsprite_build.rs `the_help_pages_example_builds`), and the module builds and agrees under `ldh test --on both` over a `ram` map of `cell 16` (the example's), an `edits` map of `cell 16` and an `edits` map of `cell 8`. Two backend limits lifted: `settile` and `repaint` through a map handle (the module's `mend` takes its map as a parameter) work beside a `ram` map, and an `edits` map of `cell 16` within the hardware map is built (04 §7, Revision 1720; patterns.md Errata 440). **The precondition stands: the map is not streamed.** The streamer redraws a column from the map and cuts the picture, and with a `ram` map streamed from its shadow (Revision 1721) that is as true of a generated floor as of a ROM one, so the lair's map is one the hardware map holds whole (at most 16 × 16 `cell 16` cells), not the open-world floor.
>
> **Revision 1721 (2026-11-23, leaf `MbIu2X`; edits ▸ Gaps' "smooth room scrolling" row):** question 80 sentence 4 is built on both executors: a generated floor in a `ram` map larger than the hardware map scrolls with the camera, its lines drawn from the shadow (05 ▸ Camera and streaming, Revision 1721). The floor's size is bounded by WRAM, not by the streamer: today at most 3,328 shadow bytes (a `cell 16` floor of 64 × 52 cells, 1,024 × 832 px; patterns.md Errata 440), so a 64 × 64 floor needs a WRAM-layout decision first (leaf `MbIu2X`'s note). A `ram` map's legend spawns do not become spawn points. (**Correction, rv267 F3:** 64x52 builds, but it is not a fixed limit: the bound depends on the program's other WRAM state, 128x27 (3,456 bytes) also builds, and 64x53 is refused cleanly.)

**What this part does not hold.** The roguelike's own kernel (floor generation, the turn loop, the field-of-view algorithm, inventory, dialog flow) is left to the example agent on purpose (rulings ▸ Twenty-seventh round 4, Twenty-ninth round 13). ▸ What the roguelike's kernel can rely on is the handover: what the language and runtime already carry for it, and where they stop.

Evidence markers are the design set's: **[V]** verified against a named source, **[I]** inference with the arithmetic shown, **[R]** recollection.

| piece | what it is | new language? |
|---|---|---|
| wipes | a raster band that blanks screen lines, `raster NAME show { … }`, and `std.wipes`, four small pattern tables | one raster target, `show` (question 79) |
| tile animation | torches and water are `animtiles` as 04 §7 already defines it | none; nothing is missing |
| the big boss | `std.bigsprite`: an actor with no sprite whose picture is drawn on the background with `blit` | none; it rests on four sentences about map writes that 04 does not say (question 80) |
| seeding | `NAME.reseed(n)` on a random stream, so a floor can be generated again from a saved seed | one built-in (question 81) |

## What it looks like in a game

A boss lair: the floor opens with a wipe, two torches burn, water ripples, and an ogre three cells square stands on the background. The hero moves on `std.grid`.

```ldh
game Depths { target: dmg, edition: 1, sram: 8192 }

use std.grid { Cell, Gridded }
use std.wipes
use std.bigsprite { Big }

tiles crypt (rock, floor, stairs, torch, torch2, torch3, water, water2, water3, water4)
tileprops crypt { solid: [rock, torch], hazard: [water], exit: [stairs] }
animtiles flame (torch, torch2, torch3) every 8
animtiles ripple (water, water2, water3, water4) every 12

picture ogre_idle 48x48 from "assets/bg/ogre_idle.png"
picture ogre_roar 48x48 from "assets/bg/ogre_roar.png"
sprite hero 16x16 (down, up, side)
palette plain (white, lightgray, darkgray, black)
palette struck (black, darkgray, lightgray, white)

var depth: u8 = 1 saved
var veil: u8 = 255                           // shut at power-on, so the first floor opens with a wipe

raster curtain show {
  lines 8..144: wipes.SHUTTER[line >> 3] >= veil     // lines 0..8 are the HUD's row and stay
}

map lair cell 16 tiles crypt ram legend { '#': rock, '.': floor, 't': torch, '~': water, '>': stairs } """
##########
#t......t#
#........#
#..~~....#
#........#
#.......>#
#........#
#........#
##########
"""

actor Hero: Gridded 16x16 sprite hero {
  cell: Cell = Cell(x: 1, y: 6)
  on press up { await step(self, Dir.up) }
  on press down { await step(self, Dir.down) }
  on press left { await step(self, Dir.left) }
  on press right { await step(self, Dir.right) }
}

actor Ogre: Big 48x48 {                      // no sprite: its picture is background tiles
  cell: Cell = Cell(x: 4, y: 1)
  wide: u8 = 3
  tall: u8 = 3
  art: picture = ogre_idle
  shown: bool = false
  hp: u8 = 12
  loop {                                     // its turn: a step down, a step back
    wait 90
    let down = Cell(x: cell.x, y: cell.y + 1)
    let clear = Hero.alive && bigsprite.fits(self, lair, down) && !bigsprite.inside(Hero.cell, down, wide, tall)
    if clear { await bigsprite.stride(self, lair, down) }
    wait 90
    await bigsprite.stride(self, lair, Cell(x: 4, y: 1))
  }
}

task step(h: Hero, d: Dir) {
  let to = grid.ahead(h.cell, d)
  if Ogre.alive {
    if bigsprite.covers(Ogre, to) {          // the ogre stands there: strike it instead of moving
      await strike()
      return
    }
  }
  let from = h.cell
  let shoved = grid.push(h, d, lair)
  if h.cell != from { await grid.slide(h, d, 8, shoved) }
}

task strike() {
  if !Ogre.alive { return }
  Ogre.hp -|= 3
  bigsprite.pose(Ogre, ogre_roar)
  bg.pal = struck                            // a flash: the whole background, for four ticks
  wait 4
  bg.pal = plain
  wait 8
  if !Ogre.alive { return }
  if Ogre.hp > 0 {
    bigsprite.pose(Ogre, ogre_idle)
    return
  }
  suspend others {                           // it falls: nothing else moves while it goes
    if Ogre.alive { await bigsprite.vanish(Ogre, lair) }
  }
  if Ogre.alive { kill Ogre }
}

scene Lair {
  hud top 1
  map lair
  raster curtain                             // the scene setting that selects the band (see the note below)
  spawn Hero(pos: (16, 96))
  let o = spawn Ogre(pos: (64, 16)) else { goto Lair }
  bigsprite.show(o)
  text "FLOOR {depth}" at (0, 0)
  suspend others {
    while veil > wipes.OPEN max 1 {          // open: 32 ticks at 8 a tick
      veil -|= 8
      yield
    }
  }
  wait until !Ogre.alive
  wait 30
  suspend others {
    while veil < wipes.SHUT max 1 {
      veil +|= 8
      yield
    }
    depth += 1
    goto Lair
  }
}

start Lair
```

**The one line that does not parse yet.** A scene selects a band with the scene setting `raster curtain`, beside `hud` and `map`. That setting is ruled (rulings ▸ Twenty-sixth round 2) and not yet applied (leaf `MtMvWz`), so today's checker refuses it [V: `ldh check` gives D-RESERVED-NAME on the line, 2026-11-10]. It stands above as a comment so that the block parses; read it as the setting.

> **Corrected 2026-11-10 (leaf `MtMvWz`).** The setting is applied (02 Revision 28; both checkers parse it), so the line above is no longer a comment. The paragraph is the record of how it stood.

Every effect is visible where it happens. The wipe is the author's own `var` and an eight-word band. The torch and the water are two declarations. The boss is an actor, so its turn is a script, its health is a field, and killing it is `kill`.

## Wipes

### What a wipe is

A wipe is a transition that covers or uncovers the screen a few lines at a time. In LoadHigh it is three things the author already knows how to write:

1. **A veil**: a `u8` the author owns. 0 is open and 255 is shut. It is a top-level `var`, so it keeps its value across a `goto`.
2. **A band that blanks lines**: `raster curtain show { lines 8..144: wipes.SHUTTER[line >> 3] >= veil }`. Each line is shown while its entry in the pattern table is at or above the veil, and blank once the veil has passed it.
3. **A loop that moves the veil**, in the scene's script: `while veil < wipes.SHUT max 1 { veil +|= 8; yield }`.

The only new language is the word `show` in item 2.

### The raster target `show` (ruled; question 79)

`raster NAME show { lines A..B: EXPR }` declares a band whose value is a `bool` per line.

- **True shows the line; false makes it blank.** A blank line shows the blank color and nothing else: no background, no fixed layer, no sprites. ~~The blank color is the one a `cut` shows (04 §7: white on the `dmg` target), so a shut veil and a cut's blank frames look the same.~~ **The blank color is the palette's index 0 (04 §7 Revision 1790, Ben's ruling of 2026-11-23): white under the identity palette, so the two look the same there, and black under `inverted`.**
- **Lines no clause names are shown.** The band above leaves lines 0–7 alone, so a one-row top HUD stays up through the wipe.
- **The expression follows the rules bands already have** (04 §7 ▸ Raster bands): it is `fn`-pure, and it uses `line` only inside an index (D-BAND-NOT-TABLE). An index may shift or mask it, `T[line >> 3]` or `T[line & 7]`, as the paper raster game's `WAVE[(line +% t) & 31]` does [V `fixtures/parse/s4/raster.ldh:38`]. An expression that is not a `bool` is D-TYPE-MISMATCH.
- **It is selected like any band**, by the scene setting `raster NAME`. A scene that does not select it shows every line.
- **In a test**, `show_at(line) -> bool` reads the band's value on a line, as `scroll_x_at(line)` does for `scroll.x` (rulings ▸ Twenty-sixth round 2): legal only in `test` blocks.

**Why it is general, and not for one game.** Blanking lines is the per-line form of something every target has: a way to turn the picture off for part of the frame. Besides wipes it gives letterbox bars for a cutscene, a title that is revealed row by row, a screen that "powers down" to a line, an eye that blinks shut, and a blank bar between two halves of a split screen. The [kernel catalog](../2026-11-09-kernel-catalog.md) lists `wipes` under hardware-showcase modules and names glitch effects as a use case; both sit on it.

**What it does not need.** It does not need palette animation (backlog, rulings ▸ Twenty-sixth round 7), the canvas (question 68) or the window.

### `std.wipes`

The module is data: pattern tables, two names for the ends of a veil, and one `fn`. A wipe has no step proc because moving a `u8` is one statement, and no task because a task cannot take `inout` (03 ▸ Parameters, D-INOUT-IN-TASK), so the loop is the author's three lines.

```ldh
// std.wipes. A veil is a u8 the author owns: 0 is open, 255 is shut.
// A pattern is a table of thresholds: its line is blank once the veil has passed its entry.
let OPEN: u8 = 0
let SHUT: u8 = 255

// By tile row (index with line >> 3). Every entry is under 255, so a shut veil hides every line.
let ROLL: u8[18] = [0, 14, 28, 42, 56, 70, 84, 98, 112, 126, 140, 154, 168, 182, 196, 210, 224, 238]
let SHUTTER: u8[18] = [0, 30, 60, 90, 120, 150, 180, 210, 240, 240, 210, 180, 150, 120, 90, 60, 30, 0]
let SCATTER: u8[18] = [98, 224, 28, 154, 70, 196, 0, 126, 238, 56, 182, 14, 140, 84, 210, 42, 168, 112]

// By line within a tile row (index with line & 7): venetian blinds, eight lines to a slat.
let BLINDS: u8[8] = [0, 36, 72, 108, 144, 180, 216, 252]

// The step that shuts or opens a veil in `over` ticks: 255 / over, rounded up.
fn pace(over: u8) -> u8 {
  return ((254 + (over as u16)) / (over as u16)) as u8
}
```

| pattern | the band's expression | what it looks like |
|---|---|---|
| `ROLL` | `wipes.ROLL[line >> 3] >= veil` | a blind pulled down from the top, a tile row at a time |
| `SHUTTER` | `wipes.SHUTTER[line >> 3] >= veil` | closes from the top and bottom edges to the middle |
| `SCATTER` | `wipes.SCATTER[line >> 3] >= veil` | tile rows vanish in a shuffled order |
| `BLINDS` | `wipes.BLINDS[line & 7] >= veil` | venetian blinds: every slat thins by a line at a time |

A pattern is just a table, so an author's own is one `let`: a 144-entry table indexed `T[line]` gives a wipe that moves a line at a time.

**Typing notes.** `wipes.SHUTTER[line >> 3]` is a `u8` and `veil` is a `u8`, so the comparison is a `bool` in `u8` (04 §6). `line >> 3` is at most 17 and `line & 7` at most 7, so both indexes are in range for every line. `veil +|= 8` saturates at 255 and `veil -|= 8` at 0, so a loop that tests `veil < wipes.SHUT` or `veil > wipes.OPEN` ends exactly on the end value; its `max 1` is exact, since each pass yields (04 §4). In `pace`, the sum and quotient are `u16`, at most 509, and the closing `as u8` cannot fail for `over` ≥ 1; `over` of 0 divides by zero, a precondition the interpreter checks. Every table entry is at most 252, so `entry >= 255` is false on every line: shut means all blank. Every entry is at least 0, so `entry >= 0` is true: open means all shown.

**Bit-determinism.** The band's value is a pure function of one `var` and ROM tables. The `var` is compared state (04 §11); nothing else is state.

### A wipe across a scene change

A wipe runs across a `goto` because the veil is a `var` and both scenes select the band. Nothing new is needed: the scene start's implicit cut (04 §7) does the middle.

| when | what happens |
|---|---|
| tick T | the old scene's script enters `suspend others { … }`; everything else in the scene freezes at that statement (04 §5); the veil takes its first step |
| ticks T … T+31 | the veil rises by 8 a tick and the lines go blank; `animtiles` and the band keep running, since neither belongs to a frozen owner (04 §5) |
| tick T+32 | the loop's test fails; the script runs `goto`. The screen is all blank |
| between ticks | the implicit cut: the display goes off and the new scene's first tick runs, drawing its map with no write budget (04 §7). Its blank frames are the blank color, which is what the shut veil was already showing |
| tick T+33 | that first tick. The new scene's script enters its own `suspend others` and opens the veil by its first step; the band is filled in this tick's phase 6, so the first frame shown is still blank [I: `SHUTTER`'s largest entry is 240, under 255 − 8] |
| ticks T+33 … T+64 | the veil falls and the new scene appears |
| tick T+65 | the suspension ends; the new scene runs |

So a wipe out and in at 8 a tick is 65 ticks [I: 32 + 1 + 32], plus the cut's own blank frames: 2 for a scene that draws a resident map [V 04 §7: measured, 9 of 9 cuts], more for one that generates its floor (▸ What the roguelike's kernel can rely on). The blank frames cannot be told from the shut veil.

**How it composes with what exists.**

- **Scene start.** As above. The `goto` goes inside the `suspend others` body, so no other trail runs between the last step and the change (a suspension that ends at its statement lets later trails run that tick, 04 §5).
- **`cut { … }`.** A wipe within one scene, around a redraw: shut the veil, `cut { redraw() }`, open it. The cut's blank frames are hidden the same way.
- **`cut fade N { goto X }`.** A wipe takes the fade's place: a scene change uses one or the other. They do not interfere, since both end on the blank color and a scene entered by `cut fade` with the veil open fades in as always.
- **`goto X seamless`.** No use here: with the veil shut nothing can be seen to tear, but the first tick's writes are still charged to the budget.
- **`fade`, `bg.pal`.** Independent. A blank line is blank whatever the palette is.

### What the wipe asks of the raster service

The raster service is being designed for two bands in one scene in [05-kernel-racer.md](05-kernel-racer.md) at the same time as this part. These are requirements and assumptions, not a design; each is a place the two parts must be reconciled.

| | requirement | why |
|---|---|---|
| W1 | A per-line band and a HUD split live in one scene's schedule | the example has `hud top 1` and a `show` band; 06 ▸ Interrupts names LYC for splits and the HBlank interrupt for per-line bands, and does not say how one scene runs both |
| W2 | A scene may select two bands when their targets differ | a wipe over a scene that already has a `scroll.x` band (the racer's road, a parallax sky) |
| W3 | **A band that shows every line costs nothing that frame** | the band is a scene setting, so without this the per-line interrupt runs on every frame of the game, 41% of a frame (▸ Cost), to draw a wipe that happens once a minute. The fill already runs only when its inputs changed (06 ▸ Band fill); it can note that every line came out shown and leave the per-line interrupt off |
| W4 | The table a tick fills is in force for the frame that tick publishes, a scene's first tick included | the first frame shown after a `goto` must already be blank |
| W5 | A blank line hides the fixed layer and sprites as well as the background | otherwise sprites float on a blank screen |
| W6 | On the `dmg` target, blanking a line must not undo what another mechanism wrote | see below |

**The `dmg` mechanism is the service's choice of two** [R: Pan Docs ▸ LCDC and ▸ Palettes, not re-read for this part]:

- **LCDC bits 0 and 1 off for the line.** With bit 0 clear the background and window draw white on the DMG, and bit 1 turns objects off. It is one register write per line, the same shape and cost as the scroll path. But LCDC is also written by the HUD split (`rLCDC | OBJ`, 06 ▸ Window and sprites at a split) and its bit 3 belongs to the `double` map's flip (04 §7), so the table's bytes would have to carry both. The split's half can be folded into the table at compile time. The flip's half cannot, since a flip can land after the table is filled; the simple rule is to refuse a `show` band in a scene whose map is `double`.
- **BGP, OBP0 and OBP1 zero for the line.** Every shade becomes white. It touches no register a split or a flip owns, but it is three writes, and a shown line must put back the three palette shadows, which `fade` and `bg.pal` change. About 26 M-cycles to the last write on a blank line and 34 on a shown one [I: dispatch 5, `push af` 4, load the flag 3, test and branch 3–4, then three stores at 3 each, or three load-and-store pairs at 6 each], against the 41 M-cycles of the shortest HBlank plus the next line's mode 2 [I: (87 + 80) dots ÷ 4]. That is tight once interrupt latency is added.

This part recommends the first, with `show` refused beside a `double` map until a game needs both. Either way the per-line cost belongs to S3(c)'s successor to measure.

### Cost

| | cost | from |
|---|---|---|
| the handler, while any line is blank | 50 M-cycles a line: 7,200 M over 144 lines, 41% of a frame's 17,556 | [V 06 ▸ Interrupts: the band path's count for one register a line]; [I: 144 × 50; 7,200 ÷ 17,556] |
| the fill, on a tick the veil moved | ≈ 16–20 M a line, ≈ 2,300–2,900 M | [I: 06 ▸ Band fill's 12 M for a lookup and an add, plus a shift and a compare] |
| a wipe tick in all | ≈ 10,000 M, 57% of a frame | [I: 7,200 + 2,900] |
| an open veil | 0, given W3 | |
| RAM | 288 bytes, the two per-line tables any per-line band needs; 1 byte for the veil | [V 06 ▸ Memory layout] |
| ROM | 62 bytes of patterns | [I: 3 × 18 + 8] |
| write budget | none | a wipe writes no tiles |

A wipe tick is heavy, and it runs while the scene is suspended, so the frame has little else in it. A scene that keeps simulating under a wipe has 43% of a frame left.

### What a line-by-line wipe cannot do

**An iris is not a per-line effect.** The catalog names "iris, venetian, melt". A circle that closes on a point hides the left and the right of each line and shows the middle, which is two changes inside one line. LoadHigh has no mid-line raster writes, on purpose (01 ▸ What is deliberately absent: the interpreter cannot model them, and their cost exceeds HBlank). `SHUTTER` is the nearest thing a line target gives. A true iris would be drawn with tiles (black cells closing in, a few a tick through the write queue), or with the canvas if question 68 is ruled in; neither is designed here.

**A melt is a scroll band, which exists.** A picture that sags or wobbles as it leaves is `raster NAME scroll.y` or `scroll.x` over a table, the paper raster game's water effect with a growing amplitude. It needs nothing from this part. Run beside a `show` band it needs W2.

## Tile animation

**The premise checked: edition 1 already has it.** `animtiles` is specified in full in 04 §7 ▸ Background tile animation, with its routine in 05 ▸ Tile animation, its data in 09 ▸ How the language references assets, and five diagnostics in 08 [V: read 2026-11-10]. A declaration names a base tile kind and its frames; the runtime copies the next frame's pixels over the base's tile data on a fixed schedule; every cell showing the base changes at once and the map is untouched. The catalog's note that "`animtiles` covers part" of `tilefx` undersells it for this game: it covers all of what torches and water need.

**The torch and the water, written with what exists** (they are in the example above):

```ldh
tiles crypt (rock, floor, stairs, torch, torch2, torch3, water, water2, water3, water4)
tileprops crypt { solid: [rock, torch], hazard: [water], exit: [stairs] }
animtiles flame (torch, torch2, torch3) every 8
animtiles ripple (water, water2, water3, water4) every 12
```

What 04 §7 gives these two, with nothing added:

- **Properties hold in every frame.** A torch is `solid` and water a `hazard` whichever frame shows, since `props_at` reads the base.
- **They work under fog and on a generated floor.** A cell that is not yet revealed holds some other kind; `settile(lair, x, y, crypt.torch)` reveals a torch, and it is already burning, because the animation is of the tile data, not of the cell.
- **They do not step on the same tick.** The compiler staggers separate declarations. Here `flame` (every 8) takes offset 0 and `ripple` (every 12) takes offset 1, the smallest that differs from 0 modulo gcd(8, 12) = 4, so they never share a tick [I: 04 §7's offset rule; `flame` steps at ticks ≡ 0 mod 8, `ripple` at ticks ≡ 11 mod 12, which are ≡ 3 mod 4].
- **They keep running through a wipe, a `suspend` and a `cut fade`** (04 §5, §7 ▸ *Where it runs*).

**Cost.** The map is `cell 16`, so each kind is four tiles and a step is one 64-byte entry, charged 64 + E = 69 against B = 170 [V 04 §7 ▸ *Cost and budget*]. With the stagger the scene's worst animation tick is 69, not 138. The checker adds that 69 to every constant-size tick it sums, since a game's write can land on a step tick (04 §7), so a scene with these two has 170 − 69 = 101 left for its own writes on any tick, less the group header H = 8. That figure sets how fast fog can lift and how big a boss can be (below). In the tick: ≈ 8 M-cycles per declaration, and ≈ 424 M on a tick that steps one [V 05 ▸ Tile animation, itself [I]]. RAM: 2 bytes a declaration. VRAM: the two bases' 8 tiles; the other frames stay in ROM.

**What torches and water do not get, and whether it matters.** Two limits showed while writing the example. Neither blocks the game, so neither is designed; both go to the backlog with what would un-park them (▸ Where it lands).

1. *Every torch flickers in step.* All cells of one kind share tile data. Two torches out of phase need two kinds, and a frame may be named by only one declaration (D-ANIMTILES-FRAME-PLACED), so the second torch's frames must be drawn again in the strip under other names. Letting a frame after the base be a pixel source for several declarations would remove the duplication.
2. *A step rewrites all four tiles of a `cell 16` kind even when only the flame's two change.* Skipping the tiles that are identical in consecutive frames would cut a torch's step from 69 to 37 [I: 32 + 5]. It changes charges, which are semantics (04 §7), so it is an edition-level change, not a tuning.

## The big boss

### What it is

**A big sprite is an actor with no sprite of its own, whose picture is drawn on the background.** The author declares a kind that conforms to `bigsprite.Big`, gives it a `picture` for each pose, and calls the module's procs to draw it, move it and take it away. Because it is an actor:

- **It is declared and spawned like any other**, and its turn is its own script, so boss phases read as straight-line code with waits (01 ▸ Goals 2).
- **Its health, its phase and its place are fields**, so the oracle compares them every tick.
- **It is hit-tested two ways.** A grid game asks `bigsprite.covers(boss, cell)`. An action game needs nothing: the actor's `pos` and size are where the picture is, in map pixels, so `on hit Boss` fires as for any actor (04 §3 phase 4).
- **It dies by `kill`**, after `hide` or `vanish` has put the map back.

**Which layer, and what that does to the HUD.** The picture goes on the background, in the map's own space, so it scrolls with the camera and sits among the dungeon's cells. The HUD and the message box are the window (05 ▸ HUD and window) and are not touched: a scene has its `hud top 1`, its `messages` box and a big sprite together. D-DOUBLE-WINDOW-ROWS does not arise unless the map is `double`, and then the picture's writes go to the hidden buffer with a twin each, at twice the bytes (04 §7).

**How it is placed and moved.** `blit(picture, col, row)` writes the picture's tile numbers into the background at a tile position, one queue entry per tile row [V 08 ▸ D-WRITES-EXCEED-BUDGET's example: a 160×144 picture is 360 bytes in 18 entries]. A move blits the picture at its new cells and **mends** the cells it left: each is rewritten with the kind the map itself holds there, `repaint(level, x, y)` (**Revision 1704, above:** it was `settile(level, x, y, tile_at(level, x, y))`, which the standalone check of the module could not type). The map's own cells are never changed by the picture, so nothing has to remember what was underneath. It moves a whole cell at a time, which is how a turn-based game moves anyway.

**How it is animated.** `pose(b, art)` blits another picture of the same size. A flash is `bg.pal = NAME` for a few ticks (rulings ▸ Twenty-sixth round 2), which inverts or tints the whole background; palette animation is not needed. Small moving parts (eyes, a swinging arm, projectiles) are ordinary sprites of ordinary actors on top.

### `std.bigsprite`

```ldh
// std.bigsprite. A big sprite is an actor with no sprite of its own: its picture is drawn on
// the background, over the map cells it stands on. Maps are `cell 16`, as std.grid's are.
use std.grid { Cell }                        // the one Cell: a game's grid and its big sprites share it

let CELL_SHIFT: u8 = 4                       // 16 px cells
let NOWHERE: i8 = -128                       // a cell no box reaches

protocol Big {
  cell: Cell,                                // its top-left cell
  let wide: u8, let tall: u8,                // its size in cells
  art: picture,                              // the pose it shows: wide*16 by tall*16 pixels
  shown: bool,                               // true while its picture is on the background
}

// ---- drawing ---------------------------------------------------------------------

proc show(b: Big) {                          // draw it where it stands
  paint(b)
  b.shown = true
}

proc hide(b: Big, level: map) {              // put the map's own cells back
  if !b.shown { return }
  mend(level, b.cell, b.wide, b.tall, Cell(x: NOWHERE, y: NOWHERE))
  b.shown = false
}

proc pose(b: Big, art: picture) {            // change its picture; same size
  b.art = art
  if b.shown { paint(b) }
}

proc move(b: Big, level: map, to: Cell) {    // step or jump to `to`, in one commit group
  vacate(b, level, to)
  settle(b, to)
}

proc vacate(b: Big, level: map, to: Cell) {  // first half of a move: mend the cells it will leave
  if b.shown { mend(level, b.cell, b.wide, b.tall, to) }
}

proc settle(b: Big, to: Cell) {              // second half: stand on `to` and draw there
  b.cell = to
  b.pos = (cell_px(to.x), cell_px(to.y))
  if b.shown { paint(b) }
}

proc paint(b: Big) {                         // the picture, at its cell's tiles (two tiles to a cell)
  blit(b.art, (b.cell.x as u8) << 1, (b.cell.y as u8) << 1)
}
```

```ldh
// ---- over ticks: for a picture too big for one tick's writes ------------------------

task stride(who: Big?, level: map, to: Cell) {    // a move in two ticks: leave, then arrive
  if let b = who { vacate(b, level, to) }
  yield
  if let b = who { settle(b, to) }
}

task vanish(who: Big?, level: map) {         // take it off the background a row a tick, top first
  var row: i8 = 0
  loop {
    if let b = who {
      if !b.shown || row >= (b.tall as i8) {
        b.shown = false
        return
      }
      mend(level, Cell(x: b.cell.x, y: b.cell.y + row), b.wide, 1, Cell(x: NOWHERE, y: NOWHERE))
      row += 1
    } else {
      return
    }
    yield
  }
}

proc mend(level: map, at: Cell, wide: u8, tall: u8, keep: Cell) {
  var y = at.y                               // redraw each cell of the box at `at` that the
  repeat tall {                              // same-sized box at `keep` does not cover
    var x = at.x
    repeat wide {
      if !inside(Cell(x: x, y: y), keep, wide, tall) {
        repaint(level, x as i16, y as i16)
      }
      x += 1
    }
    y += 1
  }
}
```

```ldh
// ---- queries ---------------------------------------------------------------------

fn covers(b: Big, c: Cell) -> bool { return inside(c, b.cell, b.wide, b.tall) }

fn part(b: Big, c: Cell) -> u8 {             // which of its cells `c` is, row by row from 0
  let dx = ((c.x as i16) - (b.cell.x as i16)) as u8
  let dy = ((c.y as i16) - (b.cell.y as i16)) as u8
  return dy * b.wide + dx
}

fn fits(b: Big, level: map, to: Cell) -> bool {   // no solid map cell under the box at `to`
  for dy in 0..b.tall {
    for dx in 0..b.wide {
      if props_at(level, (to.x as i16) + (dx as i16), (to.y as i16) + (dy as i16)).solid { return false }
    }
  }
  return true
}

fn inside(c: Cell, at: Cell, wide: u8, tall: u8) -> bool {
  let dx = (c.x as i16) - (at.x as i16)
  let dy = (c.y as i16) - (at.y as i16)
  return dx >= 0 && dx < (wide as i16) && dy >= 0 && dy < (tall as i16)
}

fn cell_px(n: i8) -> px { return ((n as i16) << CELL_SHIFT) as px }
```

**How the pieces are used.**

- *Appear.* Spawn the actor and call `show`. In a scene's first tick that write is behind the implicit cut and costs no budget.
- *Move.* `move` for a picture that fits one tick; `await stride(…)` for one that does not (the table below says which). `fits` asks whether the map is clear under the new box; whether an actor stands there is the author's test, as in the example.
- *Block and be struck.* The map under the picture is unchanged, so `props_at` there still says "floor". Anything that moves on the grid asks `covers(boss, cell)` before stepping, and a hit lands when it is true. `part` says which of the boss's cells was struck, so a weak spot is one comparison (`part(Ogre, to) == 4` is the middle of a 3 × 3).
- *Change pose.* `pose`.
- *Die.* `await vanish(…)` takes it off a row a tick, or `hide` in one tick for a small one; then `kill`.

### Typing notes

- *The protocol.* `Big` names five fields; `wide` and `tall` are `let`, so the module reads them and cannot write them (03 ▸ Protocols). `art: picture` is an asset handle in a field (03 ▸ Asset handles). Every protocol includes the root `Actor`'s fields (rulings ▸ Twelfth round 13), so `settle` may write `b.pos`.
- *An actor with no sprite.* The example's `actor Ogre: Big 48x48 { … }` has no `sprite` clause. The grammar allows that [V `crates/ldh-syntax/src/parser/items.rs` ▸ `actor`: the clause is optional], and no part says what it means. This part reads it as: the actor draws no objects, and its declared size still gives its hitbox (▸ Gaps, RG-4). Until that is stated, any sprite with `visible = false` does the same. (**Revision 1559:** stated, 03 ▸ Protocols, Revision 1553.)
- *Cells and pixels.* `Cell` is `i8` by `std.grid`. `(b.cell.x as u8) << 1` narrows a cell to `u8`, interpreter-checked, and doubles it into tiles; a big sprite's cells are on the map, so they are 0 to 127 and the shift cannot wrap for a map up to 127 cells. `cell_px` widens to `i16`, shifts (at most 127 × 16 = 2,032) and converts exactly to `px`. `b.cell.y + row` is `i8 + i8`, which stays `i8`.
- *`part`.* Its two differences are `i16`, narrowed with a checked `as u8`: a cell outside the box stops the interpreter, so `covers` first is the precondition. `dy * b.wide + dx` stays `u8` (04 §6) and is at most 15 × 16 + 15 = 255 for a box up to 16 cells a side, so it cannot overflow (the closing `as u8` the checker's old rows needed, since they widened the product to `u16`, went with leaf `cl5jx3`). (**Revision 29 (2026-11-11, rulings ▸ Fifty-second round 1, question 384, leaf `ajGZFM`):** this said "`dy * b.wide` is `u8 × u8`, a `u16`"; the line is unchanged. The quote of `fixtures/parse/s4/raster.ldh:38` under the band rules now reads `WAVE[(line +% t) & 31]`, as that line does: a `u8` frame count past 255 would stop the interpreter under a plain `+`.)
- *Callables and effects.* `blit` and `settile` are proc-level writes, so everything that draws is a `proc` or a `task` and each call is a statement. `covers`, `part`, `fits` and `inside` only read. `tile_at(…)` is a `fn` and stands as an argument.
- *Exclusivity.* `mend(level, b.cell, b.wide, b.tall, to)` passes three of the actor's fields by value to a callee that writes map cells and no actor field, so nothing it is passed can change under it (03 ▸ Parameters). `settle(b, to)` writes `b.cell`, so a caller must not pass `b.cell` itself as `to`; a computed cell or a local names no such place. The example passes `down`, a local.
- *Across a wait.* The example's `Ogre` is killed, so a task may not hold a `Big` across a wait (D-REF-ACROSS-WAIT). `stride` and `vanish` take `who: Big?` and narrow it again after each wait, as `grid.slide` does with its shoved crate; a boss killed mid-move is `none` and nothing is written through it.
- *A task's arguments.* `stride` reads `to` after its `yield`, and `vanish` reads `level`. A task copies its by-value arguments at the call, so that a `to` computed from something another trail then changes is still the cell that was asked for ([open question 66](11-open-questions.md), ruled in rulings ▸ Thirty-third round 3; 03 ▸ Callables ▸ Parameters).
- *Loops.* `repeat tall`, `repeat wide` and `for … in 0..b.tall` are bounded by construction. `vanish`'s `loop` yields on its only path back to the head.
- *`tile_at`'s tileset.* `tile_at(level, …)` is typed at the call from the maps the handle can hold, which must share one tileset (03 ▸ Asset handles, D-TILE-AT-TILESETS). So one program's big sprites all stand on maps of one tileset; a hub with another tileset is fine as long as no big sprite is drawn there. (**Corrected 2026-11-13, rulings ▸ Sixty-seventh round 9:** `tile_at` is typed by its handle's type, `T.Map`, not by the maps the handle can hold; in a program of several tilesets a bare `map` reaching `tile_at` is D-TILE-AT-TILESETS, and a big sprite's probe takes a `T.Map` of the tileset its maps share, so the conclusion holds.) **[Revision 1704, above: `mend` uses `repaint`, which names no kind, so a big sprite's maps need no one tileset; `fits` does not read a tile kind either, only `props_at`.]**
- *Preconditions, not checked:* the map is `cell 16`; the picture is `wide` × 16 by `tall` × 16 pixels; the actor's `pos` and `cell` agree when it is spawned (`pos` is the cell times 16), as `std.grid` asks of its own actors; the box is on the map; the map is not streamed (the streamer would redraw a column from the map and cut the picture; ▸ Gaps, RG-6); and the game calls `hide` or `vanish` before it kills a shown big sprite, or its picture stays on the background.

**Bit-determinism.** Integers only. The writes are `blit` and `settile`, whose queue items come from the shared shaping function (04 §7), so both executors queue the same entries on the same ticks.

### Cost, and what fits the write budget

**The write budget is the limit that matters.** Charges [I: `blit` is one entry per tile row, so a picture c tiles wide and r tall is r × (c + 5); a `settile` on a `cell 16` map is taken as two entries of two bytes, 2 × (2 + 5) = 14, which the shaping function has yet to confirm; the group header is H = 8; B = 170]:

| picture | `show` or `pose` | `move` by one cell | the same, split by `stride` | `hide` | on a tick a `cell 16` animation steps (+69) |
|---|---|---|---|---|---|
| 32×32, 2 × 2 cells | 36 + 8 = 44 | 36 + 28 + 8 = 72 | 36, then 44 | 56 + 8 = 64 | everything fits: `move` is 141 |
| 48×48, 3 × 3 cells | 66 + 8 = 74 | 66 + 42 + 8 = 116 | 50, then 74 | 126 + 8 = 134 | `move` is 185 and `hide` 203, both over: use `stride` (119, then 143) and `vanish` (50 + 69 = 119 a tick) |
| 64×64, 4 × 4 cells | 104 + 8 = 112 | 104 + 56 + 8 = 168 | 64, then 112 | 224 + 8 = 232, over | `show` alone is 181, over: a picture this big cannot share a scene with a `cell 16` animation |

So in a scene with torches the largest big sprite is 3 × 3 cells [I: the picture's blit must fit 170 − 8 − 69 = 93; 6 rows × 11 = 66 fits, 7 × 12 = 84 fits but is not a whole number of cells, 8 × 13 = 104 does not]. A group over B is an error, not a tear, unless the author opts in with `allow tear` (04 §7). The checker catches it at compile time when the sizes are constants and the interpreter catches it at run time otherwise, on the tick a move happens to meet a step.

**In the tick** [I: composed from 05's estimates, not measured; ±40%]:

| piece | cost | from |
|---|---|---|
| `paint`, 48×48 | ≈ 600 M | six appends at ≈ 40 M plus 6 M a byte [V 05 ▸ Tile animation's append figures], and the row arithmetic |
| `mend`, a cell kept | ≈ 110 M | `inside` and the loop |
| `mend`, a cell redrawn | ≈ 450 M | the same, a `tile_at` at `props_at`'s ≈ 175 M [V 05 ▸ PG-1], and a `settile` of two appends |
| `move`, 3 × 3, one cell | ≈ 2,600 M, 15% of a frame | six cells kept, three redrawn, one `paint` |
| `covers` | ≈ 100 M | |
| `fits`, 3 × 3 | ≈ 2,200 M | nine map reads at ≈ 245 M [V 05 ▸ `std.grid` ▸ Cost: `blocked`] |

All of it runs only on a tick the boss acts.

**Video memory.** A 48×48 picture is 36 tiles before the converter folds identical ones; three poses are up to 108 of the background's 256 [V 09 ▸ Budgets]. `ldh budget --vram` already counts a scene's pictures.

### How the oracle sees it

- **Its state is compared.** `cell`, `art`, `shown`, `pos` and the author's own fields are actor fields, in every tick's record (06 ▸ Trace).
- **Its writes are compared by size.** The trace's `display` holds each lane's backlog in charged bytes after the tick's drain (04 §11), so a blit of the wrong size or on the wrong tick diverges there.
- **Its pixels are seen by `screen` tests** and by `ldh run --shot`, on both sides. The map cells under it are not in the trace's `maps`, rightly: the map did not change.
- **A test asks the module**: `expect bigsprite.covers(Ogre, Cell(x: 5, y: 3))`.

### Other ways to build a boss, and why not here

| way | what it gives | why it is not the module |
|---|---|---|
| tile kinds of the map's own tileset, placed with `settile` | the boss is solid through `tileprops`, with no `covers` test | a tile kind's type is its tileset's (03 ▸ Asset handles), so a `std` module cannot name the author's kinds; nine names a pose; and the map must remember what was underneath |
| the window | moves a pixel at a time, over the background | the window is opaque from its corner to the screen's right and bottom edges, and it is the HUD's and the message box's |
| a scroll band: the boss drawn in its own rows of the map, moved by `raster NAME scroll.x` over those lines | smooth movement at no write cost, two LYC entries, ≈ 228 M a frame [I: 2 × the 114 M busy-wait, 06 ▸ Interrupts] | everything else in those rows moves with it, so it needs an arena with a blank strip; it is expressible today and needs W2 beside a wipe. A fine choice for an action game's boss room, and it needs no module |
| sprites | free movement | 48×48 is 18 objects, 6 on a line of the 10 [I: six 8-px columns, three 16-px rows]; nearly half the table for one creature |

## What the roguelike's kernel can rely on

The handover to the example agent. One line each: what carries the feature today, and where it stops. "Stops" marks something the kernel must work around or that waits on a question below.

| feature | carried by | where it stops |
|---|---|---|
| smooth room scrolling | `camera` is a writable `v2`, clamped to the map; a map up to 32 × 32 tiles is held whole and scrolls with no writes at all [V 04 §7 ▸ Camera; 05 ▸ Camera and streaming: streaming is for maps "wider or taller than 32"] | a `cell 16` floor is at most 16 × 16 cells, 256 × 256 px, before streaming starts, and a larger one is streamed from its shadow (question 80 sentence 4: the streamer draws a `ram` map from its shadow, 04 §7 ▸ What a map write does, built by Revision 1721; the shadow is limited by WRAM, 3,328 bytes today, 64 × 52 cells). (**Revision 1559 / 1721:** this read "a generated floor larger than that is not specified … Recommend the example keeps floors to 16 × 16 cells"; ruled by Revision 1559 and built by Revision 1721) | (**Correction, rv267 F3:** 64x52 builds, but it is not a fixed limit: the bound depends on the program's other WRAM state, 128x27 (3,456 bytes) also builds, and 64x53 is refused cleanly.)
| a room-to-room slide | a loop on `camera` inside `suspend others`, `repeat 40 { camera.x += 4; yield }` | nothing |
| fog of war, revealing cells | `settile` on the scene's `ram` map, one cell at a time, through the write queue [V 04 §7 ▸ Logic-readable maps] | **11 cells a tick, or 6 in a scene with a `cell 16` animation** [I: (170 − 8) ÷ 14; (170 − 8 − 69) ÷ 14, with a cell at 14, ▸ The big boss ▸ Cost]. More in one tick is a run-time error unless `allow tear`. A kernel that lights a whole room at once must spread it over ticks (a `ring<Cell, N>` of cells waiting) |
| what is under the fog | the kernel's own array, `var floor: u8[256]`, with `crypt[k]` turning a number into a tile kind [V 03 ▸ Asset handles: a tileset is an array of its kinds] | the `ram` map's shadow holds what is *shown*, so it cannot also hold the truth; `tile_at` and `props_at` on the scene's map read fog as fog. Keep the truth in the array and ask it. Do not rely on `settile` to a second map the scene does not show: no part says whether that queues a write (question 80). (**Revision 1559:** ruled since, sentence 3: it changes that map's shadow and queues nothing, so a second `ram` map may hold the truth) |
| a generated floor, drawn at scene start | a `ram` map's shadow is reloaded from its data at every scene start, and the first tick's writes go straight to video memory with no budget [V 04 §7 ▸ A scene resets itself, ▸ Scene start]; that tick is exempt from the cycle budget [V 06 ▸ Budgets]. So: declare the map as solid rock, and carve it with `settile` in the scene's first tick, before the first wait | all of it must be in that first tick; a `while` there needs `max N` (04 §4). The display is off for as long as it takes, about 2 frames per 256 `settile`s and more for the generator [I: 256 × ≈ 150 M ÷ 17,556], which a shut veil hides. Legend spawns cannot place generated monsters; use `spawn` statements, which go live on the next tick |
| the same floor again from a seed | `rng NAME seeded N` gives a named stream [V 04 §6] | **the seed is a literal in the declaration; nothing sets a stream at run time** [V `crates/ldh-syntax/src/parser/items.rs` ▸ the `rng` item; no part has a reseed]. So a saved game cannot bring a floor back, and every power-on plays the same run. Question 81 proposes `NAME.reseed(n)`. Until it is ruled, the kernel can carry its own generator: a 16-bit xorshift is three lines of shifts and `^` on a `saved` `u16`. (**Revision 1559:** ruled since, 04 §6 ▸ `rand` streams; not built, so the kernel's own generator is the way until it is) |
| a seed that differs per play | `ticks` is readable (04 §1): `(ticks as! u16) \| 1` at the title screen's first press | needs the same `reseed`, or the kernel's own generator |
| branching dialog | `await say "…"`, `let c = await dialog "…" choice ["YES", "NO"]`, and `match c { .Pick(i) => …, .Back => … }`; a scene declares `messages rows 4 at row 14` [V 04 §9; `crates/ldh-syntax/src/parser/stmts.rs` ▸ `wait_expr`; `fixtures/parse/s4/topdown.ldh:155–171`] | branching is ordinary `if` and `match` in a task. A conversation as data is a `table` with `text` columns; a stored template's holes must be variables or fields (03 ▸ Templates) |
| inventory and key items | records, fixed arrays and typed indexes; `var bag: Item[8] saved`; item kinds as a `table`; the screen is `menu` with `disabled` [V 03 ▸ Arrays; 04 §9; `fixtures/parse/s4/rpg.ldh:64`] | no dynamic lists; a full bag is the kernel's rule |
| story flags | `var met_smith: bool = false saved`, or bits in a `u16` with `&` and `\|` [V 04 §6 ▸ Bitwise] | a `bool` is a byte; pack them if there are many |
| save | `save(slot)`, `restore(slot) -> bool`, `has_save(slot)` over every `var … saved`; `game { sram: 8192 }` [V 05 ▸ Save/SRAM; 04 §8; `fixtures/parse/s4/rpg.ldh:551–556`] | only `var`s are saved. Scene fields, actors, a `ram` map and a stream's state are not, so the kernel saves the depth, the seed, the hero's cell and health, the bag, the flags and the seen-cells bits (32 bytes for 256 cells), and rebuilds the floor from the seed |
| a hub scene and floor scenes | a `scene` per place, each with its `map`; `var`s cross a `goto`, scene fields reset; `goto Floor` from `Floor` restarts it for the next depth [V 04 §3 ▸ Lifecycle, §7 ▸ A scene declares its map] | a scene shows one map, fixed at its start. `animtiles` runs only in scenes whose map's tileset holds its base (04 §7), so a hub with its own tileset has its own declarations |
| moving on the grid | `std.grid`: `push`, `slide`, `at`, `ahead`, the `Gridded`, `Pushable` and `Blocking` protocols [V 05 ▸ `std.grid`] | **a `Blocking` kind cannot be passed to `push` as the mover** (05 ▸ `std.grid` ▸ Typing notes; backlog, 2026-11-08). Monsters that block the hero and also walk must move by the kernel's own code. `push` needs a `cell 16` map with solid edge rows (D-GRID-CELL-SIZE, D-GRID-MAP-OPEN); the check reads the map's declared data, so the generator must keep the border solid itself |
| monsters | pools of actors; `for m in monsters`; `Kind?` for a reference held across a wait, since monsters are killed (03 ▸ Actor references) | a pool's capacity is fixed |
| a turn loop | `wait press`, handlers, `suspend others`, and `await` on each actor's move | nothing; it is the kernel's design |
| field of view | `fn`s and `proc`s over the kernel's array; `while … max N` for bounded scans (04 §4) | no recursion (01 ▸ What is deliberately absent): shadow casting is written as loops |
| wipes between floors | this part ▸ Wipes | question 79, ruled; the scene setting `raster NAME` is built (02 Revision 28); the ROM does not yet build a `show` band |
| torches and water | `animtiles`, as it stands | nothing |
| the boss | this part ▸ The big boss | question 80's sentences, ruled and stated (04 §7 ▸ What a map write does) |

## Where it lands

When the questions are ruled, each part gains the following. Where the words matter they are given.

> **Applied 2026-11-22 (leaf `ETnBkt`; rulings ▸ Thirty-fourth round 2 and 3, Thirty-fifth round 2 and 3).** 01 Revision 1551 (▸ Raster bands: the `show` example, as prose with `wipes.SHUTTER`, since a fenced block would need the module); 02 Revision 1552 (`show` in the target set; the grammar is unchanged, as the row says); 03 Revision 1553 (▸ Callables: `reseed` and `show_at`; ▸ Protocols: RG-4's sentence, on this part's stated reason); 04 Revision 1554 (§6 ▸ `rand` streams: `reseed`; §7 ▸ The `show` target, with both conditions as ruled, W3 among them; §7 ▸ What a map write does, the four sentences; §8, sentence 2 at `blit`); 05 Revisions 1555 (▸ Raster bands: the LCDC mechanism, which the refusal beside a `double` map implies; ▸ Kernels; a tenth coverage row); 06 Revision 1556 (▸ Interrupts, the idle case); 07 Revision 1557 (`show_at`); 08 Revision 1558 (notes on D-RASTER-TARGET and D-TEST-ONLY); 11, questions 79 to 81 marked applied; the backlog's five entries, dated 2026-11-10. Not applied: no new code (the ruling names none for `show` beside a `double` map, so the refusal's code waits on Ben); `crates/ldh-check` (this leaf is design work; ▸ the `crates/ldh-check` row is proposed as a leaf); and the help recipes, which come with the modules. Already in the code before this revision: `show` in both checkers' target sets with a `bool` value, the interpreter's line values and blanked lines, `show_at` counted test-only by ldh-check, and sentences 1 to 3 in both executors.

| part | gains |
|---|---|
| 01 ▸ Raster bands | one example line under the road band: `raster curtain show { lines 0..144: SHUTTER[line >> 3] >= veil }`, with "a `show` band blanks the lines whose value is false" |
| 02 and `scripts/ldh.lark` | nothing: a band's target is already a path, and `raster NAME` as a scene setting is leaf `MtMvWz`'s |
| 03 ▸ Callables | `NAME.reseed(n)` and `show_at(line)` among the built-ins, the first a proc-level effect, the second test-only |
| 03 ▸ Protocols, beside the root `Actor` | "An actor declared with no `sprite` clause draws no objects. Its declared size still gives its hitbox, and it is otherwise an actor like any other." |
| 04 §6 ▸ `rand` streams | "`bag.reseed(n)` sets a named stream's state to `n`, a `u16`. It is a proc-level effect, like `rand`. A seed is never 0: `reseed(0)` stops the interpreter, as a division by zero does, and on the ROM leaves the stream at 0." |
| 04 §7 ▸ Raster bands | "edition 1's targets are `scroll.x`, `scroll.y` and `show`. A `show` band's expression is a `bool`: a line whose value is false shows the blank color, the one a `cut` shows, and no background, fixed layer or sprite; a line no clause names is shown. An index may shift or mask `line` (`T[line >> 3]`)." And, if W3 is accepted: "A `show` band costs nothing on a frame in which every line is shown." |
| 04 §7 ▸ Logic-readable maps and §8 | question 80's four sentences, as worded there |
| 05 ▸ The runtime services ▸ Raster bands | the `show` target's `dmg` mechanism, once the raster service has chosen it (▸ What the wipe asks of the raster service) |
| 05 ▸ Kernels | two lines in the list of modules: **wipes** ("pattern tables for `show` bands; [05-kernel-rogue.md](05-kernel-rogue.md)") and **bigsprite** ("an actor whose picture is background tiles: `show`, `move`, `stride`, `pose`, `hide`, `vanish`, `covers`"); and a tenth row in the coverage table for the roguelike |
| 06 ▸ Interrupts, Budgets | the `show` band's per-line cost and its idle case; `ldh budget` prints a `show` band like any per-line band |
| 07 | `show_at` beside `scroll_x_at` in the test observables; a wipe recipe under the `raster` help topic and a big-sprite recipe under `drawing` |
| 08 | D-RASTER-TARGET's message lists `show`; a `show` band in a scene whose map is `double` is refused, by a new code or D-RASTER-TARGET's, if the LCDC mechanism is chosen |
| 11 | questions 79–81 |
| `crates/ldh-check` | `show` in the raster target set, with a `bool` band value; `reseed` and `show_at` as built-ins |
| `project/backlog.md` | five entries, each dated with this part: (1) a frame after the base as a source for several `animtiles` declarations; un-park: a game wants one piece of art animated at two phases or rates. (2) Skipping unchanged tiles in a `cell 16` animation step; un-park: a scene's animations crowd B. (3) `cut wipe NAME N { … }` as sugar over a `show` band; un-park: authors get the three-part pattern wrong in the examples test. (4) An iris wipe; un-park: the canvas is ruled in, or a mid-line raster effect is. (5) Big sprites on `cell 8` maps and streamed maps; un-park: a platformer or scroller wants one |

**A name to settle at integration.** [05-kernel-draw.md](05-kernel-draw.md) proposes a built-in `wipe(c, ink)` that fills a canvas. This part's module is `std.wipes`, the catalog's name. The two do not collide in the grammar, but a reader will confuse them; if question 68 is ruled in, one should change (the canvas's could be `fill_all`, or this module `std.veil`). (**Settled 2026-11-10 (rulings ▸ Thirty-fourth round 7):** the canvas's built-in is `fill`, and `std.wipes` keeps its name; applied by 05-kernel-draw.md Revision 1548.)

## Gaps these bodies hit

Each is a design question. The bodies use the recommended answer.

- **RG-1. No raster target blanks a line.** *Recommend:* `show`. Question 79. *Ruled* (rulings ▸ Thirty-fourth round 2) and applied, 04 §7 ▸ The `show` target.
- **RG-2. Four things about map writes are not said anywhere.** `mend` and `paint` depend on the first three. *Recommend:* say them. Question 80. *Ruled* (Thirty-fourth round 3, Thirty-fifth round 2) and stated, 04 §7 ▸ What a map write does.
- **RG-3. A stream cannot be seeded at run time.** *Recommend:* `reseed`. Question 81. *Ruled* (Thirty-fifth round 3) and applied, 04 §6.
- **RG-4. An actor with no `sprite` parses and has no stated meaning,** which 01 ▸ Goals 6 says cannot stand. *Recommend:* it draws nothing and keeps its hitbox (▸ Where it lands, 03). Not a numbered question: it is the only reading that makes the grammar's optional clause mean something. *Stated* on that reason, 03 ▸ Protocols, Revision 1553.
- **RG-5. A task cannot write the author's `var`,** so `std.wipes` cannot offer `await wipes.shut(&veil, 32)`, and a wipe's loop is three lines in the author's script. *Recommend:* leave it. D-INOUT-IN-TASK is right about borrows across waits, and the loop is short and shows what the wipe does.
- **RG-6. Big sprites assume `cell 16` and a map that is not streamed.** `std.grid` has the first limit too (GG-5). *Recommend:* preconditions for now; the backlog entry above.
- **RG-7. A `std` module cannot name the author's tile kinds.** A tile kind's type is its tileset's, so `settile(level, x, y, k)` with a `k` from the caller cannot be typed in a module. `mend` passes `tile_at`'s own result back, which is typed at the call, and the picture avoids kinds altogether. *Recommend:* leave it; it is why the boss is a picture.
- **RG-8. The checker cannot always see a group over B before it runs.** `move`'s size depends on fields, so a 3 × 3 `move` on an animation's step tick is found by `ldh run`, perhaps one move in eight. *Recommend:* leave the rule; the budget table above is in the module's help, and `stride` is the default in its recipe.

## Questions for Ben

Questions 79 to 81 are in [11-open-questions.md](11-open-questions.md), moved there at integration (2026-11-10); 82 and 83 are unused. They were ruled the same day and are in [11-answered-questions.md](11-answered-questions.md), applied 2026-11-22.

> **Integrator's note (2026-11-10): W1 to W6 against [05-kernel-racer.md](05-kernel-racer.md), which was written in parallel.** W1 and W2 are what the racer's question 70 proposes: one band for each target in a scene, compiled with the HUD's split into one schedule. W3 fits its schedule: a stretch whose value is the same on every line is one LYC entry and has no per-line cost, so an open veil is that case once the fill notices every line came out shown. W4, W5 and W6 are `show`'s own and are not in the racer's part; they go with question 79. The per-line cost above uses 06's estimate of 50 M-cycles; S3(c) measured 54, so the handler is 7,776 M over 144 lines, 44% of a frame, and a wipe tick about 10,700 M, 61% [I: 144 × 54; 7,776 + 2,900]. A `show` band beside a `scroll.x` band on the same lines would be the two-write case whose margin question 70 says must be measured.

## What was checked, and how

- **The LoadHigh in this part parses and checks, as far as today's tools go.** Every `ldh` block was run through both checkers on 2026-11-10, extracted from this file into scratch files (the example, `std.wipes`, and the three `std.bigsprite` blocks joined):
  - `cargo run -q -p ldh -- check FILE`: `std.wipes` and `std.bigsprite` are clean. The example reports two D-UNKNOWN-NAME, for `use std.wipes` and `use std.bigsprite`, which do not exist yet, and nothing else. An earlier draft read `Hero.cell` in the ogre without a guard and the checker caught it (D-SINGLE-KIND-UNGUARDED).
  - `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 scripts/ldh_grammar_check.py project/design/05-kernel-rogue.md`: 6 of 6 blocks parsed, the grammar conflict-free.
- **What that does not show.** The Rust checker's typing rules are partly unbuilt (leaf `Y4AjbJ`): it accepted `raster curtain show`, `bg.pal = struck`, an actor with no sprite and every call into the two unknown modules without typing them, so the typing notes above are by reading parts 03 and 04, not by the tool. The scene setting `raster curtain` does not parse (D-RESERVED-NAME) and is shown as a comment.
- **No figure here is measured.** The write-budget charges are arithmetic on 04 §7's constants and two shaping assumptions, marked. The cycle figures are composed from 05's and 06's estimates. No model of the wipe's timeline, the mend rule or the stagger was run; the stagger offsets are 04 §7's rule applied by hand.
- **Hardware facts** for the `show` mechanism are [R] and need Pan Docs read again before the raster service relies on them.
