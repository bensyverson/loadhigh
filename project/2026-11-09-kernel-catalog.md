# Kernel catalog: every kernel we can imagine

2026-11-09, thirteenth session. A brainstorm between Ben and the integrator, kept so the list isn't lost. It feeds the kernel design work (leaf `Jj4eY1`) and the example-games test (leaf `TLRpK3`).

**Status: a list of ideas, not a plan.** Nothing here is chosen, designed or scheduled. The feasibility notes are judgment from the design parts, not measurements; where one rests on something unread or unbuilt, it says so.

## What a kernel is, and how far the word stretches

A kernel is a module of records (configuration), procs (per-tick steps) and tasks (multi-tick flows). It owns no state and no loop: the author declares the state, passes it with `&`, and calls the steps from their own `every frame` (05 ▸ Kernels). The design uses "kernel" for the genre modules (`std.platformer`, `std.grid`) and plain "`std` module" for the rest (`std.ui`, `std.bands`). They are the same kind of thing, so this catalog lists both.

**They compose** because of those three properties: no hidden state to fight over, no loop to own, and protocols that ask for a shape instead of a type. The limits found so far:

| limit | status |
|---|---|
| A kernel cannot spawn the author's actors | [pool parameters proposal](2026-11-09-pool-parameters-proposal.md), for Ben's ruling |
| A kernel cannot install handlers | deliberate (rulings ▸ Twenty-sixth round 6); leave it |
| Call order is the author's to get right | recipes, not language |
| Hardware budgets are shared, and nothing reserves a share | a reporting question: `ldh budget` per module |
| One `raster` per scene | open; to be read during `std.bands`' design |
| Can a module declare an event the author handles? | open; not yet read |

## What exists today

| kernel | state |
|---|---|
| `std.platformer` | specified in full in 05, bodies written out; hand-lowered and oracle-checked in spike S7; its `.ldh` source is stage 3's leaf `l3pgqW` |
| `std.grid` | specified in full in 05; covered by S7; built in stage 5 |
| `std.topdown`, `std.shmup`, `std.battle`, `std.ui`, `std.blocks`, `std.bands` | a few lines each in 05, "expressible"; a game transcribed against each on paper in S4 |

Nothing is built in Rust: `ldh-std` is an empty crate.

## Genre kernels

★ marks distance from what GB Studio's fixed engine does.

| kernel | holds |
|---|---|
| `platformer` (have) | run, jump, coyote, buffer, one-way, squash |
| `grid` (have) | cell movement, push, undo ring |
| `topdown` (sketch) | 4/8-way movement, facing, talk, room transitions |
| `shmup` (sketch) | flicker, offscreen, wave helpers |
| `battle` (sketch) | turn order, damage formula |
| `blocks` (sketch) | playfield, line clear, bag of 7, DAS |
| `racer` ★ | road segments, curves and hills, sprite scaling by depth, laps; on `bands` |
| `roguelike` ★ | room generation, field of view, turn scheduler, fog |
| `tactics` ★ | movement-range flood fill, pathfinding, attack ranges, phases |
| `paddle` | ball reflection, brick grid, multi-ball |
| `pinball` ★ | sub-pixel ball on slopes and flippers, a table taller than the screen |
| `trail` | ring-buffer bodies and followers (snake, party caterpillar) |
| `fighter` | hitbox frames, input buffer with motions, hitstun |
| `rhythm` ★ | a chart tied to the music tick, judgment windows, combo |
| `match` | match-3 or falling pairs: flood-fill groups, gravity, chains |
| `cards` | deck, shuffle from an rng stream, hands, layout |
| `sim` ★ | cellular automaton over a `ram` map, spread across ticks |
| `metroidvania` | room graph, doors, ability gates, map screen; over `stream` |
| `raycaster` ★ | DDA into a tile buffer; leans on `asm` and `canvas` |

## Cross-cutting modules

| module | holds |
|---|---|
| `bands` (sketch) ★ | raster tables: road, parallax, wave, wobble, split screen |
| `stream` ★ | camera streaming of big maps, edits log, spawn points |
| `particles` | pooled short-lived sprites; needs pool parameters |
| `projectile` | aimed, spread, homing, arcs, patterns as scripts; needs pool parameters |
| `spawner` | waves, timelines, formations; needs pool parameters |
| `path` ★ | pathfinding amortized over ticks, patrols, steering |
| `ai` | small state machines as tasks: patrol, chase, flee |
| `cutscene` | choreography as composable tasks: walk-to, face, say, pan |
| `dialog` | branching conversations, choices, flags, typewriter, portraits |
| `inventory` | items, stacks, equip slots, shops over tables |
| `flags` | named story flags packed into bits, with save |
| `save` | slots, checksums, versions of SRAM records |
| `ui` (sketch) | boxes, menus, gauges, lists, number entry |
| `tween` | easing curves from ROM tables |
| `camera` | dead zone, look-ahead, shake, room lock |
| `physics` | AABB sweep, slopes, moving platforms, ice and conveyors |
| `procgen` ★ | noise, BSP, drunkard's walk; seeded, so `ldh test` can pin a world |
| `timeline` ★ | input record and replay: ghosts, attract mode, replays; determinism gives it nearly free |
| `password` | state encoded as a typed-in code |
| `clock` | in-game time, day and night, scheduled events |
| `score` | BCD scores, a high-score table with name entry |

## Hardware-showcase modules ★

| module | holds |
|---|---|
| `multiplex` | more than 40 sprites, or 10 per line, by OAM cycling |
| `bigsprite` | bosses built from background or window tiles |
| `floor` | a rotating or scaling floor faked with per-line scroll |
| `wipes` | per-scanline transitions: iris, venetian, melt |
| `tilefx` | water, lava, conveyors by rewriting tile data (`animtiles` covers part) |
| `sample` | digitized sound through the wave channel |
| `scaler` | sprite scaling from precomputed frames |

## Ben's use cases (2026-11-09)

Five directions Ben asked to consider. Each is beyond games-as-genres, and together they point at four pieces of runtime the design doesn't have.

### Utility applications (a mini knowledge base, a tiny productivity app)

- **Modules:** `textview` (scrolling, paged text), `keyboard` (on-screen text entry), `list` and `form` (in `ui`), `table` lookups, `save`.
- **Fit:** good. It is all waiting scripts, typed records and ROM tables, which is the language's home ground. The variable-width fonts already ruled (Seventeenth round) matter more here than in any game.
- **Gaps:** text entry and editable strings. The design has `text` for drawing and `say` for dialog; a string the user edits and the program stores is not specified anywhere read so far.
- **Daylight:** large. Nothing in the simple-tool world makes an app.

### Sound toys and composition (an LSDJ-style mini tracker)

- **Modules:** `apu` (set a channel's pitch, envelope, duty, wave), `sequencer` (a pattern grid stepped on ticks), `trackerui`.

  > **Updated 2026-11-10 (leaf `5vUXyz`).** These three rows are designed and ruled in [05-kernel-sequencer.md](design/05-kernel-sequencer.md): `apu` became the sound service `std.sound`, with the scene declaration `voices` as the rule for who owns a voice (questions 74, 75 and 77; [04-semantics.md](design/04-semantics.md) §7a); `sequencer` is `std.sequencer`; and `trackerui` has no module, since the example became a band of creatures whose screens are the program's (rulings ▸ Thirty-fourth round 10).
- **Fit:** the sequencer and UI are a natural fit. The sound itself is the problem.
- **Gaps:** direct control of the sound channels. Today the language has `play sfx` and `music song` through hUGEDriver, which owns the channels. A tracker needs either an `apu` module beside the driver, with a rule for who owns which channel when, or no driver in that game. This is a design question with real size.
- **Daylight:** large, and gbcli's rhythm example shows the audio log can check it.

### Something that uses the link cable

- **Modules:** `link` (lockstep two-player), or a one-machine peripheral such as the printer.
- **Fit:** lockstep suits a deterministic tick model well; both sides run the same ticks on exchanged inputs.
- **Gaps:** link play is in the backlog (2026-11-07), and gbcli has no two-machine op (07 ▸ How ldh talks to gbcli), so the oracle cannot test it. **This one is blocked on gbcli**, not on LoadHigh. Whether gbcli emulates a printer was not checked.

### 3D wireframe

- **Is it possible:** yes on the hardware; commercial Game Boy games drew wireframe 3D. It runs at a few frames a second in a reduced viewport, because every pixel is a write into tile data.
- **Modules:** `canvas` (a pixel buffer in RAM shown as tiles, with bulk copy to VRAM), `wire3d` (rotate, project, clip, draw lines).
- **Gaps, both large:** (1) `canvas` is a new runtime service. The write budget is 170 bytes a tick (04 §7), and a 128×96 viewport is about 3 KB of tile data, so it needs its own bulk path spread over frames, as gbcli's raycaster did by hand. (2) Line drawing and 3D math fast enough likely need an `asm` core.
- **Fit:** a stretch for a language whose pitch is not writing assembly. But `canvas` is worth designing for its other users, below.

### Glitch and special effects (tile scrambling, destructive transitions, full-screen effects)

- **Modules:** `wipes` and `bands` for per-scanline effects; `glitch` (scramble a map's cells, corrupt tile data, shuffle palettes, tear the scroll); `dissolve` (destroy the picture a few tiles at a time).
- **Fit:** good. Map-cell scrambling goes through the write queue that exists; scroll tearing is `raster`.
- **Gaps:** arbitrary writes to tile *pixels* need `canvas` or a smaller tile-write call; palette effects need the parked palette animation (`project/2026-11-09-palette-animation-proposal.md`).
- **Daylight:** large and cheap to see: it is the most visible effect for the least new runtime.

### A drawing app with stamps and shapes (Ben, 2026-11-09: "to stress the pixel canvas")

- **What it is:** a cursor, a pen, lines, rectangles, circles, flood fill, stamps, clear, and save. It is a utility app and a `canvas` test at once.
- **Why it stresses the canvas well:** its operations span both ends of the cost range. A pen stroke dirties one or two tiles a tick. A tile is 16 bytes, so with the entry cost E = 5 about eight tiles fit the 170-byte write budget (04 §7), and small edits could ride the write queue that exists. A flood fill or a clear dirties the whole picture, about 3 KB, and can only go through a bulk path spread over frames. One program needs both, so it shows whether `canvas` hides that seam from the author.
- **What it forces the design to decide:** the canvas's size. The screen is 360 tiles and one tile-data addressing mode reaches 256, so a full-screen canvas needs the mid-frame switch of the tile-data area, a raster trick, while a canvas of 16×12 tiles (192) leaves room for a toolbar and the font with no trick. Also: dirty-tile tracking, whether a stamp is a sprite frame blitted into the buffer, whether shapes preview as sprites before they commit, undo (a second 3 KB buffer, or none), and saving 3 KB to SRAM.
- **Modules:** `canvas` (plot, line, rect, circle, fill, blit, with dirty tracking), `ui` for the toolbar, `save`.
- **Fit:** good as a kernel-on-a-service example, and unlike wireframe 3D it needs no fast math, so it tests `canvas` alone.

## What the use cases ask of the runtime

Four services come up more than once:

| service | wanted by | exists? |
|---|---|---|
| **`canvas`**: pixels in RAM shown as tiles, with a bulk copy path | wireframe, raycaster, glitch, dissolve, `sim`, a drawing app | no; new, and the biggest single enabler here |
| **Sound-channel control** beside or instead of the music driver | tracker, sound toys, `sample`, rhythm | no; a design question |
| **Editable text**: on-screen entry and stored strings | utilities, name entry, passwords | not specified in what was read |
| **Palette animation** | glitch, wipes, lightning, day and night | parked, with a proposal |

Link play stands apart: it waits on gbcli.

## Picking from this

Not decided. Three notes for when Ben chooses:

- **Pick games and apps first, and let each pull in its modules.** A racer is `racer` + `bands` + `scaler` + `timeline`; a notes app is `textview` + `keyboard` + `list` + `save`.
- **Who designs what** (rulings ▸ Twenty-seventh round 3): modules that need new runtime (`bands`, `stream`, `multiplex`, `canvas`, `apu`) are designed upfront on the main thread. One Opus example agent designs a kernel as part of the test; the self-contained ones suit that (`roguelike` with `procgen`, `particles`, `path`, `cards`, `match`, `tactics`).
- **At least one example should combine three or four modules on purpose**, and its language report should say where the seams showed.
