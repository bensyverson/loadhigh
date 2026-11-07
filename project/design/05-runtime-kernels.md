# LoadHigh: runtime and engine kernels

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Three layers, each with a different owner and a different test:

| layer | what | written in | modeled in the interpreter by | overridable? |
|---|---|---|---|---|
| **Language** | waiting, scheduling, spawn/kill, events, suspension, cuts, raster bands, text, templates, save record | the compiler | the same IR | no |
| **Runtime** (`std`) | OAM/shadow OAM, VBlank commit queue, camera streaming, HUD/window splits, interrupt schedule, font, fades, flicker, menu/dialog, audio glue, SRAM, serial, math tables | hand-written RGBDS asm shipped inside `ldh`, plus a Rust model | a Rust implementation of the same contract, tested against the asm by the oracle and by gbcli `equiv` where applicable | configured by declarations; replaced only by `asm` |
| **Kernels** (`std.platformer`, `std.grid`, `std.topdown`, `std.shmup`, `std.battle`) | genre logic: physics, grid moves and undo, 8-way movement, pools and flicker, menu/battle flow | **LoadHigh itself** (procs and tasks over records), with `asm` for hot loops where measured | the same LoadHigh code, interpreted | yes: call the pieces instead of the whole |

Why kernels are in LoadHigh: dogfooding is the cheapest learnability test, the interpreter models them for free, and an author can read the kernel to see what a flag does. The cost is that the compiler must generate decent code for the kernels' inner loops; that is spike S7's measurement, and `asm` with a `model` is the fallback per routine.

## The runtime, by service

**Sprites and OAM.** Every actor with a sprite and `visible` gets its metasprite's objects written to shadow OAM in phase 6, then DMA'd in VBlank (the DMA routine lives in HRAM [R Pan Docs ▸ OAM DMA]). Objects are 8×16 hardware mode always (one mode, one layout rule; 8×8 art is padded, costing a tile). Order: pools in declaration order, slots in index order, the scene's single actors first. `flicker` (below) rotates the start index when a line is over 10.

**Background: staged commits and cuts.** `settile`, `text on bg`, `blit`, `animtiles` and the camera streamer append to one write queue (address, bytes) of capacity B bytes. In VBlank the runtime drains it, then any remainder during HBlank windows the interrupt schedule leaves free; the display is held (LCD stays on, logic stalls) until the queue is empty, which is a lag tick. `cut { }` turns the LCD off, drains an unbounded queue (written straight to VRAM), runs the body's writes, then turns the LCD on at the next frame; `cut fade N` wraps that in palette fades. The interpreter counts bytes per tick and reports the maximum and every lag tick.

**Camera and streaming.** For maps wider or taller than 32 cells, the runtime keeps the hardware map as a 32×32 ring and writes each newly revealed column or row from the map's ROM data, patched by the map's edit log (a per-map table of `(cell, tile)` edits with a declared capacity: `map … edits 64`; D-MAP-EDITS-OVERFLOW at run time in the interpreter, reported, never silent). That is how coins stay collected (specs X3) without a RAM copy of a 128×17 map. Cost per column: 18–32 bytes, inside B.

**HUD and window.** `hud top N` / `hud bottom N` declared on a scene reserve N rows. Bottom is the hardware window; top is a LYC split at line 8N that moves the window off and resets scroll [R: the standard technique; the shmup and scroller agents both hit this, calibration ▸ shmup]. `window rows at row` shows the dialog box. The split schedule is built by the compiler from the scene's HUD, window and `raster` declarations together (04-semantics §7).

**Raster bands.** Implemented as one STAT handler driven by a per-scene schedule: for a band that is constant per frame, one LYC entry; for a band that varies per line (`road[line]`), a 144-byte table in WRAM double-buffered and filled in phase 6, with the handler doing `ld a,[hl+]; ldh [rSCX],a` per line. Mode-0 budget per line is 87–204 dots [R Pan Docs ▸ Rendering ▸ Mode 0]; the handler's worst case must fit the minimum, which is spike S3's measurement.

**Text and font.** A built-in 8×8 font (ASCII 32–126 plus `♥ ● ▼ ▶`), replaceable by `font name from "file.png"`. `text` writes tiles; `center`; `clear layer`; `say` word-wraps into the declared message box (`messages rows 4 at row 14` on the game or scene) and waits for A with the ▼ glyph; `dialog pages choice […]` as in the bake-off's common runtime. Typing speed is a game-level constant.

**Menus.** `menu` is a `std` task (04-semantics §9): cursor glyph, wrap, axis, disabled entries, `targets`, start index. Its cursor state is in the caller's frame.

**Audio.** `play sfx` and `music song` call hUGEDriver's `hUGE_dosound` once per frame from the VBlank handler, and sfx through its routine channel; the driver is vendored by gbcli's `new` template (gbcli's asset research ▸ (b)). The interpreter models audio as *events* (which sfx or song started at which tick), compared by the oracle as events, not samples; sound output is gbcli's job (`run --audio-log`).

**Save/SRAM.** The `saved` record is laid out by the compiler, prefixed by a magic, an edition number and a 16-bit checksum; `save`, `restore`, `has_save` as drafted. `game { sram: 8k }` picks the cartridge type. Slot count is a game constant.

**Link.** Lockstep per 04-semantics §10: the master clocks one byte per tick in phase 1 and retries until the ack byte matches; the interpreter pairs two instances.

**Math tables.** `SIN`, `ATAN`, `rand` as defined in 04-semantics §6; `sqrt` is absent (nothing in the corpus used it; backlog).

**Hardware access.** `reg.scx` etc. are `u8` lvalues; writing one outside a raster band or `asm` is W-RAW-REGISTER ("the raster schedule may overwrite this; declare a band").

## Kernels

A kernel is a module of records (configuration), procs (per-tick steps) and tasks (multi-tick flows). The author configures with a `const` record and calls steps from their own `every frame`; overriding means calling the parts. Nothing here is syntax.

### `std.platformer`

```ldh
const HERO_BODY = platformer.Body {
  accel: 0.25, decel: 0.5, max_x: 1.5, gravity: 0.25, max_fall: 4,
  jump: -3.5, coyote: 6, buffer: 6, solid: [wall, ground], oneway: [ledge],
}
actor Hero … {
  body: platformer.State = platformer.State {}
  every frame {
    platformer.control(self, body, HERO_BODY)   // reads held/pressed, sets vel
    let hit = platformer.step(self, body, HERO_BODY, level)   // moves axis by axis
    if hit.ground and not body.was_grounded { play land }
    animate(self, body)                           // the author's own
  }
}
```

Pieces: `control`, `apply_gravity`, `move_x`, `move_y` (each `proc`), `step` (all four), `ride(self, lift)` (the scroller's lift carry, done before `step`, which makes order explicit: scroller/S:25), `squash`. `State` holds `grounded`, `was_grounded`, `coyote_left`, `buffer_left`. Specs F1–F8 and X1–X6 are the kernel's tests, written as `test` blocks in the kernel's module and run by `ldh test std`.

### `std.grid`

Cell maps (`map … cell 16`), `cell: v2i` on actors, `Dir`, `at(Kind, cell)`, `push(self, dir, pushable: [Kind], solid: [tiles]) -> bool`, `undo` via a `ring<Move, N>` the author declares, `face`, `slide(self, dir, frames)` (a task: animates a one-cell move over N ticks; Sokoban S1–S6; the RPG's walking). **Grid rules** (the Rules notation's one win) are a `rules` table the kernel evaluates on request: `grid.apply(RULES, map)` where `RULES` is a `table` of `(pattern: text, result: text)` rows over legend characters; order is the table's order and is therefore visible in the file. Fixpoint iteration has a declared bound (`grid.apply(RULES, map, max 8)`).

### `std.topdown`

8-way or 4-way movement with `move(self, map, solid, oneway)`, facing from `Dir`, `talk(npc)` (a task that faces the NPC, suspends others, runs the dialog), room transitions as `cut`s, `interact_target(self) -> Kind?` (the cell in front). Specs A1–A7.

### `std.shmup`

`flicker(pools)` (rotates OAM start per tick when any scanline exceeds 10 objects; the interpreter reports per-line counts), `pattern` tasks (`spread(from, n, speed)`, `aimed(from, to, speed)` using `aim`), wave scripting is plain scene script (`wait 360; spawn …`), `pool_any_alive`, `offscreen(self)`. Specs H1–H8.

### `std.battle` and `std.menu`

`battle.turn_order(fighters) -> sorted array` (insertion sort on `spd`, stable, bounded by the array size), `battle.damage(atk, def, rng) -> u8` (the spec's formula, with the negative case clamped), `menu` options presets (`std.menu.Box`), `say` queues. The RPG's `choose`/`act`/`round` remain author code: they *are* the game. Specs R1–R7.

### `std.blocks` (falling blocks)

A `Playfield` record over a background region with a staged commit (`playfield.set(x, y, t)`, `playfield.commit()` into the write queue; the clear-flash needs ≈170 writes, blocks/S:191, which fits a cut-free commit only if B ≥ 170, so the kernel double-buffers across two ticks when B is smaller, and says so in the budget report), `bag7` RNG stream, DAS/ARR counters as a `State`. Specs T1–T7.

### Raster (`std.raster`)

No kernel; the `raster` construct is language. `std.raster` has helper `fn`s: `road_curve(seg, line)`, `sky_parallax(line, x)`.

## Coverage of the nine games (claim, to be falsified by spike S4)

| game | language | runtime | kernel | asm |
|---|---|---|---|---|
| Pong | all | sprites, text, sfx | — | — |
| Sokoban | all | — | grid | — |
| Platformer | all | HUD top | platformer | — |
| Top-down | all | dialog, fades, window, palettes | topdown, grid | — |
| Shmup | all | HUD top, flicker | shmup | — |
| Scroller | all | camera streaming, edits log, cuts, banks | platformer | — |
| RPG | all | menu, say, tables, save, blit | battle, grid | — |
| Blocks | all | staged commit, link, rng streams | blocks | — |
| Raster | bands | raster schedule | — | mid-line effects only (Q3–Q4 as the probe intends) |

## The asset seam, in one line

Art and audio enter as names (`sprite hero 16x16 (…)`) resolved against files under `assets/` by convention; conversion and hardware-limit checks are gbcli's (`rgbgfx`, the music crate); the handles, animations, tile-kind properties and budgets in the author's units are `ldh`'s. Details: [09-assets.md](09-assets.md).
