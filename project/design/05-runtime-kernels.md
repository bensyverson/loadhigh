# LoadHigh: runtime and engine kernels

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Three layers, each with a different owner and a different test:

| layer | what | written in | modeled in the interpreter by | overridable? |
|---|---|---|---|---|
| **Language** | waiting, scheduling, spawn/kill, events, suspension, cuts, raster bands, text, templates, save record | the compiler | the interpreter's own scheduler over the typed AST ([06-compilation.md](06-compilation.md)) | no |
| **Hardware layer** (`std.hw`) | OAM DMA, the write-queue drain and the back-buffer flip, the VBlank/STAT/timer handlers, the sound step, the link byte exchange, the SRAM copy, the math tables | hand-written RGBDS asm shipped inside `ldh`, **plus a Rust model** (the only part written twice) | the Rust model | no |
| **Runtime** (`std`) | shadow OAM build, camera streaming, HUD/window layout, font and text layout, fades, flicker, `menu`, `say`/`dialog`, `std.sound`, the effect player, the music glue, save/restore | **LoadHigh itself**, like the kernels | the same LoadHigh code, interpreted | configured by declarations; a service a spike shows too slow moves to `std.hw` with a model, per service |
| **Kernels** (`std.platformer`, `std.grid`, `std.topdown`, `std.shmup`, `std.battle`, `std.blocks`) | genre logic: physics, grid moves and undo, 8-way movement, pools and flicker, menu/battle flow, playfield commits | LoadHigh (procs and tasks over records), with `asm` for hot loops where measured | the same LoadHigh code, interpreted | yes: call the pieces instead of the whole |

> **Revision 17 (2026-11-10, rulings ▸ Thirty-fifth round 1; questions 74, 75 and 77; leaf `5vUXyz`).** The hardware layer's row gains the sound step, and the runtime's "audio glue" became `std.sound`, the effect player and the music glue (04 §7a; ▸ Sound below).

> **Revision 1 (2026-11-07).** The draft wrote the whole runtime twice (asm plus a Rust model). Ruled (rulings ▸ 2, review F9): only the hardware layer is, because a Rust model exists only to stand in for asm; a service written in LoadHigh has one source that both the interpreter and the ROM run, so the oracle tests it instead of two implementations having to agree.

Why kernels and runtime services are in LoadHigh: dogfooding is the cheapest learnability test, the interpreter models them for free, and an author can read the kernel to see what a flag does. The cost is that the compiler must generate decent code for their inner loops; that is spike S7's measurement, and `asm` with a `model` is the fallback per routine.

## The services, hardware layer and `std` side by side

Each service below names what is `std.hw` (asm plus a model) and what is `std` (LoadHigh). (**Revision 2:** this section was titled "The hardware layer, by service" while holding `std` services too; check n8.)

**Sprites and OAM.** Phase 6 builds shadow OAM (160 bytes in WRAM) from every visible actor in the order of [04-semantics.md](04-semantics.md) §7: the `std` build is a loop `for a in Actor { … }` over the root protocol ([03-types.md](03-types.md) ▸ Protocols), reading the built-in fields and each kind's metasprite table through the slot's kind byte. The build is the last step of the tick, and the tick then sets **`hFrameReady`**, the one byte that publishes the frame (04 §7; check C1); **the VBlank handler runs OAM DMA only when `hFrameReady` is set**, so a lag frame (the tick still running when VBlank arrives) keeps the previous frame's objects and never copies a half-built table (review F1). The DMA routine lives in HRAM because the CPU can access only HRAM during the transfer [V review, Pan Docs ▸ OAM DMA]; it costs 160 M-cycles [V]. Objects are 8×16 hardware mode always (one mode, one layout rule; 8×8 art is padded, costing a tile).

**Background: the write queue and commit groups.** `settile`, `text`, `blit`, `animtiles` steps (below; **Revision 5 (2026-11-08):** was "`anim` tile data") and the camera streamer append entries `(address: u16, length: u8, bytes…)` to one queue in WRAM; each closed group begins, in each lane where it has entries, with a **group header** whose flags say whether the group is inside an `allow tear`. At the end of phase 6 the tick writes the queue's tail into `wCommitEnd`, then the register shadows, then sets `hFrameReady` last (04 §7). **The VBlank handler**, when it finds `hFrameReady` set, copies `wCommitEnd` into its own HRAM `hDrainEnd` and clears the flag, so a 16-bit boundary is never read while half-written (the main loop writes `wCommitEnd` only while the flag is clear, and the flag is one byte); it then drains entries from the head up to its limit and no further, on this and later *published* frames (the drain is tick-locked, 04 §7: a frame with nothing published drains only for a blocked append), so an unfinished tick's writes are never seen. It stops early only when the next item's charge (`length + E`, H for a group header, F for a flip) would not fit the remaining budget B, and then that item waits for the next drain; the **visible lane** drains first and the **`double` lane** gets the rest of B, less the fixed lane switch L when visible items drained before it (04 §7; **Revision 9 (2026-11-09, fourteenth round 2)**). A stop that leaves a closed group with a visible entry applied and another pending is a tear, counted once per stop in `wTear`, and in `wTearUnallowed` as well when the group's header lacks the opt-in flag (04 §7, §11; by ruling the opted-in case is the only one the interpreter allows). Entries addressed to a **`double` map** go to whichever of `$9800`/`$9C00` is hidden, with a **catch-up twin** queued behind the group's *flip* entry and addressed to the other map (check C8); the handler executes the flip as a single LCDC bit-3 write after the group's last byte [V Pan Docs ▸ LCDC] and drains the twins into the newly hidden map in the following drains. An entry carries a logical tag (*hidden* or *twin*), and the drain resolves it to a physical map against the HRAM byte **`hMapSelect`**, which only the flip changes, because flips still queued ahead of an append make "hidden" at append time wrong; the per-frame register restore takes LCDC bit 3 from `hMapSelect`, never from the tick's shadow, so it cannot undo a flip (second check K3, n2). The main loop reads the queue's head, which the handler advances, with interrupts disabled for the two loads, so its free-space figure is never computed from a torn pointer (second check n3). Each lane's capacity is a compile-time constant from the drain model's worst backlog over the program's constant-size writes (in the spike's record format one full-screen `double` redraw with its twins is about 1 KB; `ldh budget --writes` reports it); an append into a full lane sets the one-shot drain request and waits, a lag frame (04 §7). (**Revision 745 (2026-11-19, leaf `f9OhQn`):** as built the visible lane is one fixed ring for every program, ldh-target's `QueueRing` (1,024 bytes on `dmg`), placed by ldh-lower and used by both executors; the per-program constant this sentence describes waits for the checker's drain model ([question 549](11-open-questions.md)). The ring cannot grow past 1,024 on `dmg` while the ROM counts a frame's records in a byte: 1,536 bytes would hold 256 of the streamer's 6-byte cells. The blocked append is queue.asm ▸ QBlock and the VBlank handler's request (spikes/patterns.md Errata 165).) (**Revision 3, 2026-11-07:** the drain ran on every frame over one queue, a stop leaving any visible entry pending was a tear, and capacity was the worst static tick doubled, 256 B by default; [recommendation](../2026-11-07-rec-double-flip.md), agreed by an independent breaker, applied under rulings ▸ Eleventh round 4, accepted by Ben (Thirteenth round 1).)

**Cuts and the LCD.** The VBlank handler tests `wCutPending` **first**: when it is set the handler turns the LCD off at once (legal only inside VBlank [V ▸ LCDC]; at the handler's entry it is ~10 M-cycles into VBlank, not at its end; check m7), skips DMA and the drain (the body writes VRAM and OAM directly), and still runs the audio tick before returning. The main loop then **flushes the last published frame** (second check K1): if `hFrameReady` is set it applies that frame as the handler would (shadow OAM copied directly, register shadows written) and drains the whole queue up to the boundary straight to VRAM, unbudgeted, then clears the flag, so the cutting tick's queued writes land *before* the body and never on top of it. Only then does it run the cut body, or the new scene's first tick (04 §7); after a first tick run with the LCD off it flushes that tick's publication the same way, re-enables the LCD, and `halt`s for the next VBlank. While the LCD is off the **timer interrupt** paces the audio driver (TAC: 4,096 Hz, **TMA = 188**, so a tick every 68 counts = 60.24 Hz [I: 4,096 ÷ 68], 0.85% fast; **Revision 2:** was TMA = 192, 64 Hz, 7.15% fast, check C6) and nothing else runs; `ticks` does not advance between ticks (04 §7; a scene's first tick, run with the LCD off, is a tick and advances it; second check x3).

**Interrupts.** The plan, the IME discipline and the bank-switch protocol are in [06-compilation.md](06-compilation.md) ▸ Interrupts. In short: VBlank handles a pending cut, then DMA, the register shadows, the drain and the flip, then **enables interrupts before the audio tick** so an early LYC split can preempt it; input is read by the tick, not the handler (04 §3); STAT is one table-driven handler; the timer runs only during cuts; serial and joypad are off in edition 1.

**Camera and streaming.** For maps wider or taller than 32 cells, the runtime keeps the hardware map as a 32×32 ring and writes each newly revealed column or row from the map's ROM data, patched by the map's edit log (`map … edits N`: a per-map table of `(cell, tile)` edits; D-MAP-EDITS-OVERFLOW at run time in the interpreter, reported, never silent). That is how coins stay collected (specs X3) without a RAM copy of a 128×17 map. Cost per column: 18–32 bytes, inside B. **Streaming is a runtime routine** (ruled, rulings ▸ Twelfth round 14; S7): one 18-tile column per 8 px scrolled, which may be split over two frames, with spawn points armed as their column arrives and actors **despawned once off-camera** (below). It is the one piece of the scroller that S7 could not measure, and **the acceptance test for the budget work in 06 ▸ Optimization passes is the paper scroller fitting with streaming in**. (Streaming is outside edition 1's three games; the mechanism stays specified for the scroller's expressibility.) (**Revision 563 (2026-11-16, leaf `2fr9u5`; a placeholder number; applied provisionally, not yet ruled by Ben):** built in the interpreter (crates/ldh-interp/src/stream.rs and edits.rs; the geometry both executors share is ldh-target's stream.rs), with these readings where this paragraph is open. (a) **The ring.** A `cell 8` map wider than the hardware map, ROM or `edits`, is held as a ring of the hardware map's 32 columns, map column c at hardware column c mod 32, rows at their own rows. The ring holds map columns s to s + 31, s = clamp(⌊camera.x ÷ 8⌋ − 5, 0, width − 32): columns 0 to 31 at the scene's start, which its implicit cut draws, and from then on five columns behind the camera's first and six past the right edge's, so a move either way meets drawn columns. Each column the ring gains, left to right, is written whole from the map's data patched by its edit log: **one one-byte entry a row**, top to bottom, since a column's cells are a map row apart and an entry is a run of consecutive bytes (04 §7 ▸ Commit groups). "Cost per column: 18–32 bytes" above is the bytes copied; the charge is rows × (1 + E) plus the group's H, 110 for the scroller's 17 rows. So one column per 8 px scrolled, never split: a tick whose move gains more columns than fit B with its other writes tears, the interpreter's debug error, which is the run-time check of the camera's speed 04 §7 ▸ Camera asks for. The ring's lead of five, and whether a column may be split over two frames (the ruling's "splittable"), are [question 729](11-answered-questions.md#729-the-camera-streamers-column-schedule-the-rings-lead-a-column-split-over-two-frames-and-a-move-past-a-column-a-tick-found-2026-11-16-leaf-2fr9u5)'s; a map whose column alone does not fit B (more than 27 rows on `dmg`) stops the run as Unsupported until it is ruled. (b) **When.** The columns are queued in phase 5, after its kills and the streamer's spawns (▸ Spawn points in maps), so they join the tick's group; a camera move in a `cut`'s body has them written with the body's own writes, straight to video memory (▸ Cuts). (c) **The `edits N` log** (▸ Maps and their storage): a `settile` of a cell already logged takes its new kind in place, one of a new cell past N is D-MAP-EDITS-OVERFLOW (08's wording, `map level1 recorded 65 edits; capacity 64`), a debug error; the log outlives the scene, as 04 §7 ▸ A scene resets itself has a game keep a level's edits across entries in `edits N`; and a `settile` on a streamed map queues its cell only while the scene shows the map and the ring holds its column, the log drawing it when the column comes in ([question 80](11-answered-questions.md) (3)). Not built: a `ram` map past the hardware map, which the streamer draws from its shadow by ruling (question 80 (4)), and a `double`, `cell 16` or taller-than-the-hardware streamed map, each Unsupported; rows streaming is [question 728](11-answered-questions.md#728-what-the-camera-streamer-does-on-the-axes-05-leaves-open-a-taller-map-and-the-screens-right-side-found-2026-11-16-leaf-2fr9u5)'s. **Superseded by Revision 567:** the ring's lead stays five and the `edits N` readings in (c) stand, but a gained column is no longer written whole in phase 5, a move past B no longer tears, a column over B splits rather than stopping, and rows stream on a taller map.) (**Revision 567 (2026-11-16, rulings ▸ Ninety-ninth round 1 and 2, [question 728](11-answered-questions.md#728-what-the-camera-streamer-does-on-the-axes-05-leaves-open-a-taller-map-and-the-screens-right-side-found-2026-11-16-leaf-2fr9u5) and [question 729](11-answered-questions.md#729-the-camera-streamers-column-schedule-the-rings-lead-a-column-split-over-two-frames-and-a-move-past-a-column-a-tick-found-2026-11-16-leaf-2fr9u5) (b), leaf `bYN2dj`):** the streamer as ruled, built in the interpreter (crates/ldh-interp/src/stream.rs and stream_lines.rs; the geometry is ldh-target's stream.rs, which the ROM's streamer shares, job `Qn8LS8`). **The ring is 32 × 32 on both axes.** On each axis a `cell 8` map, ROM or `edits`, is longer than the hardware map along, the ring holds 32 lines from s = clamp(⌊camera ÷ 8⌋ − 5, 0, length − 32), map column c at hardware column c mod 32 and row r at hardware row r mod 32; on an axis the hardware map holds the map whole, every line sits at its own index. The scene start's implicit cut draws lines 0 to 31. **A line the ring gains is due.** Last in phase 6, before tile streaming (▸ Tile streaming), the ring follows the camera: the lines it gives up stop being due, and those it gains join the due list in the order the camera meets them (a move right or down left to right or top to bottom, a move left or up right to left or bottom to top), columns before rows. Then the due lines are queued front first, each from its first cell not yet queued to the end of what the ring holds across it, from the map's data patched by its edit log as it stands then, in the room the tick's other writes leave (B less the backlog still waiting, the tick's own entries and its header H, as tile streaming takes it), **split where the room ends**: a column is one one-byte entry a row, each charged 1 + E; a row is a run of consecutive bytes, one entry, or two where the hardware row wraps, charged its length + E, the last cut to the room less E. So the streamer never makes a tick tear, and the lead (five lines behind the camera's first, so six columns past the right edge's and eight rows past the bottom's on `dmg`) absorbs the lag. **A line the screen shows before it has landed is the debug check `camera_too_fast`** (04 §7 ▸ Camera, Revision 569): after phase 6's drain, a line still due, or queued whole in a group not yet landed, among those from the camera's first tile to the one holding its last pixel on its axis, the first in due order named; a row a `hud` covers counts as shown. A display-off tick (tick 0, a `goto`'s, a cut's armed tick) and a cut's body queue every due line whole, unbudgeted, since everything queued then lands. A column of more than 27 rows, which Revision 563 stopped, splits like any other. Still not built, each Unsupported: a `ram` map past the hardware map (question 80 (4)), and a `double` or `cell 16` one.) (**Revision 586 (2026-11-19, leaf `PScoJV`):** built on the ROM as the interpreter has it, no rule changed (crates/ldh-gb/src/stream.asm, crates/ldh-lower/src/stream.rs; [spikes/patterns.md](../../spikes/patterns.md) Errata 76, another placeholder): the ring on each ringed axis, the due list, the catch-up in the room B less the backlog, the tick's charges and H leaves, split where it ends, and the display-off tick's whole lines, with every figure taken from ldh-target's stream.rs; a `settile` or `clear_edits` of a streamed `edits` map queues a cell only while the ring holds it. The ROM keeps no landing list and makes no `camera_too_fast` check (a debug check), so a run the interpreter stops there is not one the oracle compares. A program showing such a map keeps the camera even where no code names it. The backend refuses what the interpreter stops: a camera over a `ram`, `double` or `cell 16` map past the hardware map. The oracle compares traces and the hardware tile map's bytes on a wide, a tall and a wide-and-tall map, an `edits` map with settiles in and out of the ring, a `clear_edits` and a scene that comes back, a map chosen from an array, a `goto` into a streamed map, and lines split across ticks (crates/ldh-oracle/tests/it/streamer.rs). Not built there: spawn points (▸ Spawn points in maps, leaf `wahleh`), and a move in a `cut`'s body, since `cut` is not lowered. **Superseded in part by Revision 591** (▸ Spawn points in maps): spawn points are built on the ROM.)

**Tile animation (`animtiles`)** (**Revision 5 (2026-11-08):** new; the meaning is 04 §7 ▸ Background tile animation). A runtime routine, like streaming: its schedule is `std`, run in phase 6 for each declaration the scene runs, in source order, and its writes go through the queue's own append and the shared shaping function, so the interpreter runs the same schedule and replays the same entries. Per declaration it keeps a countdown and a frame index, **2 bytes** in the scene union however many bases the declaration groups (counted in `budget --wram`). The scene's first tick writes frame 0 of every base and sets the countdown to N − o, the declaration's compile-time offset (04 §7 ▸ Background tile animation ▸ *Rate and offset*; **Revision 6 (2026-11-08, twelfth round 26):** the countdown started at N for every declaration, so all of them stepped together), which is the whole of the stagger at run time. Each tick it decrements the countdown; at zero it reloads N, advances the index modulo n, and, for each base in list order whose new frame is not the same kind as its last, appends **one visible-lane entry**: the base's first VRAM slot, length **16** for an 8×8 kind or **64** for a `cell 16` kind (its four tiles sit in consecutive slots), and the frame's bytes copied from ROM, charged `length + E` against B in the drain (21 or 69 at E = 5), so a group's step is one entry per base, all in the tick's commit group (**Revision 6:** a step was one entry). Tile data is shared by both background maps, so a `double` map's step needs no twin. Cost in the tick, an upper bound for `ldh budget --cycles` until `ldh measure` replaces it [I, from SM83 instruction timings, not measured]: the countdown ≈ 8 M-cycles per declaration per tick (`ld hl, n16` 3, `dec [hl]` 3, `jr nz` 2 taken); a step adds ≈ 40 M for the append's header and limit test plus ≈ 6 M per byte for the copy (`ld a,[hl+]` 2, `ld [de],a` 2, `inc de` 2), so ≈ 136 M for an 8×8 step and ≈ 424 M for a `cell 16` step, per base, plus a bank switch when the frames are banked; the drain's share is inside B. Which ticks step, and the worst one (the heaviest set of declarations that pairwise share ticks, 04 §7; **Revision 6:** was every declaration at once), are fixed at compile time, so the whole cost is static.

**Tile streaming** (**Revision 16 (2026-11-10, rulings ▸ Thirty-seventh round):** new; the meaning is 04 §7 ▸ Tile data under `seamless` and ▸ Sprite parts). One `std` routine, run last in phase 6, after the `animtiles` schedule, variable text and the canvas's trickle, serves both: it holds a list of (slot, ROM address) pairs still to copy, filled by a seamless scene change or by an assignment to a sprite's part, and each tick queues as many of them as its other writes leave room for, as 16-byte visible-lane entries. Spike S14 found the main loop's copy of each tile into the queue is most of the routine's cost (about 920 T a tile), which an entry naming a ROM source would save; not designed. `loading` and a sprite's `pending` read whether its list has entries for them. A tile already in the list is retargeted, not listed twice, so the screen never shows a look that was skipped.

**Maps and their storage** (04 §7): `ram` (a WRAM shadow, width × height bytes, for playfields; Sokoban's levels are 80 bytes each and only the current one is resident), `edits N` (ROM plus a log, for streamed maps), neither (ROM-only). The grid kernel reads cells from the shadow, never from VRAM.

**Spawn points in maps.** A legend entry `'w': floor spawn Walker` (the tile under the point, then what it spawns; an entry with no tile kind is D-LEGEND-NO-TILE, **Revision 52 (2026-11-14, rulings ▸ Eighty-second round 5, leaf `9qubaH`; a placeholder number):** this read `'w': spawn Walker`) in a map larger than the screen creates a spawn table with one state byte per point: *armed*, *live*, *spent*. The streamer arms a point when its column enters the activation band (2 tiles past the screen's right edge, specs X4) and spawns it; the runtime despawns an actor that falls 4 tiles behind the left edge and returns its point to *armed*; a `kill` by game code marks the point *spent*, so a squashed walker never respawns and a distance-removed one does (X4). That despawn is a kill without a `kill` statement, so a kind spawned from a streamed map's legend counts as killable for D-REF-ACROSS-WAIT ([03-types.md](03-types.md) ▸ Actor references; check m6). In a one-screen map every point spawns at scene start and nothing despawns, so a kind spawned only from one-screen legends is not killable on that account (**Revision 4 (2026-11-08, twelfth round 1):** every legend spawn counted, which blocked Sokoban's `grid.slide`; S4 G-1). The table's bytes are counted in `budget --wram` (review F14). **A legend spawn sets the actor's `pos` to its cell's top-left pixel** (ruled, rulings ▸ Twelfth round 27; S4 G23): the cell at column c, row r of a `cell S` map spawns at `(c × S, r × S)` in map pixels, which a `pos:` argument in the legend entry overrides, so a 16×16 actor in a `cell 8` map covers its cell and the three to its right and below. **A kind with a `cell` field, one that conforms to `Gridded` or the protocols beside it (`Pushable`, `Blocking`, each naming `cell: Cell`; ▸ `std.grid`), also gets `cell` set to the legend cell's grid coordinates**, `Cell(x: c, y: r)` counted from 0 at the map's top-left, the coordinates `props_at` and `tile_at` take, so a grid actor starts with `pos` and `cell` agreeing; the kind's declared default `cell` is overridden as its `pos` is, and a `cell:` argument in the legend entry overrides the legend's value as `pos:` does (**Revision 7 (2026-11-08, thirteenth round 4):** was "what a `Gridded` kind's `cell` receives stays G23's open half", which left a legend-placed crate's `cell` at its default, out of step with its picture). (**Revision 51 (2026-11-14, review rv74 F1, F7 and F8, leaf `x8F39B`):** built in the interpreter (crates/ldh-interp/src/legend.rs): the defaults, then `pos`, then `cell` where the kind's `cell` is std.grid's `Cell`, then the legend entry's arguments, which the checker types as a spawn statement's (12 Revision 68; they were D-CHECKER-GAP); a full `recycle` pool replaces its oldest member, in legend order (04 §3 ▸ Recycling pools), where the first cut dropped the spawn. The streamer is not built, so a map larger than the screen stops the run as Unsupported at its legend spawns rather than making every point at the start; a map taller than the screen counts as larger, which this paragraph's columns and band do not settle. **Superseded by Revision 565:** the streamer is built, and only a taller map stops.) (**Revision 330 (2026-11-15, leaf `6YbD35`):** a legend entry that spawns a kind with no `in <pool>` makes the kind's one actor, so its character on more than one cell of the map is D-LEGEND-SPAWN-SINGLE (08 Revision 331), with a pool as the remedy; every cell past the first made nothing, silently.) (**Revision 400 (2026-11-15, review rv123 F2, leaf `EAPOna`):** the cells are counted per kind, across every legend entry that spawns it with no pool (08 Revision 401): two entries of one kind, each on one cell, fill the one slot too.) (**Revision 565 (2026-11-16, leaf `2fr9u5`; a placeholder number; applied provisionally, not yet ruled by Ben):** the streamer's points are built in the interpreter (crates/ldh-interp/src/stream.rs), with these readings. **The activation band** is the screen widened by 2 tiles on *each* side, and a point spawns when its cell enters it as the camera moves, from either side: specs ▸ 6 X4 has a walker removed by distance reappear "when the camera returns", which a band past the right edge alone never gives a camera coming back from the right. A point spawns on entering, not while in the band, so one whose actor wandered off and was despawned while its cell stays in view waits for the cell to leave and come back. At the scene's start the band at camera 0 is entered, so its points are made by the start and live in the first tick, as a one-screen map's are; later points spawn in phase 5 after its kills, live from the next tick as a spawn statement's are, the points entering in one tick in legend order. A cell is in the band when its span of pixels overlaps it; an actor is despawned when its right edge is 4 tiles or more behind the screen's left edge (wholly off screen), in phase 5 with the tick's kills, its trails aborted and `finally` run; a `kill` spends the point, a recycling spawn that replaces the actor arms it again, and a full pool makes nothing and leaves it armed. A scene start makes a new table, every point armed. Positions are whole pixels, fractions floored. Despawning an actor far past the right edge, and a map taller than the screen, which still stops at its legend spawns, are [question 728](11-answered-questions.md#728-what-the-camera-streamer-does-on-the-axes-05-leaves-open-a-taller-map-and-the-screens-right-side-found-2026-11-16-leaf-2fr9u5)'s. A `ram` map wider than the screen with legend spawns stops as Unsupported, since the streamer does not run `ram` maps yet (question 80 (4)). The checker still does not count a kind spawned from a streamed legend as killable for D-REF-ACROSS-WAIT (crates/ldh-check effects/refwait.rs, a missed check), so a reference held across a wait to an actor the streamer despawns is caught at run time, by the dead-actor debug check. **Superseded in part by Revision 568:** the band and the despawn line lie on every scrolled axis and both its sides, and a taller map's points stream.) (**Revision 568 (2026-11-16, rulings ▸ Ninety-ninth round 1, question 728, leaf `bYN2dj`):** the activation band and the despawn line exist on every axis the map scrolls on (is larger than the screen along), on both sides: a point spawns as its cell enters the screen widened by 2 tiles on each side of each scrolled axis, and an actor from a spawn point is despawned once wholly 4 tiles or more past the left, right, top or bottom edge on a scrolled axis (on `dmg`, its right edge at or before camera.x − 32 or its left edge at or past camera.x + 192, and likewise camera.y − 32 and camera.y + 176), so a leftward run no longer piles walkers up in their pool. An axis the map does not scroll on has neither: every position on it is in the band, and nothing despawns along it. A map taller than the screen, or both wider and taller, streams its points as a wider one does (its Unsupported stop is gone; legend.rs). The rest of Revision 565 stands, its note on D-REF-ACROSS-WAIT included, which taller maps let more programs reach.) (**Revision 591 (2026-11-19, leaf `wahleh`; a placeholder number):** built on the ROM as the interpreter has it, no rule changed (crates/ldh-lower/src/points.rs, crates/ldh-gb/src/points.{rs,asm}; [spikes/patterns.md](../../spikes/patterns.md) Errata 80, another placeholder): each scene option showing a map larger than the screen with legend spawns, ringed or not, carries a table of its points, each with its cell's band as the camera positions that hold it and its kind's despawn line as two offsets from the camera, both from ldh-target's stream.rs (`band_span`, `despawn_reach`, which its `in_band` and `despawns` now read), and a state of 3 bytes a point, its actor's slot and the generation it saw, in the program word `wPoints`. The scene's start arms every point and makes those in the band at camera (0, 0), live at once; phase 5 kills the despawned before its kills apply and makes the points entering the band after, live from the next tick; a point whose actor a `kill` freed is spent when phase 5 next looks, which nothing can tell from the interpreter's spending it as the slot is freed. Such a program keeps the camera even where no code names it, and the despawn counts as a way an actor ends for the backend's stored references. The backend refuses what it does not build: points in a `ram` map (which the interpreter stops too), points that can fill a `recycle` pool (more than its slots; the ROM does not build the replacement), more than 80 points in a map, and a legend `cell` past `Cell`'s range, which the interpreter stops only when such a point spawns. The oracle compares traces on a wide ringed map scrolled both ways and a tall unringed one chosen from an array (crates/ldh-oracle/tests/it/spawns.rs).)

**Save/SRAM.** **The save RAM holds a tagged format, not a fixed struct** (**Revision 690 (2026-11-19, rulings ▸ Hundred-seventh round 5, leaf `YIZDr7`):** this read "The `saved` record is laid out by the compiler, prefixed by a magic, an edition number and a 16-bit checksum; the copy in and out of SRAM is `std.hw`; `save` and `restore` are `std` procs over it"; Ben ruled a tagged format, one `.sav` shared by the interpreter and the ROM, and the record details are the integrator's provisional ones, put to Ben in handoff 57). One definition, crates/ldh-ir/src/sav.rs, gives the format, which the interpreter's save memory holds byte for byte (ldh-interp save.rs) and the ROM's save code writes (ldh-gb saves.asm; patterns.md Errata 121), so a slot either executor saves is the same bytes: in the save RAM's first 8 KiB bank (MBC5 RAM bank 0 at `$A000`; a 32 KiB save RAM's other banks are unused, [question 771](11-open-questions.md)), a **header**: the magic `LDHS`, the format's edition (1), the slot count, the stride (each slot's bytes, little-endian) and a 16-bit checksum per slot (0 for a slot with no save); then the **slots**, one stride apart, each a run of **records**: a 2-byte tag, a 2-byte length (always two bytes, so a value may pass 255) and the value bytes, ending with tag 0. A `saved` var's **tag** is a 16-bit hash (FNV-1a folded, never 0) of its name and its type's form, a record's fields, an enum's members and a union's variants with their payloads spelled out (`Shape(Dot,Box{w:u8,h:u8})`), so a var whose type changes is never read as its new type; its **value bytes** are its layout image, the bytes its WRAM copy holds (06 ▸ Data layout: scalars little-endian, a vector's x then y, a record's fields and an array's elements in order, a union's tag then its largest payload, zero past the variant's fields) (**Revision 751 (2026-11-19, leaf `deEv0H`):** a union's value bytes are its layout image and its type form spells its variants; a `saved` union was refused on the ROM and kept beside the image by the interpreter, [question 772](11-open-questions.md); patterns.md Errata 173). Records follow the `saved` vars' declaration order. A slot's **checksum** is its stride's bytes summed into 16 bits from `$4C48`, a sum of 0 taken as 1. `save(slot)` first starts the header over when it is not this build's (magic, edition, slot count and stride), every checksum 0; `restore` and `has_save` read the slot under the header's own layout, so a save made by another build still restores: `restore` copies each record whose tag and length it knows into its var and skips the rest (a var with no record keeps its value), so adding or removing a `saved` var keeps the others' saves. A slot holds a good save when the header has this format's magic and edition, the slot is within its count and the first bank, and its checksum is its region's; `restore` of any other slot is false and writes nothing, as `has_save` is false. **The slot count is the build's**: the stride is its records and the end tag, and the slots what the bank leaves after the 8 header bytes, each taking its stride and two checksum bytes, at most 255 ([question 770](11-open-questions.md)); a `save` to a slot past the count saves nothing, and `restore` and `has_save` of it are false. A save record bigger than the bank, two `saved` vars whose tags collide, and on the ROM a `saved` var holding a text (which has no ROM layout yet; the interpreter keeps it beside the image for its run, [question 772](11-open-questions.md)) are refused by name (**Revision 763 (2026-11-19, review rv165 F3, leaf `zugCq9`):** two `saved` vars whose tags collide are refused by the checker, D-SAVED-TAG-CLASH (08 Revision 762), so neither executor runs the program; only the ROM build refused them, and the interpreter restored each var of the tag from the last record of it). The tags exist only in SRAM and the `.sav`; a `saved` var costs no WRAM beyond its own. `has_save(slot)` is a read, a `bool` legal in any expression (`if has_save(0) { … }`). **A slot is a `u8`**: `save(slot: u8)`, `restore(slot: u8) -> bool` (true when the slot held a good save) and `has_save(slot: u8) -> bool` (**Revision 43 (2026-11-13, rulings ▸ Sixty-seventh round 4 (3), leaf `Gq9lnJ`):** the slot's type was unstated, and the elaborator left all three untyped). `game { sram: 8192 }` picks the cartridge type: a byte count from the sizes the cartridge offers, 8192 or 32768 (MBC5's one 8 KiB bank or four), any other D-SRAM-SIZE. The slot count is the build's (above; Revision 690: this read "Slot count is a game constant", and no setting declared one). **A `rom: 32k` cartridge has no save RAM**, so under it an `sram:`, a `saved` var and a call of `save`, `restore` or `has_save` are D-NO-SAVE-RAM, and the header names RAM only for a program that declares `sram:` (06 ▸ Banking ▸ Two cartridge layouts; **Revision 579 (2026-11-19, rulings ▸ Eighty-fourth round 6, leaf `U88aro`)**). **A game that saves declares its save RAM**: under MBC5, a `saved` var or a call of `save`, `restore` or `has_save` in a game whose manifest declares no `sram:` is D-SAVE-NEEDS-SRAM, so save RAM is always an explicit choice that matches the board; **a program with no `game` at all that saves is refused the same way**, at the first place that saves, and the music app's block in 05-kernel-sequencer declares `game Music { target: dmg, edition: 1, sram: 8192 }` (**Revision 583 (2026-11-19, review rv146 F1, leaf `bhC79R`)**) (**Revision 580 (2026-11-19, ruled by Ben, rulings ▸ Hundred-second round 1, [question 733](11-answered-questions.md); leaf `U88aro`; placeholder numbers)**). (**Revision 34 (2026-11-10, rulings ▸ Forty-second round 2 and 3, questions 128 and 129, leaf `w4WHxs`):** this read `game { sram: 8k }`, which does not lex, and called `has_save` a proc, which 03 ▸ Where a proc may be called would make D-PROC-IN-EXPRESSION in an `if`.)

**Link.** Outside edition 1 (ruled); the sketch in 04 §10 and the backlog entry.

**Math tables.** `SIN`, `ATAN`, `rand` as defined in 04 §6, emitted from `ldh-tables`; `sqrt` is absent (nothing in the corpus used it; backlog). **Beside `aim`, two built-ins in byte angles** (**Revision 18 (2026-11-10, rulings ▸ Twenty-sixth round 2, S4 gap G43; leaf `MtMvWz`):** new; the meaning is 04 §6 ▸ Byte angles): **`angle_of(v: vel2) -> u8`**, the `ATAN` lookup `aim` makes, about 350 M-cycles (one 16-bit divide, which S7 measured at 260 M for a `u16 / u8`, and a table read) (**Revision 33 (2026-11-10, review rv12 L5, leaf `W60lgB`):** that divide is the wrong one: `ldh-tables`' `atan2_byte` divides `min << 8`, a 24-bit dividend for a 16-bit `min`, by `max`, a 16-bit divisor, which S7 did not measure, so the 350 M is unsupported and likely low until the backend measures its divide); and **`rotated(v: vel2, by: u8) -> vel2`**, two `SIN` reads and four `fx × fx` products, about 600 M, or about 300 M where a component is the constant 0 and its products fold [I: from `spikes/patterns.md`'s rows, as [05-kernel-shmup.md](05-kernel-shmup.md) ▸ Cost composes them, about 150 M a product; not measured; ±40%]. Both are pure and run in the interpreter from the same tables. **`sin(a: u8) -> fx` and `cos(a: u8) -> fx`** take a byte angle too (04 §6 ▸ Byte angles) and give the `SIN` table's entry, read directly as `fx` (04 §6) (**Revision 38 (2026-11-12, the integrator's call, 2026-11-12, leaf `Gq9lnJ`):** the parameter was unstated, and the elaborator typed it a `u8` already; the result is 04's. The two-argument `sin(x, 32)` that 04 §7's band examples and 05-kernel-racer's `wave_at` write is not this signature and is not designed.) **`sin` keeps this one signature**: a period is the angle's scale, `sin(x, period)` written `sin(x *% (256 / period))` in the `u8` form, a wrapping product, so the angle turns round as the period repeats: a period of 32 over a `u8` `x` is `sin(x *% 8)`, and over a `u16` `i` is `sin((i << 3) as! u8)` (**Revision 45 (2026-11-13, review rv58, leaf `inIzx6`):** this taught `sin(x * (256 / period))`, whose checked `x * 8` stops the interpreter for `x` of 32 or more, a debug check, 04 §6), and `sin(i, 32)` is D-ARG-COUNT (**Revision 44 (2026-11-13, rulings ▸ Sixty-seventh round 4 (2)):** 04 §7's example, `std.bands`' `wave_at` and the help pages are rewritten so).

**Hardware access.** The raw registers live in `std.hw.gb.reg` and a file reaches them with `use std.hw.gb.reg` (each file its own: a `use` in another file of the game does not reach it, and `reg.scx` there is D-UNKNOWN-NAME with the `use` as its fix; **Revision 47 (2026-11-13, rulings ▸ Seventieth round 1, leaf `kHNYWZ`):** a `use` in one file reached every file; 03 ▸ Scopes and names); then `reg.scx` etc. are `u8` lvalues, and writing one outside a raster band or `asm` is W-RAW-REGISTER ("the raster schedule may overwrite this; declare a band"). A build for a target other than `dmg` that uses one is D-TARGET-ONLY (**Revision 4 (2026-11-08, twelfth round 20, R1):** `reg.*` was in scope in every program). **The registers are Pan Docs' I/O registers, each named in lowercase and each a `u8` place** (**Revision 42 (2026-11-13, rulings ▸ Sixty-seventh round 4 (1), leaf `Gq9lnJ`):** new; this said "`reg.scx` etc." and no list existed, so `reg.scx` had no type in the elaborator). ldh-std embeds the module as the block below, byte for byte (`crates/ldh-std/std/reg.ldh`; `crates/ldh-std/tests/it/design_blocks.rs`): each `var` is the register at the address its comment gives, which the compiler places there and never in RAM, so `reg.scx = 4` writes $FF43. **Each register's address and access come from a toolchain table, not from syntax** (**Revision 46 (2026-11-13, rulings ▸ Sixty-ninth round 1, leaf `QVyhHC`):** new; the addresses were in the comments alone, and `reg.ly = 0` was accepted): `crates/ldh-std/src/reg.rs` ▸ `REGISTERS` gives each register's name, address and access, held to this block by `crates/ldh-std/tests/it/registers.rs` (the same names in the same order, each comment's address the table's); the typed AST names a register `Name::Register`, an index into that table, never a global in RAM, and the backend reads its address there. The access is one of four (**Revision 48 (2026-11-13, rulings ▸ Seventieth round 3, leaf `kHNYWZ`):** write-only is new; it was one of three, and the five registers below were read-write). **Read-only**: LY alone, which the LCD sets; a write to it, whether assigned (`reg.ly = 0`), compound assigned (`reg.ly += 1`) or lent `inout` (`bump(&reg.ly)`), and through a name `use std.hw.gb.reg { ly }` brought, is D-BUILTIN-READONLY, `reg.ly is read-only; the runtime sets it`; reading it is legal. **Write-clears**: DIV, which any write sets to 0, whatever is written; it stays writable. **Write-only**: NR13, NR23 and NR33 (a voice's period low byte) and NR31 and NR41 (a length timer's initial value), which read back $FF whatever was written [V Pan Docs ▸ Audio Registers]; a read of one is D-REGISTER-WRITE-ONLY, `reg.nr13 reads back $FF`, remedy `keep the value you wrote in a var of its own`, wherever its value is used: as a value, in a comparison or an operand, in a compound assignment (`reg.nr13 += 1`, which reads before it writes) and lent `inout` (the callee reads it), and through a name `use std.hw.gb.reg { nr13 }` brought. A plain write (`reg.nr13 = 0x80`) is legal. **Read-write**: every other register, including those with only some read-only bits (STAT's mode and coincidence bits 0–2, NR52's voice flags 0–3), since a program writes their other bits, and those with only some write-only bits (NR11, NR14, NR21, NR24, NR34 and NR44: the length and trigger bits), since their other bits read back what was written. A declared-address syntax, for std or for games, was declined for edition 1. A register the module lacks is D-UNKNOWN-NAME, `reg.nosuch is not declared`. Interrupt flag IF is `reg.iflag`, since `if` is a reserved word. Left out, each owned by something a game must not fight: P1 ($FF00; the tick latches the pad once, 04 §3, and a game reads `held`, `pressed` and `released`), SB and SC ($FF01–$FF02; serial is the link, parked, which arrives as `std.hw.gb.link`), DMA ($FF46; the runtime's OAM copy, phase 6, which must run from HRAM), the wave pattern RAM ($FF30–$FF3F; sixteen bytes, not one register, and `std.sound`'s `cells`), the boot ROM's switch ($FF50; written once, before the game), and every CGB-only register (VBK, KEY1, the HDMA registers, RP, the CGB palette ports BCPS, BCPD, OCPS and OCPD, OPRI and SVBK), since a build for any target but `dmg` that uses `reg` is D-TARGET-ONLY above, so none could be reached.

```ldh
// std.hw.gb.reg: the DMG's I/O registers (Pan Docs), each a u8 place at its address.
var div: u8      // $FF04 the divider: counts up at 16384 Hz; any write clears it
var tima: u8     // $FF05 the timer's counter
var tma: u8      // $FF06 the timer's modulo: TIMA's value after it overflows
var tac: u8      // $FF07 the timer's control
var iflag: u8    // $FF0F IF, the interrupts requested
var nr10: u8     // $FF10 pulse 1: sweep
var nr11: u8     // $FF11 pulse 1: duty and length
var nr12: u8     // $FF12 pulse 1: envelope
var nr13: u8     // $FF13 pulse 1: period, low byte
var nr14: u8     // $FF14 pulse 1: period high bits, length enable, trigger
var nr21: u8     // $FF16 pulse 2: duty and length
var nr22: u8     // $FF17 pulse 2: envelope
var nr23: u8     // $FF18 pulse 2: period, low byte
var nr24: u8     // $FF19 pulse 2: period high bits, length enable, trigger
var nr30: u8     // $FF1A wave: on or off
var nr31: u8     // $FF1B wave: length
var nr32: u8     // $FF1C wave: level
var nr33: u8     // $FF1D wave: period, low byte
var nr34: u8     // $FF1E wave: period high bits, length enable, trigger
var nr41: u8     // $FF20 noise: length
var nr42: u8     // $FF21 noise: envelope
var nr43: u8     // $FF22 noise: frequency and width
var nr44: u8     // $FF23 noise: length enable, trigger
var nr50: u8     // $FF24 master volume
var nr51: u8     // $FF25 panning
var nr52: u8     // $FF26 sound on or off, and which voices are on
var lcdc: u8     // $FF40 LCD control
var stat: u8     // $FF41 LCD status
var scy: u8      // $FF42 background scroll y
var scx: u8      // $FF43 background scroll x
var ly: u8       // $FF44 the line being drawn; read only
var lyc: u8      // $FF45 the line STAT compares LY with
var bgp: u8      // $FF47 the background palette
var obp0: u8     // $FF48 object palette 0
var obp1: u8     // $FF49 object palette 1
var wy: u8       // $FF4A the window's y
var wx: u8       // $FF4B the window's x, plus 7
var ie: u8       // $FFFF the interrupts enabled
```

## The runtime services written in LoadHigh

**HUD and window.** `hud top N` / `hud bottom N` declared on a scene reserve N rows. Both use the hardware window: bottom is the window at WY = 144 − 8N; **top is the window at WY = 0, WX = 7, hidden from line 8N by an LYC entry at line 8N − 1 whose write lands in that line's HBlank** (ruled, rulings ▸ Third round 2; check C4): the STAT handler fires at the start of line 8N − 1, busy-waits on STAT's mode bits for mode 0, then writes WX = 167 (any value ≥ 167 hides the window without touching LCDC, which Pan Docs ▸ Window recommends over clearing the window bit mid-frame [V, as quoted in the check]) and LCDC with OBJ on (sprites are disabled above the split so they don't draw over the HUD; LCDC bit 1 may be toggled mid-frame [V ▸ LCDC]). Both values are loaded into registers before the wait, the LCDC one as `rLCDC | OBJ` read from the register so that a `double` scene's map bit survives the split (second check K3), so the two stores take 9 M-cycles after mode 0 is seen [I: `ld a,c` 1 + `ldh` 3 + `ld a,b` 1 + `ldh` 3, plus up to 8 for the poll's granularity]; with objects off above the split and the window on, line 8N − 1's mode 3 is at most 172 + 7 + 6 = 185 dots, so its HBlank is at least 456 − 80 − 185 = 191 dots ≈ 48 M-cycles [I from Pan Docs ▸ Rendering's figures], and the writes land with room to spare. The busy-wait costs the tick at most one line, ≈ 114 M-cycles, charged by `ldh budget`; a chained mode-0 interrupt would avoid it but needs a STAT rewrite, which on DMG raises a spurious STAT interrupt [V Pan Docs ▸ STAT, as cited in the check], so edition 1 busy-waits. The VBlank handler restores WX = 7, the LCDC shadow (window on, OBJ off) and LYC = 8N − 1 every frame from the register shadows (04 §7). **The window's line counter advances only on lines where the window is drawn** [V review, Pan Docs ▸ Window], and a window hidden by WX is not drawn, so when a top HUD and a message box share a frame, the box's rows are laid out in the window map *after* the HUD's N rows, and the compiler places them; an author never sees the counter. `messages rows R at row Y` declares the box; `say` and `dialog` draw into it. A second window segment is a top HUD's declared overlay, `hud top N overlay A..B` (04 §7 ▸ `hud`): an LYC entry at line 8A − 1 whose HBlank write sets WX back to 7, and, unless B is the screen's last row plus one, one at line 8B − 1 that writes WX = 167 again, so the window shows rows A to B − 1 and no more; its rows sit in the window map after the HUD's and before the box's (**Revision 62 (2026-11-15, rulings ▸ Eighty-ninth round 1, [question 570](11-answered-questions.md) (c), leaf `loFQuH`):** was "an LYC entry at line 8r − 1" for each row a text named below the HUD, with no entry ending it, so the window would have shown to the screen's bottom). The split schedule is built by the compiler from the scene's HUD, window and `raster` declarations together.
> **Revision 2 (2026-11-07).** Revision 1 fired the split at line 8N and cleared LCDC's window bit from the table-driven handler, whose write lands 28–33 M-cycles after the request against the 20 M-cycle mode 2 of that line, so the window would have ended mid-line (check C4). Ruled and corrected above.

**Raster bands.** A band is declared `raster road scroll.x { … }` (rulings ▸ Twelfth round 20, R3); on the `dmg` target `scroll.x` is SCX and `scroll.y` SCY. A scene's schedule is the bands its `raster NAME` settings name (04 §7 ▸ A scene shows a band by naming it; **Revision 18:** the schedule was "per-scene" with nothing saying which scene ran which band). One STAT handler driven by a per-scene schedule: for a band that is constant per frame, one LYC entry; for a band that varies per line (`curve[line]`, a table indexed by the scanline; **Revision 49 (2026-11-13, rulings ▸ Seventy-ninth round 1):** this read `road[line]` under a band named `road`, which indexes the band itself and is D-TYPE-MISMATCH), a 144-byte table in WRAM double-buffered and filled in phase 6 by a LoadHigh `std` proc (the fill is a table copy or a `sin` lookup per line, never open arithmetic: D-BAND-NOT-TABLE), with the handler doing one `ld a,[hl+]; ldh [rSCX],a` per line. The write must land in mode 0 or the following mode 2 (SCX is latched at the start of mode 3 [V raster/S:31, citing Pan Docs ▸ Scrolling]); the handler's worst case against the shortest mode 0 (87 dots ≈ 22 M-cycles [V Pan Docs ▸ Rendering]) is spike S3(c)'s measurement, and its per-line cost is charged to the tick budget ([06-compilation.md](06-compilation.md) ▸ Budgets).

**Text and font.** A built-in fixed 8×8 font (ASCII 32–126 plus named symbols; [09-assets.md](09-assets.md) ▸ Fonts), which `game { font: NAME }` replaces with another fixed font, and any number of declared fonts, `font talk variable from "assets/fonts/talk.yaff"` (**Revision 12 (2026-11-09):** was "plus `♥ ● ▼ ▶`, replaceable by `font name from "file.png"`"). `text` in a fixed font queues tile writes; `center(t: text, row: u8)` with no result, the row a background row (**Revision 36 (2026-11-11, rulings ▸ Forty-fourth round 3, [question 161](11-open-questions.md), leaf `Jo0dxB`):** was `center(t, row)`, untyped, its result unstated); `blit(picture, col: u8, row: u8)` with no result, writing the picture's tile numbers into the background from that tile cell (04 ▸ 8) (**Revision 40 (2026-11-13, the integrator's call, 2026-11-12, leaf `Gq9lnJ`):** the column and row were untyped; `u8` as `center`'s row, which every use in the corpus already passes or casts to (`1 + (i as u8) * 6`); both checkers count and type the arguments); `clear(layer)`, where a layer is `bg` or `fixed` (was `win`; rulings ▸ Twelfth round 20, R4); `say` word-wraps into the declared message box and waits for A with the ▼ glyph; `dialog pages choice […]` as in the bake-off's common runtime. Typing speed is a game-level constant in ticks per letter (its spelling is not yet fixed), which `speed N` or `speed max` overrides per statement (rulings ▸ Twenty-first round 2). (**Revision 53 (2026-11-14, leaf `OJJ2C7`):** the interpreter runs `say` and `dialog` in the game font with a default of 2 ticks a letter, the bake-off spec's, the box's rows holding 18 glyphs from column 1, ▼ in column 19 of its last row, and a text longer than the box paging on A ([question 495](11-open-questions.md)); a `dialog`'s choice is the box's last row as a horizontal menu ([question 498](11-open-questions.md)).) (**Revision 61 (2026-11-14, rulings ▸ Eighty-seventh round 1 and 3, leaf `PlcIYD`):** Revision 53's readings are ruled as built ([questions 495 and 498](11-answered-questions.md)); the box's text is 144 px wide, so L-WORD-WIDER-THAN-BOX names 144; ldh-check types a `dialog`'s `choice` as a list of texts, a list literal's items each a text (D-TYPE-MISMATCH otherwise).)
- **Variable fonts** (**Revision 12**; the meaning is 04 §7 ▸ Fonts in text). The layout is `std`, so the interpreter and the ROM run one code: per letter it looks up the glyph's width and 8 rows in ROM (09 ▸ Fonts ▸ Subsetting and numbering decodes the string), ORs them into the owned tiles' WRAM render buffer at the pen's pixel offset with the masking `gbcli help fonts` states, advances the pen by the width, and queues each tile the letter touched as one 16-byte visible-lane entry, through the queue's own append and the shared shaping function, as `animtiles` does. A text's owned tiles are blanked and their map entries written once, when its draw starts (one entry of ⌈w ÷ 8⌉ bytes per row). The draw's schedule (a letter every N ticks, or at most k tiles per tick under `max`) is a countdown and a pen position in the drawing trail's frame, so a frozen trail freezes its draw. `say` in a variable box font is the same routine with wrapping and the ▼ wait; the box's rows × 20 tiles are its own for the scene's life. Pixel-for-pixel agreement with `gbcli font FILE --sample TEXT` is a `std` test.
- **Line breaking** (**Revision 12**; the response ▸ Punctuation, adopted). `say` and `dialog` wrap with a small table of break classes, a subset of Unicode's line-breaking algorithm (UAX #14) with the minimal Japanese kinsoku rule, kept in **`ldh-tables`** so that the interpreter, the compiler (literal strings, wrapped at compile time) and the ROM's `std` code (templates with holes, wrapped at run time) break identically and the oracle can compare them:

  | class | characters | rule |
  |---|---|---|
  | closing | `. , ; : ! ? ) ] » ” ’ …`, `。 、 」 』 ）`, and the small kana `ぁ ぃ ぅ ぇ ぉ っ ゃ ゅ ょ ゎ ァ ィ ゥ ェ ォ ッ ャ ュ ョ ヮ ヵ ヶ` and `ー` | never starts a line |
  | opening | `( [ « “ ‘ ¿ ¡`, `「 『 （` | never ends a line |
  | space | U+0020, U+3000 (the ideographic space; **Revision 13**) | a break opportunity, dropped at the line's end |
  | no-break space | U+00A0, U+202F (the narrow one French uses before `; : ! ?` and inside `« »`) | never a break |
  | dash | `- – —` | a break after, not before |
  | CJK | kana and kanji (U+3040–U+30FF, U+4E00–U+9FFF) | a break between any two, unless the closing or opening rule forbids it |
  | other | everything else | breaks only at spaces |

  A line ends at the last opportunity whose text fits the box's width (160 px; a variable font's glyphs by their widths, a fixed font's 8 px each). A word wider than the box breaks after the last glyph that fits (**Revision 13:** was "at the box's edge", which did not say glyph or tile), with the lint **L-WORD-WIDER-THAN-BOX** rather than an error. There are no automatic smart quotes: a string holds exactly what was typed.

  **How classes combine (Revision 13, 2026-11-09;** rulings ▸ Twenty-eighth round 7, open question 33). The table above gives each class's rule; this one gives every pair, so the three implementations agree to the character. For two characters with nothing between them, the row is the character before the candidate break and the column the one after; **B** is a break opportunity and **–** is none:

  | before ↓ / after → | closing | opening | no-break space | dash | CJK | other |
  |---|---|---|---|---|---|---|
  | closing | – | B | – | – | B | – |
  | opening | – | – | – | – | – | – |
  | no-break space | – | – | – | – | – | – |
  | dash | – | B | – | – | B | B |
  | CJK | – | B | – | – | B | B |
  | other | – | – | – | – | B | – |

  So a CJK character next to an `other` one is a break in either order (`日本|Game`), a dash followed by a closing character is not (`—.`), and Latin letters, digits and closing punctuation with no space between them do not break (`3.14`, `a,b`, `f(x)`), though a hyphen does (`well-|known`). (Corrected 2026-11-09: this said Latin text with no space in it never breaks, which the table's dash row contradicts; the table stands.) A run of spaces at the very start of a text is not an opportunity, having nothing before it; a run at its end is one, so trailing spaces never take a line of their own. A forced break keeps at least one glyph, and a dropped run's width does not count toward whether the line fits. [I: these three are the implementer's, `ldh-tables` ▸ `wrap`, for Ben to overrule.]

  **Spaces.** A run of one or more `space` characters between a character X and a character Y is a break opportunity unless X is `opening` or Y is `closing` or `dash`, whatever the pair table says for X and Y. So the space in `( word` is not an opportunity, since taking it would leave the opening character at the line's end. Taking the opportunity drops the whole run: the line ends with X and the next starts with Y. Spaces not at a taken break are drawn. [I: the ruling's answers cover one space; "the whole run" is the integrator's reading, for Ben to overrule.]

  **A word wider than the box.** When no opportunity on the line fits, the line ends after the last glyph that fits, whatever the two tables say about that position, and the lint fires. This is the only break the tables do not license.

  `ldh-tables` holds the pair function beside the classes (`break_class`); nothing else decides a break.

**Menus.** `menu` is a `std` task (04 §9): cursor glyph, wrap, axis, disabled indexes, `targets`, start index. Its cursor state is in the caller's frame. (**Revision 54 (2026-11-14, leaf `OJJ2C7`):** built in the interpreter as a frame on its trail, not as LoadHigh source, since no `std` module holds it yet; its layout and keys are [question 497](11-open-questions.md).) (**Revision 60 (2026-11-14, rulings ▸ Eighty-seventh round 3, leaf `PlcIYD`):** ruled as built ([question 497](11-answered-questions.md)), and before drawing, a menu blanks each row of the message box its items take, writing each such row whole, blank but for its items.) (**Revision 35 (2026-11-11, leaf `LbZ4Us`):** ldh-check types a menu's result as the built-in union `Choice`, holds its items and `say`'s text to `text`, refuses a `targets` list whose records lack `name: text` or `hp: u8` (D-TARGETS-SHAPE), and counts `center(t, row)`'s two arguments, `t` a `text`; `row`'s type is [question 161](11-open-questions.md).)

**Fades and flicker.** `fade in|out N` steps the palette *shadows* four times over N ticks, and each step is applied at that tick's VBlank with the rest of the frame (04 §7); `cut fade N` uses the same proc. (**Revision 55 (2026-11-14, leaf `OJJ2C7`):** the interpreter's `await fade` shifts the screen by the seamless fade's levels, ⌊3i ÷ N⌋ after its i-th tick, reading "four times" as four levels, ends in its N-th tick, and is reset by a scene start; the shift is not traced ([question 496](11-open-questions.md)).) (**Revision 59 (2026-11-14, rulings ▸ Eighty-seventh round 2, leaf `PlcIYD`):** ruled as built ([question 496](11-answered-questions.md)); the shift joins the trace record when the oracle reads the palettes (06 ▸ Trace format).) (**Revision 596 (2026-11-19, leaf `wvFel9`):** the ROM's fade, for `cut fade N`, steps the same levels: BGP, and OBP0 with sprites, take $E4 lightened by the shift, through 06 ▸ Interrupts step 2's register-shadow block (spikes/patterns.md Errata 81). A standalone `await fade` is not built on the ROM and is refused by name.) (**Revision 708 (2026-11-19, leaf `HHg8Nu`):** `goto X seamless fade N` steps the same shadows on the ROM: its fade out from the goto, and its fade in from the tick whose start finds the new scene landed, so each frame shows the shift the interpreter traces for its tick (spikes/patterns.md Errata 138).) **`bg.pal = NAME`** writes the background's palette shadow, BGP's on the `dmg` target, which the same VBlank step publishes (04 §7 ▸ The background's palette; **Revision 18:** new). The shade map of each declared `palette`, the BGP byte, is the asset pipeline's (09 ▸ Palettes); the write is a read of that byte from the palette's ROM description and a store to the shadow [I: a handful of instructions; not measured]. **Sprite cycling** is a scene declaration, `sprites cycle keep Ship` (04 §7 ▸ Sprites; **Revision 14 (2026-11-09, rulings ▸ Thirty-first round 2):** was `shmup.flicker()`, a call that rotated the OAM start index "when the interpreter's per-line count (or the static estimate) exceeds 10", which the two executors could not have computed alike): the phase-6 build places the kept kinds' actors first and the rest in the order of the shared cycle rule ([05-kernel-shmup.md](05-kernel-shmup.md) ▸ Sprite cycling).

**Sound.** A program plays the voices itself through `std.sound` ([05-kernel-sequencer.md](05-kernel-sequencer.md)): its calls write an image that the VBlank handler's sound step applies for each published tick. `music song` calls hUGEDriver's `hUGE_dosound` once per frame from the handler, after the sound step; the driver is linked only when the program declares a `song`. A scene's `voices` are the program's: the runtime sets the driver's mute mask for them at the scene's start and after every `music NAME`, since `hUGE_init` clears it, keeping the bits a running effect holds (04 §7a, Revision 32). `play` runs an effect, a tiny song of timed strikes on one or more voices, through the same image; it starts with the next published frame and holds the voices it uses for its length, the music keeping its time on the rest; a strike on a voice the scene owns is dropped. The interpreter runs `std.sound` like any LoadHigh and models `play` and `music` as events; the oracle compares the image as state, the events, and the sound step's register writes against `gbcli run --audio-log`. Sound output is gbcli's job. The normative text is [04-semantics.md](04-semantics.md) §7a. (**Revision 17 (2026-11-10, questions 74, 75 and 77):** replaces ▸ Audio glue, which had `play sfx` and `music song` both call `hUGE_dosound` and sfx play through the driver's routine channel; edition 1's three games use sfx only, and the song path is exercised by the std tests.)

## Kernels

A kernel is a module of records (configuration), procs (per-tick steps) and tasks (multi-tick flows). The author configures with a `const` record and calls steps from their own `every frame`; overriding means calling the parts. Nothing here is syntax. State the kernel updates is passed `inout` with `&` at the call site ([03-types.md](03-types.md) ▸ Callables), so every write is visible where it happens.

**A kernel is general; the app composes it** (rulings ▸ Eighty-fourth round 8; Ben: "Kernels should provide general functionality, which apps can compose however they see fit. The sequencer should be able to do much simpler and much more sophisticated things based on how the user calls into it"). A kernel holds the mechanism a family of programs shares, never one program's screens, words or user-interface rules; its shape (sizes, counts) is the caller's to choose where RAM allows. One example program's behavior belongs in that program. `std.sequencer` is the first kernel revised to this (leaf `V0CEwC`).

**A kernel grows from repeated need** (rulings ▸ Ninety-first round 2; **Revision 65 (2026-11-15):** new). A feature one game wants is written in that game; a kernel gains it only once other game implementations ask for something similar, and is iterated then. So the paper scroller carries its hero on a lift with its own line, `h.pos += l2.vel`, and std.platformer has no `ride` (round 1, question 599).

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

Written 2026-11-07 so that S1 (D6), S2 (gap 4) and S7 run one kernel instead of each inventing one; the interpreter runs this source and the compiler lowers it, so the oracle compares one program. **The model is the spec's, literally** (specs ▸ 3): Left or Right held adds `accel` up to `max_x`; neither brakes by `decel` to 0 (both held reads as neither, 04 §3 phase 1, so the "both brakes" case is gone; **Revision 4 (2026-11-08, twelfth round 16)**); gravity adds `gravity` up to `max_fall` every tick, grounded or not, so a standing hero sinks 0.25 px into the floor each tick and is snapped back, which is how the ground is found; a jump *replaces* that tick's gravity with `jump` (F2's arithmetic: 4 + 3.75 + … + 0.25 = 34); releasing A while `vel.y < release` sets `vel.y = release` (F3); one-way tiles stop a hero only when falling with its feet strictly above the tile's top before the move, as the body's `was_bottom < cell_start(r)` says (F8; corrected 2026-11-08: this said "at or above", which reads as `<=`, a mutant S2's oracle distinguishes); and the axes resolve separately, x first, each against the cells its leading edge enters. Hazards, pickups and the exit are found by overlap after both moves.

Counting conventions, which the spec leaves open and F4 pins: **coyote** frame *n* is the *n*th tick after the `step` that left the ground, and a press jumps on frames 1–6; **buffer**: a press is remembered on its own tick and the next 4, so it jumps on the first tick that starts grounded if it came at most 4 ticks before it (a bit-exact model of these bodies, run on the corpus map, gives F1 1.5, F2 34, F3 6.5, coyote frames 1–6 and F8 landing at y 16 [I: a scratch Python model of the bodies below, not repo tooling]).

**The one map read the kernel needs** (gap PG-1 below). Nothing in parts 3 and 4 reads a map cell, so the bodies use one built-in, recommended to sit beside `settile`:

- `props_at(m: map, cx: i16, cy: i16) -> TileProps`, a `fn`. It reads the cell's *current* tile (a `ram` map's shadow, so a `settile` earlier in the tick is seen and a collected coin is never reported twice; the ROM data for a map never written) and returns that tile's properties from its tileset's `tileprops` (09 ▸ Tile-kind properties). **A cell whose column is outside the map is `solid`** (the screen's sides are walls), **otherwise a cell whose row is outside it has no properties** (so a pit falls out). **`TileProps` is a built-in record of `bool` fields**: the five standard properties (`solid`, `oneway`, `hazard`, `pickup`, `exit`) and every name any tileset's `tileprops` declares, each false where the cell's tileset does not set it; a property it lacks is D-UNKNOWN-NAME with the nearest, `TileProps.sold is not declared; nearest: TileProps.solid` (**Revision 36 (2026-11-11, rulings ▸ Forty-fourth round 2, [question 160](11-open-questions.md), leaf `Jo0dxB`):** what `TileProps` held was not stated, and ldh-check left `props_at`'s result untyped).
- `tile_at(m: map, cx: i16, cy: i16)`, a `fn` beside `props_at` (ruled, rulings ▸ Twelfth round 8): the cell's current tile kind, of the map's tileset's type (03 ▸ Asset handles; `tile_at(level, 19, 11) == level_tiles.door_open`). A cell outside the map has no tile kind, so reading one is a precondition the interpreter checks (it stops), where `props_at` answers for it. The kernels need only `props_at`; `tile_at` is for authors and tests (S4 G6). (**Revision 41 (2026-11-13, leaf `Gq9lnJ`; a two-way door, queued for Ben):** through a handle (a `map` parameter, `Level.map`, the scene's `map`) the core-language elaborator types the result, and `settile`'s `tile`, by the one tileset every map the program declares shares, which is the only tileset any handle can hold; where the maps have several it stays an elaborator defect. Rulings ▸ Forty-eighth round 4's "untyped through a handle" stands for today's checker, whose walk runs before the handle analysis; the typed AST has no untyped value to leave there.)
- `settile(m: map, x: i16, y: i16, tile)`, the one form, writing the cell at column x, row y of `m`, counted as `tile_at`'s are: `tile` is a kind of the map's tileset, under `tile_at`'s rule (03 ▸ Asset handles), and the write goes to the map's shadow (`ram`) or edit log (`edits N`) and through the write queue (▸ Background). (**Revision 35 (2026-11-11, rulings ▸ Forty-third round 3, [question 149](11-open-questions.md); leaf `LbZ4Us`):** new here; `settile` was used throughout and its signature stated nowhere. The short form `settile(x, y, tile)` that the question offered was refused: every use in the design parts and the S4 programs passes the map. ldh-check counts and types the arguments of `tile_at`, `props_at` and `settile` (D-ARG-COUNT, D-TYPE-MISMATCH), types `tile_at`'s result and `settile`'s tile by the map's tileset where the call names a declared map, and leaves `props_at`'s result untyped until `TileProps` is stated, [question 160](11-open-questions.md).) `settile` has no result (**Revision 36 (2026-11-11, rulings ▸ Forty-fourth round 3, [question 161](11-open-questions.md), leaf `Jo0dxB`):** unstated; ldh-check types the call as a proc's missing result, and `props_at`'s as `TileProps`, above).
- `clear_edits(m: map)`, with no result: empties `edits` map `m`'s log, so each cell it held reads the map's data again and the log's room is free, as a new game wants its level back (**Revision 570 (2026-11-16, [question 730](11-answered-questions.md#730-when-a-maps-edits-log-is-cleared-found-2026-11-16-review-rv142-f2) (b), leaf `bYN2dj`; ruled by Ben 2026-11-19, rulings ▸ Hundred-first round 1):** new). Where the scene shows `m`, each cell it puts back is queued as a `settile` of the data's kind would be, in the order the cells were first logged, and one the ring does not hold is drawn from the data when its line comes in (▸ Camera and streaming); on a map the scene does not show it queues nothing (question 80 (3)). It writes the background, as `settile` does, so a `fn` may not call it (D-FN-IMPURE). A map with no `edits N` log has nothing to clear: D-MAP-NEEDS-STORAGE's kind (04 §7 ▸ Logic-readable maps, Revision 571), which ldh-check does not build, so the interpreter stops there, as at a `settile` on a map with neither `ram` nor `edits`. Built in ldh-check (builtins.rs, effects/local_calls.rs) and the interpreter (crates/ldh-interp/src/edits.rs); lowered (**Revision 581 (2026-11-19, leaf `2vvuni`):** for an `edits` map within the hardware map, with `settile` through its log and `tile_at` and `props_at` patched by it, [spikes/patterns.md](../../spikes/patterns.md) Errata 72, another placeholder; a map past the hardware map waits for the streamer, leaf `PScoJV`).
- `TileProps` is a record the compiler declares, one `bool` per property name in the program's `tileprops` declarations, always including `solid`, `oneway`, `hazard`, `pickup` and `exit`; a tileset that does not list a name has it false on every tile. Because it is an ordinary record read with `.solid`, it needs no tile-value type, so it does not wait on S4's G-4. On the ROM it is one flag byte per tile kind in a ROM table, and `.solid` is a bit test.

```ldh
// std.platformer, edition 1. Maps are `cell 8`; positions are px, speeds fx, cells i16.
let TILE_SHIFT: u8 = 3                       // 8 px cells (PG-4)

record Body {                                // the author's tuning, a top-level `let`
  accel: fx, decel: fx, max_x: fx,           // px/f² while held, px/f² braking, px/f cap
  gravity: fx, max_fall: fx,                 // px/f², px/f terminal
  jump: fx, release: fx,                     // vel.y on a jump; the rise a release cuts to
  coyote: u8, buffer: u8,                    // ticks of ledge grace, ticks a press is kept
  box_x: u8 = 2, box_y: u8 = 1,              // the hitbox inside the sprite: 12x15 bottom-centered in 16x16 (PG-2)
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
  if held.right {                            // phase 1 never reports Left and Right together (04 §3)
    vel.x += k.accel
    if vel.x > k.max_x { vel.x = k.max_x }
  } else if held.left {
    vel.x -= k.accel
    if vel.x < -k.max_x { vel.x = -k.max_x }
  } else if vel.x > 0 {                      // neither: brake to a stop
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
    if col_blocks(level, c, r0, r1, k) {
      pos.x = ceil(pos.x) - ((edge - cell_start(c) + 1) as px)   // last pixel just left of column c
      vel.x = 0
    }
  } else {
    let edge = box_left(pos, k)
    let c = cell_of(edge)
    if col_blocks(level, c, r0, r1, k) {
      pos.x = floor(pos.x) + ((cell_start(c + 1) - edge) as px)  // first pixel at column c + 1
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
    if row_blocks(level, r, c0, c1, from_above, k) {
      pos.y = ceil(pos.y) - ((edge - cell_start(r) + 1) as px)   // feet on row r's top
      vel.y = 0
      return true
    }
  } else if vel.y < 0 {
    let edge = box_top(pos, k)
    let r = cell_of(edge)
    if row_blocks(level, r, c0, c1, false, k) {          // a ceiling; one-way tiles let a rise through
      pos.y = floor(pos.y) + ((cell_start(r + 1) - edge) as px)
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
  while r <= r1 max span_cells(k.box_h) {    // bounds from the declared hitbox (PG-4)
    touch_row(&body, &hit, level, r, c0, c1, k)
    r += 1
  }
  return hit
}

proc touch_row(inout body: State, inout hit: Hit, level: map, r: i16, c0: i16, c1: i16, k: Body) {
  var c = c0
  while c <= c1 max span_cells(k.box_w) {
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

fn col_blocks(m: map, c: i16, r0: i16, r1: i16, k: Body) -> bool {
  var r = r0
  while r <= r1 max span_cells(k.box_h) {
    if props_at(m, c, r).solid { return true }
    r += 1
  }
  return false
}

fn row_blocks(m: map, r: i16, c0: i16, c1: i16, ledges: bool, k: Body) -> bool {
  var c = c0
  while c <= c1 max span_cells(k.box_w) {
    let p = props_at(m, c, r)
    if p.solid || (ledges && p.oneway) { return true }
    c += 1
  }
  return false
}

// The hitbox's first and last pixel on each axis: a box whose top is at y 120.25 covers pixel 136.
fn box_left(pos: v2, k: Body) -> i16 { return (pos.x as i16) + (k.box_x as i16) }
fn box_right(pos: v2, k: Body) -> i16 { return (ceil(pos.x) as i16) + (k.box_x as i16) + (k.box_w as i16) - 1 }
fn box_top(pos: v2, k: Body) -> i16 { return (pos.y as i16) + (k.box_y as i16) }
fn box_bottom(pos: v2, k: Body) -> i16 { return (ceil(pos.y) as i16) + (k.box_y as i16) + (k.box_h as i16) - 1 }
fn cell_of(p: i16) -> i16 { return p >> TILE_SHIFT }       // floor(p / 8), negatives too
fn cell_start(c: i16) -> i16 { return c << TILE_SHIFT }
// The most cells a box n px long can touch at a fraction: its n + 1 pixels, worst aligned.
fn span_cells(n: u8) -> u8 { return ((((n as u16) + 7) >> TILE_SHIFT) as u8) + 1 }
```

**Typing notes** (parts 3 and 4 as written; each step that is not obvious):

- *Literals.* In `Body(accel: 0.125, …, max_fall: 4, jump: -4, coyote: 6, …)` each literal takes its field's type (03 ▸ Literals): `4` and `-4` are `fx`, `6` is `u8`; every spec constant is a multiple of 1/256, so none warns W-INEXACT-LITERAL. `vel.x > 0`, `vel.x = 0`: an integer literal beside an `fx` operand is `fx` (04 §6, last row).
- *`fx` stays `fx`.* `vel.x += k.accel` computes in `vel.x`'s type (04 §6 ▸ Compound assignment); `vel.x > k.max_x` compares two `fx`; `-k.max_x` is `fx`. No integer meets an `fx`, so D-MIXED-TYPES cannot arise.
- *Positions.* `pos.x += vel.x` is `px += fx`: the right side converts exactly to `px`. Every snap is written `ceil(pos.x) - ((i16 expression) as px)` or `floor(…) + ((…) as px)`: `ceil`/`floor` return `px` with a zero fraction (04 §6 ▸ Rounding), and the `i16` meets `px` through a written cast, which is exact, since a `px`'s integer part is an `i16`.
  > **Revision 37 (2026-11-11, rulings ▸ Fifty-second round 2 and 4 (2), question 384, leaf `ajGZFM`):** the four snaps added an `i16` to a `px` uncast, and the box functions a `u8` field to an `i16` (`(pos.x as i16) + k.box_x`); under the hard line both are D-MIXED-TYPES, so the casts are written, here and in `std/platformer.ldh`. This bullet said `px` with `i16` is `px`, "so **no integer is ever converted *to* `px`**, which matters because no `as` row does that conversion", and the next one that `i16 + u8` is `i16` by the mixed-signedness row. Both forms check clean under the old rows too, with the same values. The grid kernel's `place` likewise reads `mover.pos.x += cell_px(…) as px`.
- *Pixels and cells are `i16`.* `span_cells` widens to `u16` before adding 7, so a 255-px box cannot wrap, and narrows a value of at most 33 back to `u8`. `pos.x as i16` floors (04 §6, the `as` row) and is always in range, since a `px`'s integer part is exactly an `i16`, so the interpreter's check never fires. `k.box_x as i16` widens a `u8` exactly, so `… + (k.box_x as i16)` is `i16 + i16`; `- 1` keeps `i16`. `cell_of` and `cell_start` keep `i16`, reading a shift as keeping its left operand's type (PG-3). `c as u8` in `touch_row` is an interpreter-checked narrowing that cannot fail: only an in-map cell has `pickup`.
- *No built-in with unstated types.* The bodies use no `min`, `max`, `clamp`, `abs` or `sign`, whose types S4 found unstated (G-8): caps are `if` and assignment. (04 ▸ 6 has typed all five since 2026-11-09, rulings ▸ Twenty-fourth round 1 and Twenty-ninth round 3; the bodies are not rewritten for it.)
- *Callables and effects.* `control`, `step`, `move_x`, `move_y`, `touch`, `touch_row`, `accelerate`, `apply_gravity`, `try_jump` write through `inout` and so are `proc`s; none waits, spawns, plays or calls `rand`, so D-PROC-WAITS cannot arise and the example's `play land` stays the author's. The queries only read, so they are `fn`s. `control` reads the tick's input latch (`held`, `pressed`, `released`; 04 §3 phase 1); `step` reads `level`'s cells. Every proc call is a statement or a whole right-hand side (`let landed = move_y(…)`, `var hit = touch(…)`), so D-PROC-IN-EXPRESSION cannot arise; `hit` is `var` because a field is written after the call.
- *Exclusivity.* The author's call passes three distinct fields of `self` (`&self.pos, &vel, &body`) beside a ROM `let` and a map handle, as S4 checked. Inside, each call passes distinct `inout` parameters onward (`&pos, &vel`; `&body, &hit`, the second a local), and `touch(&body, pos, …)` passes `pos` read-only beside `&body`, a different place. None of these procs reads or writes a global, scene field or actor field, so there is nothing else to overlap.
- *Loops.* Every `while` carries `max span_cells(k.box_w)` or `max span_cells(k.box_h)`: a box n px long, at any fraction, covers n + 1 pixels and so at most ⌊(n + 7) / 8⌋ + 1 cells on that axis (3 for the hero's 12 and 15, 4 for 24, 5 for 32). `k` is the author's top-level `let` at every call, so the compiler evaluates each bound per call under the `max` rule (03 ▸ Callables; rulings ▸ Twelfth round 22) and `ldh budget` charges the exact figure. (**Revision 4 (2026-11-08, twelfth round 11, PG-4):** every bound was `max 3`, which assumed a hitbox of at most 16 px; the queries now take `k` to read it.) `touch_row`'s loop runs inside `touch`'s through a call, so by PG-5's ruling its count restarts per entry and the pair's total is the product, 9 for the hero. None is a `loop`.
- *Precondition, not checked:* no axis moves more than one cell (8 px) per tick, or a thin floor can be skipped. The spec's fastest speed is 4 px a tick; a test that `set`s a larger velocity is outside the kernel's contract.

**Bit-determinism.** Every value is an integer or fixed-point type with one rounding rule per operation (04 §6), there is no division, no `rand` and no input other than the phase-1 latch, the cell scans run in a fixed order (rows top to bottom, columns left to right), and `props_at` reads the shadow as the tick has written it. So the interpreter and the ROM compute the same bits from the same state, which is what S2 compares.

**Cost per call, an estimate for S7 to test** [I: from `spikes/patterns.md`'s rows, not measured; ±40%]. `props_at` has no row: it is a runtime routine like `__spawn` (patterns ▸ 10), estimated at ~175 M-cycles a call (two 16-bit range checks, row × 20 by shifts, the shadow load, the flag-table load, and the call's argument copies). A box-edge `fn` is ~70–105 M (two address arguments, a `ceil` test, two `u8` adds), `cell_of` ~40 M (three `sra h` / `rr l` pairs plus the call), a field reached through `inout` ~14 M of addressing (rows L7 + A4) before its bytes, and an `fx` field `+=` from a ROM record field ~40 M. That gives **`control` ≈ 500–600 M** and **`step` ≈ 3,400 M standing, ≈ 4,300 M running on flat ground, ≈ 5,900 M worst case** (3 × 3 cells overlapped, both axes moving and snapping); `touch` is about 40% of `step` and `props_at` about half of all of it (8–15 calls a tick). One hero therefore costs ≈ 4,000–6,500 M of a frame's 17,556 [I: 70,224 dots ÷ 4], 23–37%. The levers, if S7 finds it too slow, in order: specialize `props_at` per constant map (`level` is a compile-time handle, so its width, base and flag table are constants, and an inlined read is ~40 M), compute the box edges once per `step` instead of once per piece, and only then `asm` with a `model`.

**Gaps these bodies hit** (each a design question; the bodies used the recommended answer, and each now says how it was ruled):

- **PG-1. How does LoadHigh code ask what a map cell holds?** No built-in reads a map, and S4 met the same hole three times (G6 `tile_at`, G30 `solid_at`, G-4 tile values). *Recommend:* `props_at` and `TileProps` as above, beside `settile`, with the out-of-map rule stated there; `std.grid` could then drop `push`'s `props` parameter. `exit` joins 05's four standard property names because both platformers (one-screen and scroller) end a level at a door; that is a choice for Ben, not forced. **Ruled** (rulings ▸ Twelfth round 8): `props_at` as stated, **plus `tile_at(map, cx, cy)`** returning the cell's tile kind (above); `exit` is a standard property name; `std.grid`'s `push` drops `props` (GG-1).
- **PG-2. Where does a hitbox smaller than its sprite sit when the author writes no `at`?** 03 and 04 do not say, and `step` receives only `pos`, so it cannot read the actor's hitbox and `Body` repeats it. *Recommend:* bottom-centered (`hitbox 12x15` in a 16×16 sprite sits at (2, 1)), which is what the corpus's F8 assumes (landing on y 32 leaves `pos.y` at 16) and what `Body`'s defaults copy; a `step` that takes the actor would remove the copy, at the cost of the 05 signature S4 typed. **Ruled** (rulings ▸ Twelfth round 9): bottom-centered by default, stated in 01 ▸ Actor body; `Body` still copies the box.
- **PG-3. Does a shift keep its left operand's type, and how does an author say a signed `>>` is meant as floor division?** 04 §6's result table lists `+ - * / %` and comparisons, not `<<`/`>>`; W-SHIFT-SIGNED-DIVIDE would fire on `cell_of`, where the floor is the point (`/ 8` would put pixel −1 in cell 0). *Recommend:* state that shifts keep the left type, and let a `fn` whose body is one shift (as here) be the accepted spelling, or allow the lint to be silenced at the site. **Ruled as recommended** (rulings ▸ Twelfth round 10): 04 §6 ▸ Shifts and 03 ▸ Division and shifts.
- **PG-4. Is the platformer kernel only for 8-pixel cells?** A body cannot read a map's `cell` size, so `TILE_SHIFT` fixes it. *Recommend:* yes for edition 1 (both platformer specs use 8 px tiles), with a diagnostic when `step` or `solid_at` is passed a `cell 16` map. **Ruled, beyond the finding** (rulings ▸ Twelfth round 11): the kernel's maps are `cell 8` in edition 1, and a map of another cell size passed to `step`, `solid_at` or any piece that reads one is D-PLATFORMER-CELL-SIZE (08). This fixes the **tile** size, not the hero's: the loop bounds now come from the declared hitbox (above), so a 24- or 32-px character works. That needed `max` to take an expression, which the grammar did not allow; the smallest rule that allows it is proposed in 03 ▸ Callables and flagged for Ben.
- **PG-5. Does `max N` on a loop inside another loop count per entry or per call?** 03 says that in a `fn` or `proc` the count is "simply per call", which read literally bounds a nested loop's *total*. The bodies avoid the question by putting the inner loop in its own `proc` (`touch_row`). *Recommend:* say "per entry to the loop". **Ruled** (rulings ▸ Twelfth round 12): `max N` counts per entry to the loop, and a nested loop's bound is the product (03 ▸ Callables).

### `std.grid` (edition 1)

Cell maps (`map … cell 16 ram`) and three field-only protocols the kernel declares ([03-types.md](03-types.md) ▸ Protocols; ruled, check C3; `Blocking` added by rulings ▸ Twelfth round 13, GG-6), `Gridded`, `Pushable` and `Blocking`, each naming `cell: Cell`, declared with `Cell` at the head of ▸ The bodies below. A game uses them as Sokoban does:

> **Revision 39 (2026-11-12, leaf `1Kvtb8`).** The protocols and `Cell` were declared in the example block below, and the bodies' first block said "The protocols and `Cell` are declared above". They moved, unchanged, to the head of the bodies, so that the bodies' blocks are the whole module, which ldh-std embeds as `std/grid.ldh` byte for byte (`crates/ldh-std/tests/it/design_blocks.rs`), and the example reaches them with a `use`, as a game would.

```ldh
use std.grid { Cell, Gridded, Pushable }

actor Hero: Gridded 16x16 sprite hero {
  cell: Cell = Cell(x: 1, y: 1)
  on press right {
    let from = cell
    let shoved = grid.push(self, Dir.right, Level.map)   // bare `map` is only a scene's own (03 ▸ Asset handles)
    if cell != from { await grid.slide(self, Dir.right, 8, shoved) }
  }
}
actor Crate: Gridded, Pushable 16x16 sprite crate {
  cell: Cell = Cell(x: 0, y: 0)
}
```

Signatures: `grid.at(cell) -> Gridded?` (the first live `Gridded` on a cell, walking the protocol's set), `grid.push(mover: Gridded, dir: Dir, level: map) -> Pushable?` (a `proc`: moves `mover`'s `cell` one cell in `dir` if the target cell is not `solid` in the map's own `tileprops` and no `Blocking` stands there; if a `Pushable` stands there, shoves its `cell` on when *its* target is free, walking `for p in Pushable`; returns the shoved actor, or `none`; whether the mover moved is `mover.cell` against its value before the call), `grid.slide(mover: Gridded, dir: Dir, frames: u8, shoved: Pushable?)` (a task: animates the mover's `pos`, and the shoved actor's beside it, across one cell over N ticks; Sokoban S1–S6; the RPG's walking passes `none`), `grid.place(mover: Gridded, to: Cell)`, `grid.face(mover: Gridded, dir: Dir)`, and `undo` via a `ring<Move, N>` the author declares. (**Revision 4 (2026-11-08, twelfth round 13):** `push` took a fourth `props: tileprops` parameter it never read and returned `bool`, and `slide` moved the mover alone; GG-1, GG-3, GG-6.) Because `push` writes `cell` on every `Pushable` and reads it on every `Blocking`, exclusivity checks the mover's kind against both protocols: a Hero that is itself `Pushable` or `Blocking` could not be passed to `push` (D-EXCLUSIVITY names the overlap). **S7 hand-lowers `push` under both offset layouts**; the bodies, and where the two layouts differ, are in ▸ The bodies below. **Grid rules** (the Rules notation's one win) are a `rules` table the kernel evaluates on request: `grid.apply(RULES, level, max 8)` where `RULES` is a `table` of `(pattern: text, result: text)` rows over legend characters; order is the table's order and is therefore visible in the file; the bound is required (04 §4).
> **Revision 2 (2026-11-07).** Revision 1 wrote `push(&self.cell, dir, pushable: [Kind], solid: [tiles])` and `at(Kind, cell)`, which need a kind-list parameter type part 3 does not have (check C3). Replaced by the protocols above.

#### The bodies (edition 1)

Written 2026-11-07 so that S7 lowers one `push` and Sokoban runs one kernel, on the model of ▸ `std.platformer` ▸ The bodies. **The model is the spec's** (specs ▸ 2): a move into floor or target moves the mover; a move into a crate shoves it one cell when the cell beyond is neither solid nor holding another crate, and otherwise nothing moves; walls block. Two conventions the spec leaves open: **the shoved crate glides beside the mover** (GG-3, ruled: `push` moves both cells and returns the crate, and `slide` moves both `pos`es by the same steps; **Revision 4:** it jumped), and **every write to `pos` is a relative step**, never a target computed from the cell, so the kernel never needs the map's screen origin and an undo that lands mid-slide composes with the slide still running (the scratch model below found that a slide which writes `start + offset` desynchronizes `pos` from `cell` in exactly that case). The map is read through PG-1's `props_at`; no other map read is added. `place` is new: Sokoban's undo needs a teleport, which S4 invented as `grid.place` (G27). `grid.apply` gets no body: no edition-1 game calls it.

```ldh
// std.grid, edition 1. Maps are `cell 16`; cells are i8, pixels px.
protocol Gridded { cell: Cell }                  // anything that stands on a cell
protocol Pushable { cell: Cell }                 // a Gridded thing a mover may shove
protocol Blocking { cell: Cell }                 // a Gridded thing that stops a move and cannot be shoved
record Cell { x: i8, y: i8 }

let CELL_SHIFT: u8 = 4                       // 16 px cells (GG-5)

// ---- moves -------------------------------------------------------------------

proc push(mover: Gridded, dir: Dir, level: map) -> Pushable? {
  let to = ahead(mover.cell, dir)            // the mover's cell: one of its two dynamic-kind accesses
  if blocked(level, to) || blocking_at(to) { return none }   // a wall, or an actor that cannot be shoved (GG-6)
  for p in Pushable {                        // kinds in declaration order, slots in index order
    if p.cell == to {                        // the first Pushable on the target (record ==, G-2)
      let beyond = ahead(to, dir)
      if blocked(level, beyond) || pushable_at(beyond) || blocking_at(beyond) { return none }
      p.cell = beyond                        // its cell moves now; `slide` moves its pos beside the mover's (GG-3)
      mover.cell = to
      return p
    }
  }
  mover.cell = to                            // the map's own tileprops decide `solid` (GG-1)
  return none
}

proc place(mover: Gridded, to: Cell) {       // a teleport, for undo; pos moves with cell (GG-7)
  let from = mover.cell
  mover.pos.x += cell_px((to.x as i16) - (from.x as i16)) as px
  mover.pos.y += cell_px((to.y as i16) - (from.y as i16)) as px
  mover.cell = to
}

proc face(mover: Gridded, dir: Dir) {
  mover.flip = dir == Dir.left               // the one facing fact a kernel can set: frames are the sprite's (G25)
}
```

```ldh
// ---- slide: types under G-1's ruling (a one-screen legend spawn may cross a wait). ----

task slide(mover: Gridded, dir: Dir, frames: u8, shoved: Pushable?) {
  if frames == 0 {                           // no animation: arrive at once
    mover.pos += dir * (cell_px(1) as px)
    if let s = shoved { s.pos += dir * (cell_px(1) as px) }
    return
  }
  var i: u8 = 0
  var done: i16 = 0                          // pixels covered so far
  while i < frames max 1 {                   // a task's `max` counts since the last wait (rulings ▸ Sixth round 3)
    i += 1
    let next = slide_px(i, frames)
    let d_px = dir * ((next - done) as px)   // a step, not a target: an undo mid-slide composes
    mover.pos += d_px
    if let s = shoved { s.pos += d_px }      // narrowed again after every wait: a killed crate reads as none
    done = next
    wait 1
  }
}
```

```ldh
// ---- queries -------------------------------------------------------------------

fn at(c: Cell) -> Gridded? {                 // the first live Gridded on `c`, in slot order
  for g in Gridded {
    if g.cell == c { return g }
  }
  return none
}

fn pushable_at(c: Cell) -> bool { return any(Pushable, it.cell == c) }

fn blocking_at(c: Cell) -> bool { return any(Blocking, it.cell == c) }   // GG-6: a walk apart from the mover's

fn blocked(m: map, c: Cell) -> bool {        // PG-1's read; a column off the map is solid, a row is not (GG-4)
  return props_at(m, c.x as i16, c.y as i16).solid
}

fn ahead(c: Cell, d: Dir) -> Cell {
  if d == Dir.up { return Cell(x: c.x, y: c.y - 1) }
  if d == Dir.down { return Cell(x: c.x, y: c.y + 1) }
  if d == Dir.left { return Cell(x: c.x - 1, y: c.y) }
  return Cell(x: c.x + 1, y: c.y)
}

fn cell_px(n: i16) -> i16 { return n << CELL_SHIFT }                     // cells to pixels (PG-3)

fn slide_px(i: u8, n: u8) -> i16 {           // pixels covered after tick i of n: 16·i/n, truncated
  return (((i as u16) << CELL_SHIFT) / (n as u16)) as i16
}
```

> **Revision 4 (2026-11-08, twelfth round 1).** Here stood "`slide` under today's rules": a workaround that repeated `slide`'s loop in each moving handler on `self`, because 03's across-a-wait rule counted every legend-spawned kind as killable, so no task could hold a `Gridded` in Sokoban. G-1's ruling counts only a streamed map's legend, so `slide` and Sokoban's `task step` type as written, and the workaround is withdrawn.

**Typing notes** (parts 3 and 4 as written):

- *Cells are `i8`, as `Cell` declares.* `c.y - 1` is `i8 - i8`, which stays `i8`, as every operation keeps its operands' type (04 §6); it overflows, which stops the interpreter, only for a cell 128 off the map. Each widening is written: `c.x as i16` (exact), and `(to.x as i16) - (from.x as i16)` is `i16`, so a difference of two cells cannot wrap.
- *Pixels.* `n << CELL_SHIFT` keeps `i16` (PG-3) and is at most 255 × 16 = 4,080. `mover.pos.x += cell_px(…) as px` casts the `i16` to `px`, exact (an integer meeting `px` is cast, 04 §6). `dir * (… as px)` is `Dir` as a unit `v2` times a `px`, exact: the `i16` is cast to `px` first, since `Dir` follows the `v2` row and an integer meets `px` only through a cast ([question 402](11-open-questions.md) (a), built by leaf `cl5jx3`, which wrote these casts; `dir * (i16)` checked clean before), and `mover.pos += (v2)` computes in `v2`. `slide_px`: `(i as u16) << 4` is at most 4,080, `/ (n as u16)` truncates in `u16`, and the closing `as i16` is an interpreter-checked narrowing that cannot fail (the value is at most 16). `slide_px(n, n)` is exactly 16 for every `n` from 1 to 255, so a slide always ends on the cell. No multiply appears, so no `i32` arises; no built-in with unstated types (G-8) is used.
- *Equality.* Cells are compared with `==`, field by field (G-2, ruled; **Revision 4:** a `fn same(a, b)` stood in for it while G-2 was open). `dir == Dir.left` is enum equality, a `bool` assigned to `flip`.
- *Callables and effects.* `push`, `place` and `face` write actor fields through actor parameters (writable without `&`, rulings ▸ Fourth round 1), so they are `proc`s and never wait; `slide` waits, so it is a `task` and takes no `inout`; the queries only read, so they are `fn`s, and `at` returns a reference, which is not a write. Every proc call is a statement; `blocked(…) || pushable_at(…) || blocking_at(…)` calls only `fn`s, so D-PROC-IN-EXPRESSION cannot arise. `push` returns `p`, a `Pushable` upcast to `Pushable?`, which is not a write; `slide` holds `shoved: Pushable?` across its waits and narrows it again after each one, so a crate killed mid-slide is `none` and nothing is written through it.
- *Exclusivity.* `push` reads and writes `cell` through `mover`, reads and writes every `Pushable.cell`, and reads every `Blocking.cell`, so a caller's mover may be of neither a `Pushable` nor a `Blocking` kind (05's rule above; both corpus heroes pass). **Checked against 03's exclusivity rule, GG-6's ruling holds:** `push` never walks `Gridded`, which would read `cell` on the mover's own kind through a second path and overlap the mover argument by 03's letter (D-EXCLUSIVITY); it walks `Blocking`, a set the mover's kind is outside of, so the overlap check passes statically. **The price, stated plainly:** "can block" and "can be moved by `push`" are disjoint sets of kinds. An NPC that is `Blocking` cannot itself be passed to `push` as a mover, and so two grid movers cannot block each other through `push`; an NPC that walks must move by its own code, or by a second kernel call over a protocol that excludes the hero. No edition-1 game meets this (Sokoban's crates are `Pushable`, the RPG has no NPC on the grid), and the top-down's NPCs are paper. A kind that conforms to both `Pushable` and `Blocking` blocks, since `blocking_at` is tested first. `slide(h, d, 8, shoved)` passes a `Hero` and a `Pushable?` side by side; they cannot be the same actor, because `Hero` is not a `Pushable` kind, which is a static fact. `place(c, one)` passes one actor beside a value. `at`, `pushable_at` and `blocking_at` take no actor and only read. No protocol marks `cell` with `let`, since `push` writes it.
- *Loops.* `for p in Pushable`, `for g in Gridded`, `any(Pushable, …)` and `any(Blocking, …)` are bounded by construction (pool capacities); the grammar gives `for` no `max`. `slide`'s `while` waits on every iteration, so its `max 1` is exact under the sixth round's count.
- *Preconditions:* a `Gridded` actor's `pos` is its cell's pixel position when it spawns, which a legend spawn guarantees, since it sets `pos` to the cell's top-left pixel and `cell` to the cell's grid coordinates (▸ Spawn points in maps; **Revision 7 (2026-11-08, thirteenth round 4):** was "what a legend spawn sets is S4's open G23", which Twelfth round 27 answered for `pos` and thirteenth round 4 for `cell`), and which a `spawn` statement must keep itself, with the `pos` and `cell` it leaves the actor agreeing, not checked; a map passed to `push` is closed by solid cells on its top and bottom rows wherever a `Gridded` can reach them, which the compiler checks (D-GRID-MAP-OPEN; GG-4, ruled); the map is `cell 16` (D-GRID-CELL-SIZE; GG-5, ruled); and a caller that moves cells with `push` moves pixels with `slide`, for the mover and the shoved actor both, or `pos` and `cell` part.

**The two lowerings S7 makes** (10 ▸ S7; patterns ▸ §8). *Shared offset:* protocol fields come first in a slot (06 ▸ Data layout), so in Sokoban `cell` is at +14 in both `Hero` and `Crate`, and since both protocols name the same field, one offset serves both; every `.cell` is `ref.f` at +14 (A4, 4 M). *Per-kind table:* a field reached through a protocol reference whose kind is not known statically reads the slot's kind byte (+0, `and $3F`) and indexes a ROM table of that protocol's offsets, ≈ 14 M against A4's 4 with the table page-aligned, ≈ 23 M otherwise [I: instruction counts]. **Where they differ in this body:** `mover` is the only reference with a dynamic kind in `push` (`ahead(mover.cell, …)` and `mover.cell = to`), plus `place`'s two `cell` accesses to its `mover`, which become static if `place` is inlined into `push`'s loop. `p` in `for p in Pushable` and `it` in `any(Pushable, …)` have a kind fixed per segment when the walk is unrolled kind by kind, since the kinds and their declaration order are compile-time facts, so their offsets are constants under both layouts; only a walk lowered as one loop over a list of kinds pays the table on every slot it visits. `pos` sits in the slot header (+2, +5) in every kind and never needs the table.

**Bit-determinism.** Integers only, one rounding rule per operation (the one division truncates, 04 §6), no `rand`, no input; the walks visit kinds in declaration order and slots in index order, so "the first `Pushable` on the target" is the same slot on both sides; `props_at` reads the shadow as the tick has written it.

> **Revision 4 (2026-11-08).** The figures below and the spec check after them are for the Revision 3 bodies, in which a shoved crate jumped through `place` and no `Blocking` walk existed; S7 measured that `push`. The glide moves `place`'s ~220 M out of `push` into `slide`'s per-tick step (one `if let` and a `v2 +=` more per slide tick), and `blocking_at` adds a walk over the `Blocking` kinds, empty in Sokoban (≈ 20 M when no kind conforms [I]). Neither the scratch model nor S7 has been rerun on these bodies.

**Cost per call, an estimate for S7 to test** [I: composed from `spikes/patterns.md`'s rows (SHA-256 `ce0e0b69…`), not measured; ±40%]. The table has no row for a protocol walk, a record passed to or returned from a `fn`, `Dir`-as-`v2` arithmetic, the per-kind offset lookup or `props_at`, so S7 reports each as a table defect; these figures compose them from the rows that exist. Parts, shared-offset layout: the call into `push` ~30 M (K2's actor argument 10, `dir` and the map handle ~16, the call 6); `ahead` ~100 M (arguments and call ~24, up to three `d == Dir.x` tests at 12 (L3 + C1 + T2), the new `Cell` ~32, its return ~20); `blocked` ~245 M (`props_at` ~175, PG-1's figure, plus two `i8 → i16` widenings, the call and the bit test); `same` ~70 M a call; one live slot of a protocol walk ~90 M (a CW_POOL-style slot test 8, the step 11, `same`, its `If` 3), a free slot ~17 M, so a `Pushable` walk over Sokoban level 3's three crates in `Crate[4]` with no match ≈ 290 M; `place` ~220 M (two widened differences shifted by 4 and added into a `px` with sign extension ~76 each, the cell read and write, the call); `mover.cell = to` ~35 M. That gives, per call:

| path | shared offset | per-kind table, walks unrolled | per-kind table, walks looped |
|---|---|---|---|
| into a wall | ≈ 390 M | ≈ 400 M | ≈ 400 M |
| onto a free cell | ≈ 715 M | ≈ 735 M | ≈ 790–840 M |
| shoves a crate (found in slot 1–3) | ≈ 1,460–1,640 M | ≈ 1,500–1,720 M | ≈ 1,590–1,880 M |
| crate blocked by a wall or a crate | ≈ 825–1,300 M | ≈ 835–1,320 M | ≈ 865–1,470 M |

The table adds 10–19 M per dynamic-kind access (two in `push`, two in `place`) when the walks are unrolled, +2–5% on the worst path, and in a looped walk also one lookup per visited slot plus ~20 M of kind-list overhead per walk, +9–14%. The worst call, ≈ 1,650–1,900 M, is 9–11% of a frame's 17,556 [I: 70,224 dots ÷ 4], and runs only on a press tick (the hero's handler is mid-wait during the slide). The levers, if S7 finds it too slow, in order: inline `same`, `ahead` and `place` (~30–40 M of call overhead each, and an inlined `place` makes the table's two accesses static), then specialize `props_at` over the scene's known set of maps (rulings ▸ Ninth round 2), ~40 M a read.

**Checked against the spec** [I: a scratch Python model of these bodies and of Sokoban's `step` and `undo` as transcribed, not repo tooling]: S1 (level 1, Right: the crate reaches the target, the level is solved, `pos` matches `cell`), S2 (Right held for 30 ticks moves one cell, since a press is an edge and the handler is mid-wait during the slide), S3 (level 2, Down into a crate backed by a crate: nothing moves, one bump, no move counted), S4 (S4's own four moves, one of them a push, then four undos restore level 2 exactly), and S4 generalized over 3,000 random games on all three levels, with presses 0–10 ticks apart and B pressed at random, often mid-slide: undoing everything restores every cell and every `pos`. The same fuzz run with a slide that writes `start + offset` fails on its first game. S5 and S6 are scene logic (`goto Level`, the banner), not the kernel's.

**Sokoban's call sites** (`spikes/s4/sokoban.ldh`), against these bodies:

- :7 `use std.grid { Cell, Gridded, Pushable }` and the conformances at :55 and :63: type.
(**Revision 4 (2026-11-08):** the corpus was updated to the twelfth round's surface; the line numbers are the new file's.)

- :115 `let shoved = grid.push(h, d, Level.map)`: a proc call as a whole right-hand side with a mover that is neither `Pushable` nor `Blocking`, which types; `Level.map` is the scene's map handle (G-3), and the old fourth `cells` argument is gone (GG-1).
- :116 `if h.cell == from`: record equality (G-2) tells "nothing moved" from "moved, nothing shoved", which `push`'s `Pushable?` alone does not.
- :125 `await grid.slide(h, d, 8, shoved)`: types under G-1's ruling, both in `step`'s own `h` and in `slide`'s `mover`, since both kinds are spawned by one-screen legends and never killed.
- :132 `if let c = grid.at(ahead(one, m.dir)) { grid.place(c, one) }`: types (`at` is a `fn` returning `Gridded?`, narrowed by `if let`; `place` exists, GG-7).
- :135 `grid.place(Hero, m.from)`: types; the bare `Hero` is a reference under the enclosing `Hero.alive` guard (G-5).
- :88 `tile_at(Level.map, c.x, c.y) == cells.target`: the built-in `tile_at` (PG-1) and a tile-kind compare (G-4) type.

**Gaps these bodies hit** (each a design question; the bodies used the recommended answer, and each now says how it was ruled):

- **GG-1. Should `push` keep its `props` parameter?** Part 3 has no `tileprops` type (03 ▸ Asset handles), both corpus games pass a `tiles` handle there, and under PG-1 `props_at` already reads the map's own tileset's properties. *Recommend:* drop it, `push(mover, dir, level)`, which changes both corpus call sites from four arguments to three; the body above keeps the parameter so the call sites S4 typed are unchanged, and never reads it. **Ruled as recommended** (rulings ▸ Twelfth round 8, 13): dropped, in the body and both call sites.
- **GG-2. Can a kernel that takes a `Gridded` reach the actor's built-in fields, `pos` and `flip`?** 03 says only the protocol's fields are visible through a protocol-typed parameter, and `Gridded` names only `cell`; `slide`, `place` and `face` need `pos` or `flip`, and 05's own `slide` "animates `pos`". *Recommend:* every protocol includes the root `Actor`'s fields; they sit at the same header offsets in every slot (patterns ▸ §8), so the access costs nothing, and the scroller already writes `pos` through `Actor` (S4 ▸ scroller :113). **Ruled as recommended** (rulings ▸ Twelfth round 13): 03 ▸ Protocols.
- **GG-3. Does a shoved crate glide beside the hero or jump to its new cell?** The spec does not say, and `push` returns only a `bool`, so `slide` cannot know what was shoved. *Recommend:* it jumps in edition 1 (`push` calls `place`); gliding needs `push` to return the shoved actor, or a `slide` over two actors. **Ruled: it glides, beyond the recommendation** (rulings ▸ Twelfth round 13): `push` returns the shoved actor as `Pushable?` and `slide` takes it and moves both, as in the bodies above.
- **GG-4. What stops a move off the top or bottom edge of a map?** PG-1 makes a column off the map solid and a row off it empty, which suits a platformer's pits and lets a grid mover walk off. *Recommend:* a precondition for edition 1 (all of Sokoban's levels are walled), and a compile-time check that a map passed to `push` has solid cells on its top and bottom rows wherever a `Gridded` could reach them; or `props_at` gains a grid mode. Ben's choice. **Ruled: the precondition plus the compile-time check** (rulings ▸ Twelfth round 13): D-GRID-MAP-OPEN (08).
- **GG-5. Is the grid kernel only for 16-pixel cells?** `slide` and `place` take no map, so `CELL_SHIFT` fixes the pixel size of a cell. *Recommend:* yes for edition 1 (Sokoban and the RPG both use `cell 16`), with a diagnostic when `push` is passed a map of another cell size. **Ruled as recommended** (rulings ▸ Twelfth round 13): D-GRID-CELL-SIZE (08).
- **GG-6. Should a mover be blocked by an actor that stands on the target cell but cannot be pushed?** Walking `Gridded` inside `push` would overlap the mover argument under exclusivity, so such an actor is walked through. No edition-1 game has one (the RPG's only `Gridded` kind is its hero). *Recommend:* leave it to the top-down kernel, whose NPCs are `Talkable`, which `push`'s caller can test with `any(Talkable, …)` before calling. **Ruled against the recommendation: it blocks** (rulings ▸ Twelfth round 13), through a protocol `push` walks apart from the mover's, `Blocking`. Exclusivity holds, at the price stated in the typing notes: a `Blocking` kind cannot be a mover.
- **GG-7. Is `place` part of the kernel?** Sokoban's undo needs to put an actor on a cell without sliding it, and S4 invented `grid.place` for it (G27). *Recommend:* yes, as above; it moves `pos` by the same cell difference, so it composes with a slide in progress. **Ruled as recommended** (rulings ▸ Twelfth round 13).

### `std.topdown`, `std.shmup`, `std.battle`, `std.blocks` (expressible; built when their games un-park)

- **topdown:** 8-way or 4-way movement with `move(&pos, level, props)`, facing from `Dir`, `protocol Talkable { cell: Cell, lines: text, facing: Dir }`, `talk(npc: Talkable)` (a task that faces the NPC, suspends others, runs the dialog; the author's `OldMan: Talkable` supplies the fields), room transitions as `cut fade 16 { goto Room2 }`, `interact_target(me: Gridded, facing: Dir) -> Talkable?` (walks `Talkable` for the cell in front). Specs A1–A5, A7 (A6 is out of edition 1, ruled).
- **shmup:** designed in full in **[05-kernel-shmup.md](05-kernel-shmup.md)** (**Revision 14 (2026-11-09, leaf `k4N9jX`):** was a sketch of `flicker()`, `offscreen` and plain scene script, with the pattern tasks withdrawn for want of pool parameters, rulings ▸ Sixth round 4; pool parameters are now accepted, Twenty-eighth round 6). Bullets are data moved by one loop (`advance`); patterns spawn into the author's pools (`aimed`, `fan`, `burst`, `spiral`, `stream`); `home`, `orbit`, `pulse`, a recovering `shield`, `auto` fire from a `Gun` table and `gain` for ranks. Specs H1–H8. ldh-std embeds the kernel as `std/shmup.ldh` (**Revision 50 (2026-11-13, leaf `1Kvtb8`):** new).
- **draw:** the canvas service and `std.draw`, for the drawing app, are proposed in **[05-kernel-draw.md](05-kernel-draw.md)** (**Revision 14 (2026-11-09, leaf `oEJ1fu`):** new; the surface awaits a ruling, 11 ▸ question 68).
- **battle** and **menu:** `battle.turn_order(&order, fighters)` (insertion sort on `spd` into a caller-owned `Fighter[5]`, stable, bounded by the array size), `battle.damage(atk, def) -> u8` (the spec's formula in `i16`, clamped at 1), `std.ui.Box` presets (**Revision 2:** was `std.menu.Box`; `menu` is reserved, check n6), `say` queues. The RPG's `choose`/`act`/`round` remain author code: they *are* the game. Specs R1–R7. The review's RPG sketch is answered construct by construct in [10-risks-spikes.md](10-risks-spikes.md) ▸ S4.
- **blocks:** a `Playfield` over a `map … ram double`: `set(&field, x, y, t)`, `commit(&field)` closes the redraw group with a flip; the 4-line clear's ≈170 writes (blocks/S:191) land in the hidden buffer over two frames and flip at once (T5), and their catch-up twins bring the other buffer level over the two frames after (04 §7; check C8). Its score panel is drawn on the background beside the well, not in a `hud`: the well fills the screen's 18 rows, so a two-row window would hide the rows where pieces spawn (S4 G14). The ruling that a window may share a `double` map stands for scenes with room for it (04 §7). `bag7` RNG stream, DAS/ARR counters as a `State`. Specs T1–T5, T7; T6 is link, backlog.
- **raster, bands and racer:** raster bands in full (two targets in one scene), sprite scaling by frames, `std.bands` and `std.racer`, for the pseudo-3D racer, are designed in **[05-kernel-racer.md](05-kernel-racer.md)** (**Revision 15 (2026-11-10, leaf `VUhtxg`):** was "no kernel; `std.bands` has `road_tables(curves)` built at compile time and `sky_parallax(line, x)`", a sketch whose table builder could not be written, S4 G50; three surfaces await rulings, 11 ▸ questions 69 to 71). The `raster` construct stays language; the module is `std.bands`, not `std.raster`, since `raster` is reserved (S4 G52).
- **sound and sequencer:** the sound service `std.sound` (a program strikes, tunes and stops the four voices; a scene's `voices` are its own) and `std.sequencer`, a step sequencer the program shapes (the music app is one program of it; 05-kernel-sequencer.md Revision 39), are designed in **[05-kernel-sequencer.md](05-kernel-sequencer.md)**, and the kernel catalog's `apu`, `sequencer` and `trackerui` rows point there (**Revision 15 (2026-11-10, leaf `5vUXyz`):** new. **Revision 17 (2026-11-10):** ruled, questions 74, 75 and 77 (rulings ▸ Thirty-fifth round 1), and 76 withdrawn; the sound rules are 04 §7a, and ldh-std embeds both modules as `std/sound.ldh` and `std/sequencer.ldh`).
- **wipes and bigsprite:** the roguelike's runtime pieces, a raster target `show` with `std.wipes`, and `std.bigsprite` (an actor whose picture is background tiles), are proposed in **[05-kernel-rogue.md](05-kernel-rogue.md)**, with the handover table for the roguelike's own kernel, which the example agent designs (**Revision 15 (2026-11-10, leaf `ETnBkt`):** new; 11 ▸ questions 79 to 81). Torches and water need nothing new: `animtiles` covers them.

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
