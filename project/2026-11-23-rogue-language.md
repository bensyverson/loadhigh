# Rogue (Ogre Wilds): language papercuts, feature requests and limits

> **Correction (2026-11-23, main thread):** the game no longer declares `palette blank`; it hides the screen with `await fade out 1` and `fade in 8`, so it checks without the three warnings this report describes.

Agent rogue94, 2026-11-23. This is the third of three reports on `examples/rogue/rogue.ldh` (see [2026-11-23-rogue-dx-cli.md](2026-11-23-rogue-dx-cli.md) and [2026-11-23-rogue-tooling.md](2026-11-23-rogue-tooling.md)). Each item says what I wrote, what I expected, what happened, and how I got past it.

## What the language made easy

- **A turn-based game reads naturally.** The scene's script is `loop { yield; if held.up { await world_turn(Dir.up) } ... }`, and a turn is a task that ends in `wait 8` while every actor glides. No state machine needed.
- **Seeded generation is one line.** `rng gen seeded 1` plus `gen.reseed(seed)` makes the world reproducible. Saving `seed` and the hero's cell, plus a bitset of taken items, rebuilds the same world after a power cycle. Test S1 proves it on both the interpreter and the ROM.
- **Tables for monster kinds, `{k.name}` in templates, `-|` and `+|` for hp, `foes_here[0]?.hp ?? 9` in tests, and `animtiles` for water and torches** all worked the first time.
- **`tile_at`, `settile` and `props_at(...).solid` on a RAM map** made the whole world model. Collision with the ogre is simply its tile kinds being solid.

## Papercuts

1. **The tile kind's type can't be found from the docs.** `proc put(x: u8, y: u8, t: land)` gave D-CHECKER-GAP "a parameter with no type". It is `land.Tile`. I first wrote a 16-way `enum Ter` plus a `match` to work around it.
2. **D-EXCLUSIVITY through a pool.** `wander(f)` was refused because `f` is written through the parameter while `wander` reads `Foe.cx`: it calls `foe_at`, which loops over the pool. The rule is right, but it pushed a natural `try_move(f, x, y)` design into pure `fn chase_step(cx, cy) -> Spot` plus assignments in the loop. That result is better code; the message could suggest the "compute in a fn, assign in the loop" shape.
3. **Literal shift amounts need a type.** `1 << (i & 7)` gives D-ANNOTATION-NEEDED and wants `(1 as u8) << (i & 7)`. The fix line is clear, but a bit test on a `u8[4]` is common enough that a `bit(i)` built-in, or inferring from the other operand of `&`, would help.
4. **`c is .Pick(0)` is a syntax error.** A literal in a payload pattern isn't allowed, so I wrote `match c { .Pick(i) => { if i == 0 {...} } .Back => {} }`.
5. **`tiles` lists can't wrap across lines or end with a comma** (`tileprops` can). With 39 kinds the declaration is one 300-column line, and `ldh fmt` leaves it that way.
6. **No local modules,** so the game is 1,269 lines in one file, and L-LONG-FILE nags about it.
7. **A deliberately blank palette warns** (W-PALETTE-COLORS-MERGE, three times).

## Backend limits I had to design around

These pass `ldh check` and run on the interpreter, but stop `ldh build`. Each cost a redesign.

| Wrote | Build said | Did instead |
|---|---|---|
| `kill f` on a pooled foe, and `let o = spawn Ogre ...` | `does not lower a reference to an actor a kill can end` | Foes are never killed. Each slot has `up: bool` and is raised again later, and `foe_at` skips downed ones. The ogre is no longer an actor at all (below). |
| `bigsprite.stride/hide/mend(o, lair, ...)` | `does not lower a repaint of ram map world (through a map value that can name it) from code that can run in scene Lair` | Any second RAM map in the game makes std.bigsprite's `level: map` parameter unbuildable. I wrote my own mend that names `lair` directly. |
| three `picture`s for the ogre | D-ROM-OVERFLOW, bank 0 by 1,537 bytes | The ogre is 18 tile kinds in the land tileset, drawn with `settile` from `let OGRE_IDLE: land.Tile[9]`. std.bigsprite is unused in the end, though its design (`covers`, `beside`, two-tick stride) is copied. |
| `text t at (0, 17)` with `t: text` in a `log` proc | `does not lower a text on a box's row that may run past its last column` | Every log line is its own `text "..." at (0, LOG_ROW)` with bounded holes. The HUD uses `{hp:3}` and friends so its width is provable (20 columns). |
| `var acted = false` ... `await` ... `if acted` | `does not lower this use of a local yet` | A scene field. |
| `raster ... show` (std.wipes) | `does not lower a show band on the cartridge` | A hand-made wipe: `settile(world, x, y, land.void)` half a row a tick from the top, hiding actors as the curtain passes. The lair opens the same way, copied from a ROM `lair_plan` map into the RAM `lair` map. |
| a 64x64 RAM world | `state overruns WRAM` | 56x48 (see the tooling report). |
| the whole world grown in the World scene's first tick (1.67M M-cycles) | built, but `ldh test --on rom` timed out waiting for tick 1 | `task build_world` yields after every feature, and inside blobs, roads and flower batches; the scene is `allow tear` behind `palette blank`. Each tick stays short, and the world appears when `world_ready` turns true. |

**Request:** the checker could flag the first four of these (D- or W- codes) when a build target is implied, instead of the surprise arriving at `ldh build`. Each made me unwind code that `check`, `run` and `test` had all approved.

## Feature requests

- **Generation that doesn't touch the screen.** Every `settile` on the RAM map in view queues a screen write. Growing a world inside a scene therefore fights the write queue (an early version overflowed it inside a `cut`) and the per-tick frame limit. A way to fill a map's shadow before it is shown (`map world hidden` until `show(world)`, or a `fill_map` block that runs with the display off and no queue) would make procedural worlds simple.
- **A map bigger than the 4 KiB below `$D000`,** banked WRAM, or a streamed map whose cells come from a fn of (x, y). The latter would make "large and streamed" truly large: the generator could be pure and the shadow only the window.
- **`std.bigsprite` that builds when the game has other RAM maps,** and whose art can be tileset kinds rather than `picture` (bank 0).
- **A way to read actor animation names as values for `match`** (I used `f.anim = foes.slime`, which works and isn't in the help).
- **Sound without assets.** I left sound out: `sfx` needs files, and `std.sound` needs `voices` ownership in each scene. A few built-in blips (hit, pickup, step) would make small games feel alive.

## Limits as they stand

- **The world is 56x48 cells (896x768 px), streamed under the camera.** Foes glide, and each world tick is at most 95.7% of a frame on the ROM (`ldh measure`, 400 ticks, moving).
- **Ten foe slots are raised and lowered,** three kinds tougher with distance from the start, with chase and wander AI.
- **On the cartridge, the background tiles are never loaded into VRAM,** so the ROM shows text and sprites on white (tooling report). The game is fully visible only under `ldh run`.
