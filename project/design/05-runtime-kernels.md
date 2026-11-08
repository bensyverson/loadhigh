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

`let hit = platformer.step(…)` is a proc call as a whole right-hand side, which is where a proc may be called ([03-types.md](03-types.md) ▸ Callables; check m2); `animate(self)` takes the actor alone, because `animate(self, body)` would hand the callee `self.body` read-only beside a writable `self` (D-EXCLUSIVITY; check m3). Pieces: `control`, `apply_gravity`, `move_x`, `move_y` (each `proc`), `step` (all four), `ride(&pos, lift)` (the scroller's lift carry, done before `step`, which makes order explicit: scroller/S:25), `squash`. `State` holds `grounded`, `was_grounded`, `coyote_left`, `buffer_left`, `hurt`. `step` reads the map through the tileset's `tileprops` (`solid`, `oneway`, `hazard`, `pickup`) and reports pickups so the author removes the coin (`settile`) and counts it. Specs F1–F8 are the kernel's tests, written as `test` blocks in the kernel's module and run by `ldh test --std`.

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
