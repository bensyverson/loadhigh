# LoadHigh: runtime and engine kernels

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Three layers, each with a different owner and a different test:

| layer | what | written in | modeled in the interpreter by | overridable? |
|---|---|---|---|---|
| **Language** | waiting, scheduling, spawn/kill, events, suspension, cuts, raster bands, text, templates, save record | the compiler | the interpreter's own scheduler over the typed AST ([06-compilation.md](06-compilation.md)) | no |
| **Hardware layer** (`std.hw`) | OAM DMA, the write-queue drain and the back-buffer flip, the VBlank/STAT/timer handlers, the link byte exchange, the SRAM copy, the math tables | hand-written RGBDS asm shipped inside `ldh`, **plus a Rust model** (the only part written twice) | the Rust model | no |
| **Runtime** (`std`) | shadow OAM build, camera streaming, HUD/window layout, font and text layout, fades, flicker, `menu`, `say`/`dialog`, audio glue, save/restore | **LoadHigh itself**, like the kernels | the same LoadHigh code, interpreted | configured by declarations; a service a spike shows too slow moves to `std.hw` with a model, per service |
| **Kernels** (`std.platformer`, `std.grid`, `std.topdown`, `std.shmup`, `std.battle`, `std.blocks`) | genre logic: physics, grid moves and undo, 8-way movement, pools and flicker, menu/battle flow, playfield commits | LoadHigh (procs and tasks over records), with `asm` for hot loops where measured | the same LoadHigh code, interpreted | yes: call the pieces instead of the whole |

> **Revision 1 (2026-11-07).** The draft wrote the whole runtime twice (asm plus a Rust model). Ruled (rulings ▸ 2, review F9): only the hardware layer is, because a Rust model exists only to stand in for asm; a service written in LoadHigh has one source that both the interpreter and the ROM run, so the oracle tests it instead of two implementations having to agree.

Why kernels and runtime services are in LoadHigh: dogfooding is the cheapest learnability test, the interpreter models them for free, and an author can read the kernel to see what a flag does. The cost is that the compiler must generate decent code for their inner loops; that is spike S7's measurement, and `asm` with a `model` is the fallback per routine.

## The services, hardware layer and `std` side by side

Each service below names what is `std.hw` (asm plus a model) and what is `std` (LoadHigh). (**Revision 2:** this section was titled "The hardware layer, by service" while holding `std` services too; check n8.)

**Sprites and OAM.** Phase 6 builds shadow OAM (160 bytes in WRAM) from every visible actor in the order of [04-semantics.md](04-semantics.md) §7: the `std` build is a loop `for a in Actor { … }` over the root protocol ([03-types.md](03-types.md) ▸ Protocols), reading the built-in fields and each kind's metasprite table through the slot's kind byte. The build is the last step of the tick, and the tick then sets **`hFrameReady`**, the one byte that publishes the frame (04 §7; check C1); **the VBlank handler runs OAM DMA only when `hFrameReady` is set**, so a lag frame (the tick still running when VBlank arrives) keeps the previous frame's objects and never copies a half-built table (review F1). The DMA routine lives in HRAM because the CPU can access only HRAM during the transfer [V review, Pan Docs ▸ OAM DMA]; it costs 160 M-cycles [V]. Objects are 8×16 hardware mode always (one mode, one layout rule; 8×8 art is padded, costing a tile).

**Background: the write queue and commit groups.** `settile`, `text`, `blit`, `anim` tile data and the camera streamer append entries `(address: u16, length: u8, bytes…)` to one queue in WRAM; each closed group begins, in each lane where it has entries, with a **group header** whose flags say whether the group is inside an `allow tear`. At the end of phase 6 the tick writes the queue's tail into `wCommitEnd`, then the register shadows, then sets `hFrameReady` last (04 §7). **The VBlank handler**, when it finds `hFrameReady` set, copies `wCommitEnd` into its own HRAM `hDrainEnd` and clears the flag, so a 16-bit boundary is never read while half-written (the main loop writes `wCommitEnd` only while the flag is clear, and the flag is one byte); it then drains entries from the head up to its limit and no further, on this and later *published* frames (the drain is tick-locked, 04 §7: a frame with nothing published drains only for a blocked append), so an unfinished tick's writes are never seen. It stops early only when the next item's charge (`length + E`, H for a group header, F for a flip) would not fit the remaining budget B, and then that item waits for the next drain; the **visible lane** drains first and the **`double` lane** gets the rest of B (04 §7). A stop that leaves a closed group with a visible entry applied and another pending is a tear, counted once per stop in `wTear`, and in `wTearUnallowed` as well when the group's header lacks the opt-in flag (04 §7, §11; by ruling the opted-in case is the only one the interpreter allows). Entries addressed to a **`double` map** go to whichever of `$9800`/`$9C00` is hidden, with a **catch-up twin** queued behind the group's *flip* entry and addressed to the other map (check C8); the handler executes the flip as a single LCDC bit-3 write after the group's last byte [V Pan Docs ▸ LCDC] and drains the twins into the newly hidden map in the following drains. An entry carries a logical tag (*hidden* or *twin*), and the drain resolves it to a physical map against the HRAM byte **`hMapSelect`**, which only the flip changes, because flips still queued ahead of an append make "hidden" at append time wrong; the per-frame register restore takes LCDC bit 3 from `hMapSelect`, never from the tick's shadow, so it cannot undo a flip (second check K3, n2). The main loop reads the queue's head, which the handler advances, with interrupts disabled for the two loads, so its free-space figure is never computed from a torn pointer (second check n3). Each lane's capacity is a compile-time constant from the drain model's worst backlog over the program's constant-size writes (in the spike's record format one full-screen `double` redraw with its twins is about 1 KB; `ldh budget --writes` reports it); an append into a full lane sets the one-shot drain request and waits, a lag frame (04 §7). (**Revision 3, 2026-11-07:** the drain ran on every frame over one queue, a stop leaving any visible entry pending was a tear, and capacity was the worst static tick doubled, 256 B by default; [recommendation](../2026-11-07-rec-double-flip.md), agreed by an independent breaker, applied under rulings ▸ Eleventh round 4, pending Ben's read.)

**Cuts and the LCD.** The VBlank handler tests `wCutPending` **first**: when it is set the handler turns the LCD off at once (legal only inside VBlank [V ▸ LCDC]; at the handler's entry it is ~10 M-cycles into VBlank, not at its end; check m7), skips DMA and the drain (the body writes VRAM and OAM directly), and still runs the audio tick before returning. The main loop then **flushes the last published frame** (second check K1): if `hFrameReady` is set it applies that frame as the handler would (shadow OAM copied directly, register shadows written) and drains the whole queue up to the boundary straight to VRAM, unbudgeted, then clears the flag, so the cutting tick's queued writes land *before* the body and never on top of it. Only then does it run the cut body, or the new scene's first tick (04 §7); after a first tick run with the LCD off it flushes that tick's publication the same way, re-enables the LCD, and `halt`s for the next VBlank. While the LCD is off the **timer interrupt** paces the audio driver (TAC: 4,096 Hz, **TMA = 188**, so a tick every 68 counts = 60.24 Hz [I: 4,096 ÷ 68], 0.85% fast; **Revision 2:** was TMA = 192, 64 Hz, 7.15% fast, check C6) and nothing else runs; `ticks` does not advance between ticks (04 §7; a scene's first tick, run with the LCD off, is a tick and advances it; second check x3).

**Interrupts.** The plan, the IME discipline and the bank-switch protocol are in [06-compilation.md](06-compilation.md) ▸ Interrupts. In short: VBlank handles a pending cut, then DMA, the register shadows, the drain and the flip, then **enables interrupts before the audio tick** so an early LYC split can preempt it; input is read by the tick, not the handler (04 §3); STAT is one table-driven handler; the timer runs only during cuts; serial and joypad are off in edition 1.

**Camera and streaming.** For maps wider or taller than 32 cells, the runtime keeps the hardware map as a 32×32 ring and writes each newly revealed column or row from the map's ROM data, patched by the map's edit log (`map … edits N`: a per-map table of `(cell, tile)` edits; D-MAP-EDITS-OVERFLOW at run time in the interpreter, reported, never silent). That is how coins stay collected (specs X3) without a RAM copy of a 128×17 map. Cost per column: 18–32 bytes, inside B. (Streaming is outside edition 1's three games; the mechanism stays specified for the scroller's expressibility.)

**Maps and their storage** (04 §7): `ram` (a WRAM shadow, width × height bytes, for playfields; Sokoban's levels are 80 bytes each and only the current one is resident), `edits N` (ROM plus a log, for streamed maps), neither (ROM-only). The grid kernel reads cells from the shadow, never from VRAM.

**Spawn points in maps.** A legend entry `'w': spawn Walker` in a map larger than the screen creates a spawn table with one state byte per point: *armed*, *live*, *spent*. The streamer arms a point when its column enters the activation band (2 tiles past the screen's right edge, specs X4) and spawns it; the runtime despawns an actor that falls 4 tiles behind the left edge and returns its point to *armed*; a `kill` by game code marks the point *spent*, so a squashed walker never respawns and a distance-removed one does (X4). That despawn is a kill without a `kill` statement, so a map-spawned kind counts as killable for D-REF-ACROSS-WAIT ([03-types.md](03-types.md) ▸ Actor references; check m6). In a one-screen map every point spawns at scene start. The table's bytes are counted in `budget --wram` (review F14).

**Save/SRAM.** The `saved` record is laid out by the compiler, prefixed by a magic, an edition number and a 16-bit checksum; the copy in and out of SRAM is `std.hw`; `save`, `restore`, `has_save` are `std` procs over it. `game { sram: 8k }` picks the cartridge type. Slot count is a game constant.

**Link.** Outside edition 1 (ruled); the sketch in 04 §10 and the backlog entry.

**Math tables.** `SIN`, `ATAN`, `rand` as defined in 04 §6, emitted from `ldh-tables`; `sqrt` is absent (nothing in the corpus used it; backlog).

**Hardware access.** `reg.scx` etc. are `u8` lvalues; writing one outside a raster band or `asm` is W-RAW-REGISTER ("the raster schedule may overwrite this; declare a band").

## The runtime services written in LoadHigh

**HUD and window.** `hud top N` / `hud bottom N` declared on a scene reserve N rows. Both use the hardware window: bottom is the window at WY = 144 − 8N; **top is the window at WY = 0, WX = 7, hidden from line 8N by an LYC entry at line 8N − 1 whose write lands in that line's HBlank** (ruled, rulings ▸ Third round 2; check C4): the STAT handler fires at the start of line 8N − 1, busy-waits on STAT's mode bits for mode 0, then writes WX = 167 (any value ≥ 167 hides the window without touching LCDC, which Pan Docs ▸ Window recommends over clearing the window bit mid-frame [V, as quoted in the check]) and LCDC with OBJ on (sprites are disabled above the split so they don't draw over the HUD; LCDC bit 1 may be toggled mid-frame [V ▸ LCDC]). Both values are loaded into registers before the wait, the LCDC one as `rLCDC | OBJ` read from the register so that a `double` scene's map bit survives the split (second check K3), so the two stores take 9 M-cycles after mode 0 is seen [I: `ld a,c` 1 + `ldh` 3 + `ld a,b` 1 + `ldh` 3, plus up to 8 for the poll's granularity]; with objects off above the split and the window on, line 8N − 1's mode 3 is at most 172 + 7 + 6 = 185 dots, so its HBlank is at least 456 − 80 − 185 = 191 dots ≈ 48 M-cycles [I from Pan Docs ▸ Rendering's figures], and the writes land with room to spare. The busy-wait costs the tick at most one line, ≈ 114 M-cycles, charged by `ldh budget`; a chained mode-0 interrupt would avoid it but needs a STAT rewrite, which on DMG raises a spurious STAT interrupt [V Pan Docs ▸ STAT, as cited in the check], so edition 1 busy-waits. The VBlank handler restores WX = 7, the LCDC shadow (window on, OBJ off) and LYC = 8N − 1 every frame from the register shadows (04 §7). **The window's line counter advances only on lines where the window is drawn** [V review, Pan Docs ▸ Window], and a window hidden by WX is not drawn, so when a top HUD and a message box share a frame, the box's rows are laid out in the window map *after* the HUD's N rows, and the compiler places them; an author never sees the counter. `messages rows R at row Y` declares the box; `say` and `dialog` draw into it. A second window segment (04 §7) is an LYC entry at line 8r − 1 whose HBlank write sets WX back to 7. The split schedule is built by the compiler from the scene's HUD, window and `raster` declarations together.
> **Revision 2 (2026-11-07).** Revision 1 fired the split at line 8N and cleared LCDC's window bit from the table-driven handler, whose write lands 28–33 M-cycles after the request against the 20 M-cycle mode 2 of that line, so the window would have ended mid-line (check C4). Ruled and corrected above.

**Raster bands.** One STAT handler driven by a per-scene schedule: for a band that is constant per frame, one LYC entry; for a band that varies per line (`road[line]`), a 144-byte table in WRAM double-buffered and filled in phase 6 by a LoadHigh `std` proc (the fill is a table copy or a `sin` lookup per line, never open arithmetic: D-BAND-NOT-TABLE), with the handler doing one `ld a,[hl+]; ldh [rSCX],a` per line. The write must land in mode 0 or the following mode 2 (SCX is latched at the start of mode 3 [V raster/S:31, citing Pan Docs ▸ Scrolling]); the handler's worst case against the shortest mode 0 (87 dots ≈ 22 M-cycles [V Pan Docs ▸ Rendering]) is spike S3(c)'s measurement, and its per-line cost is charged to the tick budget ([06-compilation.md](06-compilation.md) ▸ Budgets).

**Text and font.** A built-in 8×8 font (ASCII 32–126 plus `♥ ● ▼ ▶`), replaceable by `font name from "file.png"`. `text` queues tile writes; `center(t, row)`; `clear(layer)`; `say` word-wraps into the declared message box and waits for A with the ▼ glyph; `dialog pages choice […]` as in the bake-off's common runtime. Typing speed is a game-level constant.

**Menus.** `menu` is a `std` task (04 §9): cursor glyph, wrap, axis, disabled indexes, `targets`, start index. Its cursor state is in the caller's frame.

**Fades and flicker.** `fade in|out N` steps the palette *shadows* four times over N ticks, and each step is applied at that tick's VBlank with the rest of the frame (04 §7); `cut fade N` uses the same proc. `shmup.flicker()` walks `Actor` ([03-types.md](03-types.md) ▸ Protocols) and rotates the OAM start index when the interpreter's per-line count (or the static estimate) exceeds 10; it takes no pool list.

**Audio glue.** `play sfx` and `music song` call hUGEDriver's `hUGE_dosound` once per frame from the VBlank handler (after `ei`, 06 ▸ Interrupts), and sfx through its routine channel; the driver is vendored by gbcli's `new` template (gbcli's asset research ▸ (b)). The interpreter models audio as *events* (which sfx or song started at which tick), compared by the oracle as events, not samples; sound output is gbcli's job (`run --audio-log`). Edition 1's three games use sfx only; the song path is exercised by the std tests.

## Kernels

A kernel is a module of records (configuration), procs (per-tick steps) and tasks (multi-tick flows). The author configures with a `const` record and calls steps from their own `every frame`; overriding means calling the parts. Nothing here is syntax. State the kernel updates is passed `inout` with `&` at the call site ([03-types.md](03-types.md) ▸ Callables), so every write is visible where it happens.

### `std.platformer` (edition 1)

```ldh
let HERO_BODY = platformer.Body(
  accel: 0.125, decel: 0.25, max_x: 1.5, gravity: 0.25, max_fall: 4,
  jump: -4, release: -1, coyote: 6, buffer: 4,
)
actor Hero 16x16 hitbox 12x15 sprite hero {
  vel: vel2 = (0, 0)
  body: platformer.State = platformer.State()
  every frame {
    platformer.control(&vel, &body, HERO_BODY)                // reads held/pressed, sets vel
    let hit = platformer.step(&self.pos, &vel, &body, HERO_BODY, level)  // moves axis by axis
    if hit.ground && !body.was_grounded { play land }
    animate(self)                                             // the author's own; reads self.body
  }
}
```

`let hit = platformer.step(…)` is a proc call as a whole right-hand side, which is where a proc may be called ([03-types.md](03-types.md) ▸ Callables; check m2); `animate(self)` takes the actor alone, because `animate(self, body)` would hand the callee `self.body` read-only beside a writable `self` (D-EXCLUSIVITY; check m3). Pieces, each callable alone: **`control`** sets the velocity (`accelerate`, `apply_gravity`, `try_jump`, in that order), and **`step`** moves by it (`move_x`, then `move_y`, then `touch`, then the ground bookkeeping), which is the spec's "velocities update first, then position moves by the new velocity" (specs ▸ 3) split at the same seam; `solid_at` is the walkers' probe; `ride(&pos, lift)` (the scroller's lift carry, done before `step`, which makes order explicit: scroller/S:25) and `squash` get bodies when the scroller un-parks. (**Corrected 2026-11-07:** this sentence said `step` ran "all four" of `control`, `apply_gravity`, `move_x` and `move_y`, which would have run `control` twice in the example above.) `State` holds `grounded`, `was_grounded`, `coyote_left`, `buffer_left`, `hurt`. `step` reads the map through the tileset's `tileprops` (`solid`, `oneway`, `hazard`, `pickup`, `exit`) and reports pickups so the author removes the coin (`settile`) and counts it. Specs F1–F8 are the kernel's tests, written as `test` blocks in the kernel's module and run by `ldh test --std`.

#### The bodies (edition 1)

Written 2026-11-07 so that S1 (D6), S2 (gap 4) and S7 run one kernel instead of each inventing one; the interpreter runs this source and the compiler lowers it, so the oracle compares one program. **The model is the spec's, literally** (specs ▸ 3): Left or Right held adds `accel` up to `max_x`; neither (or both) brakes by `decel` to 0; gravity adds `gravity` up to `max_fall` every tick, grounded or not, so a standing hero sinks 0.25 px into the floor each tick and is snapped back, which is how the ground is found; a jump *replaces* that tick's gravity with `jump` (F2's arithmetic: 4 + 3.75 + … + 0.25 = 34); releasing A while `vel.y < release` sets `vel.y = release` (F3); one-way tiles stop a hero only when falling with its feet at or above the tile's top before the move (F8); and the axes resolve separately, x first, each against the cells its leading edge enters. Hazards, pickups and the exit are found by overlap after both moves.

Counting conventions, which the spec leaves open and F4 pins: **coyote** frame *n* is the *n*th tick after the `step` that left the ground, and a press jumps on frames 1–6; **buffer**: a press is remembered on its own tick and the next 4, so it jumps on the first tick that starts grounded if it came at most 4 ticks before it (a bit-exact model of these bodies, run on the corpus map, gives F1 1.5, F2 34, F3 6.5, coyote frames 1–6 and F8 landing at y 16 [I: a scratch Python model of the bodies below, not repo tooling]).

**The one map read the kernel needs** (gap PG-1 below). Nothing in parts 3 and 4 reads a map cell, so the bodies use one built-in, recommended to sit beside `settile`:

- `props_at(m: map, cx: i16, cy: i16) -> TileProps`, a `fn`. It reads the cell's *current* tile (a `ram` map's shadow, so a `settile` earlier in the tick is seen and a collected coin is never reported twice; the ROM data for a map never written) and returns that tile's properties from its tileset's `tileprops` (09 ▸ Tile-kind properties). **A cell whose column is outside the map is `solid`** (the screen's sides are walls), **otherwise a cell whose row is outside it has no properties** (so a pit falls out).
- `TileProps` is a record the compiler declares, one `bool` per property name in the program's `tileprops` declarations, always including `solid`, `oneway`, `hazard`, `pickup` and `exit`; a tileset that does not list a name has it false on every tile. Because it is an ordinary record read with `.solid`, it needs no tile-value type, so it does not wait on S4's G-4. On the ROM it is one flag byte per tile kind in a ROM table, and `.solid` is a bit test.

```ldh
// std.platformer, edition 1. Maps are `cell 8`; positions are px, speeds fx, cells i16.
let TILE_SHIFT: u8 = 3                       // 8 px cells (PG-4)

record Body {                                // the author's tuning, a top-level `let`
  accel: fx, decel: fx, max_x: fx,           // px/f² while held, px/f² braking, px/f cap
  gravity: fx, max_fall: fx,                 // px/f², px/f terminal
  jump: fx, release: fx,                     // vel.y on a jump; the rise a release cuts to
  coyote: u8, buffer: u8,                    // ticks of ledge grace, ticks a press is kept
  box_x: u8 = 2, box_y: u8 = 1,              // the hitbox inside the sprite (PG-2)
  box_w: u8 = 12, box_h: u8 = 15,
}
record State {
  grounded: bool = false, was_grounded: bool = false,
  coyote_left: u8 = 0, buffer_left: u8 = 0, hurt: bool = false,
}
record TileCell { x: u8 = 0, y: u8 = 0 }
record Hit {                                 // what one step met; `hurt` latches in State
  ground: bool = false, exit: bool = false,
  picked: bool = false, pickup: TileCell = TileCell(),
}

// ---- control: velocities -----------------------------------------------------

proc control(inout vel: vel2, inout body: State, k: Body) {
  accelerate(&vel, k)
  apply_gravity(&vel, k)
  try_jump(&vel, &body, k)
}

proc accelerate(inout vel: vel2, k: Body) {
  if held.right && !held.left {
    vel.x += k.accel
    if vel.x > k.max_x { vel.x = k.max_x }
  } else if held.left && !held.right {
    vel.x -= k.accel
    if vel.x < -k.max_x { vel.x = -k.max_x }
  } else if vel.x > 0 {                      // neither or both: brake to a stop
    vel.x -= k.decel
    if vel.x < 0 { vel.x = 0 }
  } else if vel.x < 0 {
    vel.x += k.decel
    if vel.x > 0 { vel.x = 0 }
  }
}

proc apply_gravity(inout vel: vel2, k: Body) {
  vel.y += k.gravity
  if vel.y > k.max_fall { vel.y = k.max_fall }
}

proc try_jump(inout vel: vel2, inout body: State, k: Body) {
  let want = pressed.a || body.buffer_left > 0      // a press is kept `buffer` more ticks
  let can = body.grounded || body.coyote_left > 0   // a ledge forgives `coyote` ticks
  if pressed.a { body.buffer_left = k.buffer } else if body.buffer_left > 0 { body.buffer_left -= 1 }
  if !body.grounded && body.coyote_left > 0 { body.coyote_left -= 1 }
  if want && can {
    vel.y = k.jump                           // replaces this tick's gravity (F2)
    body.buffer_left = 0
    body.coyote_left = 0
  }
  if released.a && vel.y < k.release { vel.y = k.release }   // variable height (F3)
}
```

```ldh
// ---- step: positions, axis by axis -------------------------------------------

proc step(inout pos: v2, inout vel: vel2, inout body: State, k: Body, level: map) -> Hit {
  move_x(&pos, &vel, k, level)
  let landed = move_y(&pos, &vel, k, level)
  body.was_grounded = body.grounded
  body.grounded = landed
  if landed { body.coyote_left = k.coyote }
  var hit = touch(&body, pos, k, level)
  hit.ground = landed
  return hit
}

proc move_x(inout pos: v2, inout vel: vel2, k: Body, level: map) {
  if vel.x == 0 { return }
  pos.x += vel.x
  let r0 = cell_of(box_top(pos, k))
  let r1 = cell_of(box_bottom(pos, k))
  if vel.x > 0 {
    let edge = box_right(pos, k)
    let c = cell_of(edge)
    if col_blocks(level, c, r0, r1) {
      pos.x = ceil(pos.x) - (edge - cell_start(c) + 1)     // last pixel just left of column c
      vel.x = 0
    }
  } else {
    let edge = box_left(pos, k)
    let c = cell_of(edge)
    if col_blocks(level, c, r0, r1) {
      pos.x = floor(pos.x) + (cell_start(c + 1) - edge)    // first pixel at column c + 1
      vel.x = 0
    }
  }
}

proc move_y(inout pos: v2, inout vel: vel2, k: Body, level: map) -> bool {
  let was_bottom = box_bottom(pos, k)
  pos.y += vel.y
  let c0 = cell_of(box_left(pos, k))
  let c1 = cell_of(box_right(pos, k))
  if vel.y > 0 {
    let edge = box_bottom(pos, k)
    let r = cell_of(edge)
    let from_above = was_bottom < cell_start(r)          // feet clear of row r before the move (F8)
    if row_blocks(level, r, c0, c1, from_above) {
      pos.y = ceil(pos.y) - (edge - cell_start(r) + 1)     // feet on row r's top
      vel.y = 0
      return true
    }
  } else if vel.y < 0 {
    let edge = box_top(pos, k)
    let r = cell_of(edge)
    if row_blocks(level, r, c0, c1, false) {             // a ceiling; one-way tiles let a rise through
      pos.y = floor(pos.y) + (cell_start(r + 1) - edge)
      vel.y = 0
    }
  }
  return false
}

proc touch(inout body: State, pos: v2, k: Body, level: map) -> Hit {
  var hit = Hit()
  let c0 = cell_of(box_left(pos, k))
  let c1 = cell_of(box_right(pos, k))
  let r1 = cell_of(box_bottom(pos, k))
  var r = cell_of(box_top(pos, k))
  while r <= r1 max 3 {
    touch_row(&body, &hit, level, r, c0, c1)
    r += 1
  }
  return hit
}

proc touch_row(inout body: State, inout hit: Hit, level: map, r: i16, c0: i16, c1: i16) {
  var c = c0
  while c <= c1 max 3 {
    let p = props_at(level, c, r)
    if p.hazard { body.hurt = true }
    if p.exit { hit.exit = true }
    if p.pickup && !hit.picked {             // the first in reading order; another waits a tick
      hit.picked = true
      hit.pickup = TileCell(x: c as u8, y: r as u8)
    }
    c += 1
  }
}

// ---- queries -------------------------------------------------------------------

fn solid_at(m: map, x: px, y: px) -> bool {  // the walkers' wall and ledge probe
  return props_at(m, cell_of(x as i16), cell_of(y as i16)).solid
}

fn col_blocks(m: map, c: i16, r0: i16, r1: i16) -> bool {
  var r = r0
  while r <= r1 max 3 {
    if props_at(m, c, r).solid { return true }
    r += 1
  }
  return false
}

fn row_blocks(m: map, r: i16, c0: i16, c1: i16, ledges: bool) -> bool {
  var c = c0
  while c <= c1 max 3 {
    let p = props_at(m, c, r)
    if p.solid || (ledges && p.oneway) { return true }
    c += 1
  }
  return false
}

// The hitbox's first and last pixel on each axis: a box whose top is at y 120.25 covers pixel 136.
fn box_left(pos: v2, k: Body) -> i16 { return (pos.x as i16) + k.box_x }
fn box_right(pos: v2, k: Body) -> i16 { return (ceil(pos.x) as i16) + k.box_x + k.box_w - 1 }
fn box_top(pos: v2, k: Body) -> i16 { return (pos.y as i16) + k.box_y }
fn box_bottom(pos: v2, k: Body) -> i16 { return (ceil(pos.y) as i16) + k.box_y + k.box_h - 1 }
fn cell_of(p: i16) -> i16 { return p >> TILE_SHIFT }       // floor(p / 8), negatives too
fn cell_start(c: i16) -> i16 { return c << TILE_SHIFT }
```

**Typing notes** (parts 3 and 4 as written; each step that is not obvious):

- *Literals.* In `Body(accel: 0.125, …, max_fall: 4, jump: -4, coyote: 6, …)` each literal takes its field's type (03 ▸ Literals): `4` and `-4` are `fx`, `6` is `u8`; every spec constant is a multiple of 1/256, so none warns W-INEXACT-LITERAL. `vel.x > 0`, `vel.x = 0`: an integer literal beside an `fx` operand is `fx` (04 §6, last row).
- *`fx` stays `fx`.* `vel.x += k.accel` computes in `vel.x`'s type (04 §6 ▸ Compound assignment); `vel.x > k.max_x` compares two `fx`; `-k.max_x` is `fx`. No integer meets an `fx`, so D-MIXED-WIDTH cannot arise.
- *Positions.* `pos.x += vel.x` is `px += fx`: the right side converts exactly to `px`. Every snap is written `ceil(pos.x) - (i16 expression)` or `floor(…) + (…)`: `ceil`/`floor` return `px` with a zero fraction (04 §6 ▸ Rounding), and `px` with `i16` is `px`, so **no integer is ever converted *to* `px`**, which matters because no `as` row does that conversion.
- *Pixels and cells are `i16`.* `pos.x as i16` floors (04 §6, the `as` row) and is always in range, since a `px`'s integer part is exactly an `i16`, so the interpreter's check never fires. `i16 + u8` (`… + k.box_x`) is `i16` by the mixed-signedness row; `- 1` keeps `i16`. `cell_of` and `cell_start` keep `i16`, reading a shift as keeping its left operand's type (PG-3). `c as u8` in `touch_row` is an interpreter-checked narrowing that cannot fail: only an in-map cell has `pickup`.
- *No built-in with unstated types.* The bodies use no `min`, `max`, `clamp`, `abs` or `sign`, whose types S4 found unstated (G-8): caps are `if` and assignment.
- *Callables and effects.* `control`, `step`, `move_x`, `move_y`, `touch`, `touch_row`, `accelerate`, `apply_gravity`, `try_jump` write through `inout` and so are `proc`s; none waits, spawns, plays or calls `rand`, so D-PROC-WAITS cannot arise and the example's `play land` stays the author's. The queries only read, so they are `fn`s. `control` reads the tick's input latch (`held`, `pressed`, `released`; 04 §3 phase 1); `step` reads `level`'s cells. Every proc call is a statement or a whole right-hand side (`let landed = move_y(…)`, `var hit = touch(…)`), so D-PROC-IN-EXPRESSION cannot arise; `hit` is `var` because a field is written after the call.
- *Exclusivity.* The author's call passes three distinct fields of `self` (`&self.pos, &vel, &body`) beside a ROM `let` and a map handle, as S4 checked. Inside, each call passes distinct `inout` parameters onward (`&pos, &vel`; `&body, &hit`, the second a local), and `touch(&body, pos, …)` passes `pos` read-only beside `&body`, a different place. None of these procs reads or writes a global, scene field or actor field, so there is nothing else to overlap.
- *Loops.* Every `while` carries `max 3`: a box at most 16 px wide or tall, at any fraction, covers at most 3 cells on that axis (17 pixels span at most 3 cells of 8). No loop nests inside another in one body (PG-5), and none is a `loop`.
- *Precondition, not checked:* no axis moves more than one cell (8 px) per tick, or a thin floor can be skipped. The spec's fastest speed is 4 px a tick; a test that `set`s a larger velocity is outside the kernel's contract.

**Bit-determinism.** Every value is an integer or fixed-point type with one rounding rule per operation (04 §6), there is no division, no `rand` and no input other than the phase-1 latch, the cell scans run in a fixed order (rows top to bottom, columns left to right), and `props_at` reads the shadow as the tick has written it. So the interpreter and the ROM compute the same bits from the same state, which is what S2 compares.

**Cost per call, an estimate for S7 to test** [I: from `spikes/patterns.md`'s rows, not measured; ±40%]. `props_at` has no row: it is a runtime routine like `__spawn` (patterns ▸ 10), estimated at ~175 M-cycles a call (two 16-bit range checks, row × 20 by shifts, the shadow load, the flag-table load, and the call's argument copies). A box-edge `fn` is ~70–105 M (two address arguments, a `ceil` test, two `u8` adds), `cell_of` ~40 M (three `sra h` / `rr l` pairs plus the call), a field reached through `inout` ~14 M of addressing (rows L7 + A4) before its bytes, and an `fx` field `+=` from a ROM record field ~40 M. That gives **`control` ≈ 500–600 M** and **`step` ≈ 3,400 M standing, ≈ 4,300 M running on flat ground, ≈ 5,900 M worst case** (3 × 3 cells overlapped, both axes moving and snapping); `touch` is about 40% of `step` and `props_at` about half of all of it (8–15 calls a tick). One hero therefore costs ≈ 4,000–6,500 M of a frame's 17,556 [I: 70,224 dots ÷ 4], 23–37%. The levers, if S7 finds it too slow, in order: specialize `props_at` per constant map (`level` is a compile-time handle, so its width, base and flag table are constants, and an inlined read is ~40 M), compute the box edges once per `step` instead of once per piece, and only then `asm` with a `model`.

**Gaps these bodies hit** (each a design question; the bodies use the recommended answer):

- **PG-1. How does LoadHigh code ask what a map cell holds?** No built-in reads a map, and S4 met the same hole three times (G6 `tile_at`, G30 `solid_at`, G-4 tile values). *Recommend:* `props_at` and `TileProps` as above, beside `settile`, with the out-of-map rule stated there; `std.grid` could then drop `push`'s `props` parameter. `exit` joins 05's four standard property names because both platformers (one-screen and scroller) end a level at a door; that is a choice for Ben, not forced.
- **PG-2. Where does a hitbox smaller than its sprite sit when the author writes no `at`?** 03 and 04 do not say, and `step` receives only `pos`, so it cannot read the actor's hitbox and `Body` repeats it. *Recommend:* bottom-centered (`hitbox 12x15` in a 16×16 sprite sits at (2, 1)), which is what the corpus's F8 assumes (landing on y 32 leaves `pos.y` at 16) and what `Body`'s defaults copy; a `step` that takes the actor would remove the copy, at the cost of the 05 signature S4 typed.
- **PG-3. Does a shift keep its left operand's type, and how does an author say a signed `>>` is meant as floor division?** 04 §6's result table lists `+ - * / %` and comparisons, not `<<`/`>>`; W-SHIFT-SIGNED-DIVIDE would fire on `cell_of`, where the floor is the point (`/ 8` would put pixel −1 in cell 0). *Recommend:* state that shifts keep the left type, and let a `fn` whose body is one shift (as here) be the accepted spelling, or allow the lint to be silenced at the site.
- **PG-4. Is the platformer kernel only for 8-pixel cells?** A body cannot read a map's `cell` size, so `TILE_SHIFT` fixes it. *Recommend:* yes for edition 1 (both platformer specs use 8 px tiles), with a diagnostic when `step` or `solid_at` is passed a `cell 16` map.
- **PG-5. Does `max N` on a loop inside another loop count per entry or per call?** 03 says that in a `fn` or `proc` the count is "simply per call", which read literally bounds a nested loop's *total*. The bodies avoid the question by putting the inner loop in its own `proc` (`touch_row`). *Recommend:* say "per entry to the loop".

### `std.grid` (edition 1)

Cell maps (`map … cell 16 ram`) and two field-only protocols the kernel declares ([03-types.md](03-types.md) ▸ Protocols; ruled, check C3):

```ldh
protocol Gridded { cell: Cell }                  // anything that stands on a cell
protocol Pushable { cell: Cell }                 // a Gridded thing a mover may shove
record Cell { x: i8, y: i8 }

actor Hero: Gridded 16x16 sprite hero {
  cell: Cell = Cell(x: 1, y: 1)
  on press right {
    let moved = grid.push(self, Dir.right, level, level_props)
    if moved { await grid.slide(self, Dir.right, 8) }
  }
}
actor Crate: Gridded, Pushable 16x16 sprite crate {
  cell: Cell = Cell(x: 0, y: 0)
}
```

Signatures: `grid.at(cell) -> Gridded?` (the first live `Gridded` on a cell, walking the protocol's set), `grid.push(mover: Gridded, dir: Dir, level: map, props: tileprops) -> bool` (a `proc`: moves `mover` one cell in `dir` if the target cell is not `solid` in `props`; if a `Pushable` stands there, shoves it when *its* target is free, walking `for p in Pushable`; returns whether anything moved), `grid.slide(mover: Gridded, dir: Dir, frames: u8)` (a task: animates `pos` across one cell over N ticks; Sokoban S1–S6; the RPG's walking), `grid.face(mover: Gridded, dir: Dir)`, and `undo` via a `ring<Move, N>` the author declares. Because `push` writes `cell` on every `Pushable`, exclusivity checks the mover's kind against the protocol: a Hero that is itself `Pushable` could not be passed to `push` (D-EXCLUSIVITY names the overlap). **S7 hand-lowers `push` under both offset layouts.** **Grid rules** (the Rules notation's one win) are a `rules` table the kernel evaluates on request: `grid.apply(RULES, level, max 8)` where `RULES` is a `table` of `(pattern: text, result: text)` rows over legend characters; order is the table's order and is therefore visible in the file; the bound is required (04 §4).
> **Revision 2 (2026-11-07).** Revision 1 wrote `push(&self.cell, dir, pushable: [Kind], solid: [tiles])` and `at(Kind, cell)`, which need a kind-list parameter type part 3 does not have (check C3). Replaced by the protocols above.

### `std.topdown`, `std.shmup`, `std.battle`, `std.blocks` (expressible; built when their games un-park)

- **topdown:** 8-way or 4-way movement with `move(&pos, level, props)`, facing from `Dir`, `protocol Talkable { cell: Cell, lines: text, facing: Dir }`, `talk(npc: Talkable)` (a task that faces the NPC, suspends others, runs the dialog; the author's `OldMan: Talkable` supplies the fields), room transitions as `cut fade 16 { goto Room2 }`, `interact_target(me: Gridded, facing: Dir) -> Talkable?` (walks `Talkable` for the cell in front). Specs A1–A5, A7 (A6 is out of edition 1, ruled).
- **shmup:** `flicker()` over `Actor`, wave scripting as plain scene script, `any(Actor, …)` for "anything alive", `offscreen(a: Actor) -> bool`. Specs H1–H8. The draft's pattern tasks `spread` and `aimed` are withdrawn to the backlog (ruled, rulings ▸ Sixth round 4; S4 G40): they cannot spawn the author's bullet kind without pool-typed parameters, and an author writes `fire_aimed` with `aim` in three lines.
- **battle** and **menu:** `battle.turn_order(&order, fighters)` (insertion sort on `spd` into a caller-owned `Fighter[5]`, stable, bounded by the array size), `battle.damage(atk, def) -> u8` (the spec's formula in `i16`, clamped at 1), `std.ui.Box` presets (**Revision 2:** was `std.menu.Box`; `menu` is reserved, check n6), `say` queues. The RPG's `choose`/`act`/`round` remain author code: they *are* the game. Specs R1–R7. The review's RPG sketch is answered construct by construct in [10-risks-spikes.md](10-risks-spikes.md) ▸ S4.
- **blocks:** a `Playfield` over a `map … ram double`: `set(&field, x, y, t)`, `commit(&field)` closes the redraw group with a flip; the 4-line clear's ≈170 writes (blocks/S:191) land in the hidden buffer over two frames and flip at once (T5), and their catch-up twins bring the other buffer level over the two frames after (04 §7; check C8). Its score panel is drawn on the background beside the well, not in a `hud`: the well fills the screen's 18 rows, so a two-row window would hide the rows where pieces spawn (S4 G14). The ruling that a window may share a `double` map stands for scenes with room for it (04 §7). `bag7` RNG stream, DAS/ARR counters as a `State`. Specs T1–T5, T7; T6 is link, backlog.
- **raster:** no kernel; the `raster` construct is language. `std.bands` (not `std.raster`: `raster` is reserved; S4 G52) has `road_tables(curves) -> ROM tables` built at compile time and `sky_parallax(line, x)`.

## Coverage of the nine games (claim; games 1–3 built in edition 1, 4–9 falsified on paper by spike S4)

| game | language | runtime | kernel | asm | edition |
|---|---|---|---|---|---|
| Pong | all | sprites, text, sfx | — | — | 1 |
| Sokoban | all | HUD top, `ram` map | grid | — | 1 |
| Platformer | all | HUD top | platformer | — | 1 |
| Top-down | all | dialog, fades, window, palettes (DMG only in edition 1) | topdown, grid | — | paper |
| Shmup | all | HUD top, flicker, second window segment | shmup | — | paper |
| Scroller | all | camera streaming, edits log, spawn points, cuts, banks | platformer | — | paper |
| RPG | all | menu, say, tables, save, blit, typed indexes | battle, grid | — | paper |
| Blocks | all | `double` map sharing the window, rng streams; link (backlog) | blocks | — | paper |
| Raster | bands, ROM tables | raster schedule | — | mid-line effects only (Q3–Q4 as the probe intends) | paper |

## The asset seam, in one line

Art and audio enter as names (`sprite hero 16x16 (…)`) resolved against files under `assets/` by convention; conversion and hardware-limit checks are gbcli's (`rgbgfx`, the music crate); the handles, animations, tile-kind properties and budgets in the author's units are `ldh`'s. Details: [09-assets.md](09-assets.md).
