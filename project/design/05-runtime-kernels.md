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

## The hardware layer, by service

**Sprites and OAM.** Phase 6 builds shadow OAM (160 bytes in WRAM) from every visible actor in the order of [04-semantics.md](04-semantics.md) §7. The build starts by clearing `hOamReady` and ends by setting it; **the VBlank handler runs OAM DMA only when `hOamReady` is set**, then clears it, so a lag frame (the tick still running when VBlank arrives) keeps the previous frame's objects and never copies a half-built table (review F1). The DMA routine lives in HRAM because the CPU can access only HRAM during the transfer [V review, Pan Docs ▸ OAM DMA]; it costs 160 M-cycles [V]. Objects are 8×16 hardware mode always (one mode, one layout rule; 8×8 art is padded, costing a tile).

**Background: the write queue and commit groups.** `settile`, `text`, `blit`, `anim` tile data and the camera streamer append entries `(address: u16, length: u8, bytes…)` to one queue in WRAM. The main loop, when a tick's logic ends, writes the queue's tail into `wCommitEnd`: that is the **committed boundary**. The VBlank handler drains entries from the head up to `wCommitEnd` and no further, so an unfinished tick's writes are never seen; it stops early only when the next entry would not fit the frame's remaining budget B, and then that entry waits for the next VBlank (the `tear` case of 04 §7, counted in `wTear`; by ruling it is reached only inside an `allow tear`, or when a dynamic group slipped past the interpreter's checks). Entries addressed to a **`double` map** go to whichever of `$9800`/`$9C00` is hidden; the group that completes a redraw carries a *flip* entry, which the handler executes as a single LCDC bit-3 write after the group's last byte [V Pan Docs ▸ LCDC]. Queue capacity is a compile-time constant from the scene's worst static tick plus the streamer's column (default 256 bytes of WRAM; `ldh budget --writes` reports it).

**Cuts and the LCD.** The VBlank handler turns the LCD off when `wCutPending` is set (legal only inside VBlank [V ▸ LCDC]); the main loop then runs the cut body writing VRAM directly, re-enables the LCD, and `halt`s for the next VBlank. While the LCD is off the **timer interrupt** paces the audio driver (TAC: 4,096 Hz, TMA = 192, so a tick every 64 counts ≈ 64 Hz [I]) and nothing else runs; `ticks` is frozen (04 §7).

**Interrupts.** The plan, the IME discipline and the bank-switch protocol are in [06-compilation.md](06-compilation.md) ▸ Interrupts. In short: VBlank does DMA, the drain, the flip, input, then **enables interrupts before the audio tick** so an early LYC split can preempt it; STAT is one table-driven handler; the timer runs only during cuts; serial and joypad are off in edition 1.

**Camera and streaming.** For maps wider or taller than 32 cells, the runtime keeps the hardware map as a 32×32 ring and writes each newly revealed column or row from the map's ROM data, patched by the map's edit log (`map … edits N`: a per-map table of `(cell, tile)` edits; D-MAP-EDITS-OVERFLOW at run time in the interpreter, reported, never silent). That is how coins stay collected (specs X3) without a RAM copy of a 128×17 map. Cost per column: 18–32 bytes, inside B. (Streaming is outside edition 1's three games; the mechanism stays specified for the scroller's expressibility.)

**Maps and their storage** (04 §7): `ram` (a WRAM shadow, width × height bytes, for playfields; Sokoban's levels are 80 bytes each and only the current one is resident), `edits N` (ROM plus a log, for streamed maps), neither (ROM-only). The grid kernel reads cells from the shadow, never from VRAM.

**Spawn points in maps.** A legend entry `'w': spawn Walker` in a map larger than the screen creates a spawn table with one state byte per point: *armed*, *live*, *spent*. The streamer arms a point when its column enters the activation band (2 tiles past the screen's right edge, specs X4) and spawns it; the runtime despawns an actor that falls 4 tiles behind the left edge and returns its point to *armed*; a `kill` by game code marks the point *spent*, so a squashed walker never respawns and a distance-removed one does (X4). In a one-screen map every point spawns at scene start. The table's bytes are counted in `budget --wram` (review F14).

**Save/SRAM.** The `saved` record is laid out by the compiler, prefixed by a magic, an edition number and a 16-bit checksum; the copy in and out of SRAM is `std.hw`; `save`, `restore`, `has_save` are `std` procs over it. `game { sram: 8k }` picks the cartridge type. Slot count is a game constant.

**Link.** Outside edition 1 (ruled); the sketch in 04 §10 and the backlog entry.

**Math tables.** `SIN`, `ATAN`, `rand` as defined in 04 §6, emitted from `ldh-tables`; `sqrt` is absent (nothing in the corpus used it; backlog).

**Hardware access.** `reg.scx` etc. are `u8` lvalues; writing one outside a raster band or `asm` is W-RAW-REGISTER ("the raster schedule may overwrite this; declare a band").

## The runtime services written in LoadHigh

**HUD and window.** `hud top N` / `hud bottom N` declared on a scene reserve N rows. Both use the hardware window: bottom is the window at WY = 144 − 8N; top is the window at WY = 0 switched off by an LYC entry at line 8N that also restores OBJ (sprites are disabled above the split so they don't draw over the HUD) [I: the standard technique; the shmup and scroller agents both reached for it, calibration ▸ shmup]. **The window's line counter advances only on lines where the window is drawn** [V review, Pan Docs ▸ Window], so when a top HUD and a message box share a frame, the box's rows are laid out in the window map *after* the HUD's N rows, and the compiler places them; an author never sees the counter. `messages rows R at row Y` declares the box; `say` and `dialog` draw into it. The split schedule is built by the compiler from the scene's HUD, window and `raster` declarations together.

**Raster bands.** One STAT handler driven by a per-scene schedule: for a band that is constant per frame, one LYC entry; for a band that varies per line (`road[line]`), a 144-byte table in WRAM double-buffered and filled in phase 6 by a LoadHigh `std` proc (the fill is a table copy or a `sin` lookup per line, never open arithmetic: D-BAND-NOT-TABLE), with the handler doing one `ld a,[hl+]; ldh [rSCX],a` per line. The write must land in mode 0 or the following mode 2 (SCX is latched at the start of mode 3 [V raster/S:31, citing Pan Docs ▸ Scrolling]); the handler's worst case against the shortest mode 0 (87 dots ≈ 22 M-cycles [V Pan Docs ▸ Rendering]) is spike S3(c)'s measurement, and its per-line cost is charged to the tick budget ([06-compilation.md](06-compilation.md) ▸ Budgets).

**Text and font.** A built-in 8×8 font (ASCII 32–126 plus `♥ ● ▼ ▶`), replaceable by `font name from "file.png"`. `text` queues tile writes; `center(t, row)`; `clear(layer)`; `say` word-wraps into the declared message box and waits for A with the ▼ glyph; `dialog pages choice […]` as in the bake-off's common runtime. Typing speed is a game-level constant.

**Menus.** `menu` is a `std` task (04 §9): cursor glyph, wrap, axis, disabled indexes, `targets`, start index. Its cursor state is in the caller's frame.

**Fades and flicker.** `fade in|out N` steps the palette registers four times over N ticks; `cut fade N` uses the same proc. `shmup.flicker` rotates the OAM start index when the interpreter's per-line count (or the static estimate) exceeds 10.

**Audio glue.** `play sfx` and `music song` call hUGEDriver's `hUGE_dosound` once per frame from the VBlank handler (after `ei`, 06 ▸ Interrupts), and sfx through its routine channel; the driver is vendored by gbcli's `new` template (gbcli's asset research ▸ (b)). The interpreter models audio as *events* (which sfx or song started at which tick), compared by the oracle as events, not samples; sound output is gbcli's job (`run --audio-log`). Edition 1's three games use sfx only; the song path is exercised by the std tests.

## Kernels

A kernel is a module of records (configuration), procs (per-tick steps) and tasks (multi-tick flows). The author configures with a `const` record and calls steps from their own `every frame`; overriding means calling the parts. Nothing here is syntax. State the kernel updates is passed `inout` with `&` at the call site ([03-types.md](03-types.md) ▸ Callables), so every write is visible where it happens.

### `std.platformer` (edition 1)

```ldh
const HERO_BODY = platformer.Body(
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
    animate(self, body)                                       // the author's own
  }
}
```

Pieces: `control`, `apply_gravity`, `move_x`, `move_y` (each `proc`), `step` (all four), `ride(&pos, lift)` (the scroller's lift carry, done before `step`, which makes order explicit: scroller/S:25), `squash`. `State` holds `grounded`, `was_grounded`, `coyote_left`, `buffer_left`, `hurt`. `step` reads the map through the tileset's `tileprops` (`solid`, `oneway`, `hazard`, `pickup`) and reports pickups so the author removes the coin (`settile`) and counts it. Specs F1–F8 are the kernel's tests, written as `test` blocks in the kernel's module and run by `ldh test --std`.

### `std.grid` (edition 1)

Cell maps (`map … cell 16 ram`), `cell: v2i` on actors, `Dir`, `at(Kind, cell)`, `push(&self.cell, dir, pushable: [Kind], solid: [tiles]) -> bool`, `undo` via a `ring<Move, N>` the author declares, `face`, `slide(self, dir, frames)` (a task: animates a one-cell move over N ticks; Sokoban S1–S6; the RPG's walking). **Grid rules** (the Rules notation's one win) are a `rules` table the kernel evaluates on request: `grid.apply(RULES, map, max 8)` where `RULES` is a `table` of `(pattern: text, result: text)` rows over legend characters; order is the table's order and is therefore visible in the file; the bound is required (04 §4).

### `std.topdown`, `std.shmup`, `std.battle`, `std.blocks` (expressible; built when their games un-park)

- **topdown:** 8-way or 4-way movement with `move(&pos, map, solid, oneway)`, facing from `Dir`, `talk(npc)` (a task that faces the NPC, suspends others, runs the dialog), room transitions as `cut fade 16 { goto Room2 }`, `interact_target(self) -> Kind?` (the cell in front). Specs A1–A5, A7 (A6 is out of edition 1, ruled).
- **shmup:** `flicker(pools)`, `pattern` tasks (`spread(from, n, speed)`, `aimed(from, to, speed)` using `aim`), wave scripting as plain scene script, `pool_any_alive`, `offscreen(self)`. Specs H1–H8.
- **battle** and **menu:** `battle.turn_order(&order, fighters)` (insertion sort on `spd` into a caller-owned `Fighter[5]`, stable, bounded by the array size), `battle.damage(atk, def) -> u8` (the spec's formula in `i16`, clamped at 1), `std.menu.Box` presets, `say` queues. The RPG's `choose`/`act`/`round` remain author code: they *are* the game. Specs R1–R7. The review's RPG sketch is answered construct by construct in [10-risks-spikes.md](10-risks-spikes.md) ▸ S4.
- **blocks:** a `Playfield` over a `map … ram double`: `set(&field, x, y, t)`, `commit(&field)` closes the redraw group with a flip; the 4-line clear's ≈170 writes (blocks/S:191) land in the hidden buffer over two frames and flip at once (T5). `bag7` RNG stream, DAS/ARR counters as a `State`. Specs T1–T5, T7; T6 is link, backlog.
- **raster:** no kernel; the `raster` construct is language. `std.raster` has `road_tables(curves) -> ROM tables` built at compile time and `sky_parallax(line, x)`.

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
| Blocks | all | `double` map, rng streams; link (backlog) | blocks | — | paper |
| Raster | bands, ROM tables | raster schedule | — | mid-line effects only (Q3–Q4 as the probe intends) | paper |

## The asset seam, in one line

Art and audio enter as names (`sprite hero 16x16 (…)`) resolved against files under `assets/` by convention; conversion and hardware-limit checks are gbcli's (`rgbgfx`, the music crate); the handles, animations, tile-kind properties and budgets in the author's units are `ldh`'s. Details: [09-assets.md](09-assets.md).
