# R7's first compiled figures: the platformer and Sokoban (2026-11-15)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spikes are retired; the paths below moved (`spikes/s4/<game>.ldh` is `examples/<game>/<game>.ldh`, its art `examples/<game>/assets/`; S7's hand ROMs are `fixtures/roms/s7/`), and `spikes/s7/s7.py` and its scripts are gone (git history holds them, at the commit before 4bdefc0f).

> **Added (2026-11-15, leaf `nKrsTG`, builder r7sok): Sokoban now builds, and its figure is below ([Sokoban](#sokoban)).** `spikes/s4/sokoban.ldh` compiled with no pass runs its worst gameplay tick on level 3 at **9,656 M-cycles, 55.0% of the frame**, under S7's `run600` (S7's hand-lowered 7,367, 42.0%): under the 60% gate, where the platformer is over the frame. The title was "the platformer"; the paragraphs below up to "Sokoban" are as first written, and their "Sokoban does not build yet" no longer holds.

**The platformer compiled by `ldh build`, with no optimization pass, runs its worst gameplay tick at 20,930 to 22,577 M-cycles under spike S7's scenarios, 119% to 129% of the frame, against S7's hand-lowered 12,251 to 13,571 (69.8% to 77.3%).** **[That range is three of the five scenarios, and S7's side misses two later corrections; corrected below. Coin8's 22,577 re-runs at 22,619 on leaf `cJbnRh`'s tree, and the gameplay worst is now `ldh measure`'s own figure (question 640); corrected under "`ldh measure` itself".]**

> **Corrected (2026-11-15, leaf `ejrB6c`, review rv128 D1 and D2).** The range above is run-jump, ceiling and coin8 only, three of S7's five scenarios. The other two lie outside it, below: stand at 16,372 M (93.3%) and goto at 19,473 M (110.9%), and goto's is not comparable with S7's figure for that scenario (see the correction under the table). S7's side of the range is the same three, so like is compared with like, but its figures miss a later re-run: the 2026-11-15 re-run of leaf `IWNaTi` ([S7 finding](2026-11-07-spike-s7-kernels.md), the note above "The frozen table") puts run-jump at 12,330 M (70.2%) and coin8 at 13,610 M (77.5%), 39 M over the figures used here; ceiling was not re-run and stays 12,251 (69.8%). S7's range is therefore **12,251 to 13,610 M (69.8% to 77.5%)**. The race fix of leaf `ejrB6c` (patterns.md Errata 35) moved two compiled figures: stand's worst from 16,365 to 16,372 M (93.2% to 93.3%) and goto's from 19,466 to 19,473 M (110.9% either way), each 7 M, the test after the death race's branch record on the tick it forks. Run-jump, ceiling and coin8 did not move. Re-run with the command below on that tree. No verdict moves.

Its mean tick is 78% of the frame while the hero moves (S7's run-jump mean in its frozen table: 45.0%), and in run-jump 327 of 600 ticks overran the frame. This is the no-pass baseline the next leaf works from, not a verdict: the leaf's risk note expected a scene over 60%. It meets nKrsTG's criterion eWN **for the platformer only**; Sokoban does not build yet (rings, tasks with waits, protocol walks, optional references, record equality), so it has no figure.

Job leaf `nKrsTG`. The program is `fixtures/programs/plat.ldh` (the program the frozen `plat-*` traces are of: `spikes/s4/platformer.ldh` with walker 0 one row up, and F1–F8 as tests), reaching `std.platformer`'s bodies (`crates/ldh-std/std/platformer.ldh`) with `use std.platformer`; ldh-lower compiles each body once as its own routine with a static frame (K1/K2, patterns.md Errata 18 and 19), so the figure prices them as user code. The built ROM agrees with the interpreter at every tick boundary of all three frozen platformer cases (`crates/ldh-oracle/tests/it/plat_built.rs`, pre-release suite: 600 ticks each, 406 fields and 3 liveness tests a record).

## How it was measured

```
python3 -I -B scripts/plat_art.py                 # the placeholder sprite and tile art (committed)
LDH_GBCLI=../gbcli/target/debug/gbcli python3 -I -B scripts/r7_figures.py WORKDIR
```

gbcli `0.1.0 (SameBoy ea667ad+patches.1637b0eb)`; Apple M1; the tree of this leaf. The script builds the ROM with `ldh build fixtures/programs/plat.ldh`, then for each of S7's five scenarios (`spikes/s7/s7.py` ▸ `PLAT_SCENARIOS`, keys and pokes unchanged):

- **`ldh measure`** itself, `--logic-ticks 608` with S7's keys 8 ticks on. The verb takes no pokes, so its scenarios start the hero at START with 3 lives, not where S7 put it.
- **The same measurement with S7's pokes**, through `crates/ldh/examples/tick_costs.rs`, which calls `ldh measure`'s own `ldh_gbcli::measure::measure_ticks` with them: a tick costs every active M-cycle from the stop where the tick counter reads n to the one where it reads n + 1 (the tick, the VBlank and STAT handlers, the main loop's wake). S7 booted to tick 8, poked its state there and ran 600 frames of keys from there; here the pokes land as tick 8 begins, the keys count from tick 8, and 608 ticks run. The **gameplay worst** is over ticks 8 to 607, leaving out each scene-change tick (exempt, 06 ▸ Budgets) and each scene's first tick, which runs with the display off and holds the scene-start picture ([question 640](design/11-open-questions.md)); those are listed apart.
- **A cycle profile of the gameplay worst tick**: the run replayed to that tick, then the tick alone under `gbcli run --profile`, each routine's calls and inclusive cycles, block labels named from `ldh ir --json`.

Each scenario takes about 10 s (three ROM runs of 608 ticks). The script writes `WORKDIR/r7-figures.json` with every figure below and the full profiles.

## The figures

| scenario (S7's keys and pokes) | gameplay worst (tick) | % frame | mean | ticks over the frame | S7 `plat` (base build) |
|---|---|---|---|---|---|
| run-jump: from x 72, Right/Left with 10 jumps | 20,930 (36) | **119.2%** | 13,660 (77.8%) | 327 | 12,291 (70.0%) |
| stand: from START, walkers active | 16,365 (293) | **93.2%** | 14,663 (83.5%) | 0 | 9,715 (55.3%) |
| ceiling: a rising jump into row 7's block, running right | 21,018 (12) | **119.7%** | 13,744 (78.3%) | 25 | 12,251 (69.8%) |
| coin8: the 8th coin opens the door | 22,577 (8) | **128.6%** | 13,697 (78.0%) | 35 | 13,571 (77.3%) |
| goto: the last life lost on the spikes, `goto GameOver`, Start back | 19,466 (31) | **110.9%** | 11,661 (66.4%) | 23 | 15,964 (90.9%, the change itself) |

> **Corrected (2026-11-15, leaf `ejrB6c`, review rv128 D1 to D3).** Three rows of this table have corrections; the cells above are as first recorded. **Stand:** compiled 16,372 (93.3%) since the race fix (Errata 35), and S7's figure is 9,707 (55.3%), not 9,715: Update 2's 24 M for stand included Errata 7's 8 M freeze test before the hero's `on hit`, which Errata 7 then dropped as dead code (S7 finding ▸ Update 2 ▸ Corrected). **Run-jump and coin8:** S7's figures are 12,330 (70.2%) and 13,610 (77.5%) on the 2026-11-15 re-run of leaf `IWNaTi`, 39 M over the 12,291 and 13,571 used here; the compiled figures are unchanged. Ceiling's S7 figure (12,251) was not re-run. **Goto:** compiled 19,473 since the race fix. Its two cells measure different things: the compiled cell is the worst *gameplay* tick, scene-change ticks left out, while S7's 15,964 is its scene-change tick, the tick that applies the `goto` (its phase 5's union clear and the new scene's start), which S7's scenario was built to price and 06 exempts. The row compares unlike ticks and says nothing about the compiled code against S7's. The nearer comparison is the compiled scene-change tick, tick 121 below (8,021 M since the race fix, 7,961 before: 60 M for the death race's later branch winning there, which now goes back to the main trail's turn for the join), with GameOver's first tick 122 (3,510) after it; how S7's one tick splits across those two was not checked.

> **Moved (2026-11-15, leaf `nKrsTG`, builder r7sok).** On the tree that builds Sokoban, `python3 -I -B scripts/r7_figures.py WORKDIR` gives the same figures for run-jump, stand (16,372), ceiling and goto (19,473), and coin8 at **22,619 M (128.8%)**, 42 M above the 22,577 recorded, mean 13,698. All 42 M are in `MapSetTile`'s three calls (`take_coin` 2,910 inclusive, was 2,868; `MapSetTile` 1,760, was 1,718; `QAppendEntry` unchanged at 1,461), 14 M a call. The cause was not traced: the same run with scripts back in ROM0 gives the same 22,619, so the move to bank 1 (patterns.md Errata 44) is not it. No verdict moves.

S7's column is its base build after its Update 2 (project/2026-11-07-spike-s7-kernels.md ▸ Update 2: run-jump 70.0, stand 55.3, ceiling 69.8, coin8 77.3; its frozen table's figures plus Update 1's 20 M and Update 2's 16, or 24 for stand). S7's goto figure is its scene-change tick, which 06 exempts; here that tick and the restart's are listed apart: tick 121 (the `goto GameOver`, 7,961), 122 (GameOver's first tick, 3,510), 208 (Start's `goto Level`, 14,574) and 209 (Level's first tick, 21,127, the picture). Every scenario's tick 0, Level's first tick at power-on, is 20,845.

> **Update (2026-11-15, leaf `a640Bz`):** a `play` of an `sfx` with no tone now lowers to nothing (patterns.md Errata 48; question 705 (b)), and the platformer's sfx are all such, so a tick that plays one is 6 M less than the figures here: tick 0 is 20,839 (`ldh measure fixtures/programs/plat.ldh --logic-ticks 20 --json`, crates/ldh/tests/it/measure_display_off.rs).

**`ldh measure` itself** (keys only, START, 3 lives): run-jump's worst is tick 27, 20,981 M (119.5%), 205 ticks over the frame (the hero dies on the spikes and respawns); stand, ceiling, coin8 and goto all report tick 0, 20,845 M (118.7%), as the worst, which is the display-off picture (question 640).

> **Corrected (2026-11-15, leaf `cJbnRh`, question 640 ruled (a), rulings ▸ Ninety-fifth round 1).** `ldh measure` now lists a tick that ran with the display off (the ROM's `hTickOff`) apart and exempts it, as it does a scene change behind the cut (06 ▸ Budgets, Revision 460), so the **gameplay worst is the verb's own figure**, no longer the script's filter: `scripts/r7_figures.py` reads which ticks the verb exempts from the verb's own report (`crates/ldh/examples/tick_costs.rs`). Its exempt set is the one the script used, tick 0 and each scene's first tick after a cut, so the table's gameplay worsts stand; re-run with the command above on this leaf's tree (the hTickOff read changes no tick's cost: coin8 run with the symbol removed from the `.sym` gives the same figures), run-jump 20,930 (36), stand 16,372 (293), ceiling 21,018 (12), goto 19,473 (31), but **coin8 22,619 (8), 128.8%**, 42 M over the 22,577 recorded, and the goto scenario's tick 208 14,577, 3 M over 14,574, with the same gbcli build (`0.1.0 (SameBoy ea667ad+patches.1637b0eb)`); the difference is not this leaf's change to the measurement, and its cause was not traced. **`ldh measure` itself** now reports the gameplay worst in every scenario, tick 0 (20,845 M) listed apart as a display-off tick: run-jump tick 27, 20,981 M (119.5%), 204 ticks over the frame, one fewer than above, since tick 0 no longer counts; stand tick 293, 16,372 M (93.3%), none over; ceiling tick 22, 19,125 M (108.9%), 24 over; coin8 and goto tick 31, 19,473 M (110.9%), 23 over (with no pokes those three start the hero at START and run the same opening); run-jump's GameOver lists its first tick 485 (3,510 M) apart, its worst tick 486, 2,796 M (15.9%).

## Where the cycles go

The worst ticks are alike: one hero's `every frame` running `platformer.step`, two walkers, and phase 6. Inclusive M-cycles of the ceiling scenario's worst tick (tick 12), against S7's breakdown of its ceiling worst (its frozen table's, before its updates' 20 + 16 M):

| part | compiled | S7 hand-lowered |
|---|---|---|
| phase 3 (`P3_0`, the scene's walk) | 17,127 | 9,610 |
| — the hero's walk (`K0_walk`: `every frame`, its main trail, the race branch record) | 13,507 | — |
| —— `platformer.step` | 12,312 | 6,913 |
| ——— `touch` (3 rows, `touch_row`, 19 `props_at`) | 5,932 | |
| ——— `move_y` / `move_x` | 3,436 / 2,593 | |
| —— `platformer.control` | 748 | 615 |
| —— `animate` | 118 | |
| — the two walkers (`K1_walk`, 4 `solid_at`) | 3,514 | 1,536 |
| phase 4 and the scene dispatch (`TickScene` less phase 3) | 154 | 203 |
| phase 6 (`Phase6`: shadow OAM, 3 `ObjActor`) | 2,815 | 1,650 |
| phase 6's animation step (`AnimStep`) | 223 | |
| phase 1 / phase 5 | 83 / 62 | 89 / 115 |
| VBlank handler (2 entries) / STAT split (2) | 468 / 178 | 406 |

Across the tick, `props_at` is 19 calls of `MapPropsAt` (2,147 M with `MapCell` and `MapDesc`), and the box helpers are routines called 2 to 18 times each: `cell_of` 18 calls (1,188), `box_bottom` 4 (1,364), `box_right` 3 (1,017), `solid_at` 4 (2,102). On the coin8 tick, `take_coin` adds 2,868: three `settile`s through `MapSetTile` (1,718 with their queue appends, `QAppendEntry` 4 calls 1,461 in all with the HUD's text).

**Why it is dearer than S7.** S7 lowered by hand from the same table but inlined the small helpers, kept values in registers across statements and computed `props_at`'s cell once per row; the compiled code calls every `fn` through its static frame (copying each scalar argument and the result through memory), keeps no value in a register past its statement (patterns.md §1: temporaries in HRAM), and evaluates `props_at` per cell. These are exactly 05's levers and the optimization passes R7 leaves for later (inlining the box helpers and `cell_of`, which are one or two operations each, would remove most of the 18 + 4 + 3 + 4 calls). The figure is a baseline for them, measured before any.

## Sokoban

> **Added (2026-11-15, leaf `nKrsTG`, builder r7sok).**

`spikes/s4/sokoban.ldh` builds since leaf `nKrsTG`'s Sokoban forms (patterns.md Errata 36 to 44: a scene's `map` chosen from a top-level array, `cell 16` maps, a legend's `cell`, rings, tasks with waits, references and protocol walks, record equality, a `u16` hole, vector sums, unsigned division, scripts in bank 1), with `std.grid`'s bodies compiled as routines and its `slide` task inline at each `await`. The ROM agrees with the interpreter at every tick boundary under the key scripts of the program's tests S1 to S5 and S6's path, and under S7's `run600` below (`crates/ldh-oracle/tests/it/sok_built.rs`, pre-release; `ldh test --on rom` is not built, so the tests' `expect`s themselves are not run on the ROM).

```
LDH_GBCLI=../gbcli/target/debug/gbcli python3 -I -B scripts/r7_figures.py WORKDIR sokoban
```

gbcli `0.1.0 (SameBoy ea667ad+patches.1637b0eb)`; Apple M1; this leaf's tree. The script copies `spikes/s4/sokoban.ldh` into WORKDIR with placeholder art (`scripts/plat_art.py`'s figures: three hero frames, one crate frame, three flat 16x16 cell kinds; nothing committed), builds it with `ldh build`, and measures each scenario with `crates/ldh/examples/tick_costs.rs` (`ldh measure`'s own `measure_ticks`) as for the platformer. S7 measured level 3 from its start; here `level_no` is poked to 2 and Select pressed at tick 8, so the scene starts again on level 3 (ticks 8 and 9, the scene change and the display-off first tick, are listed apart), and S7's keys (`spikes/s7/s7.py` ▸ `SOKO_PATHS`, unchanged) count from tick 16. `ldh measure` itself takes no pokes, so it cannot reach level 3, and is not run. S7's `p-crate-crate` and `p-crate-wall` set their position by raw pokes of S7's own layout and are left out.

| scenario (S7's keys, level 3) | gameplay worst (tick) | % frame | mean | ticks over the frame | S7 `soko` (shared offset) |
|---|---|---|---|---|---|
| run600: shoves, a crate into the wall, free moves, walls, nine undos | 9,656 (306) | **55.0%** | 4,940 (28.1%) | 0 | 7,367 (42.0%) worst, 3,343 (19.0%) mean |
| p-wall: Right into the wall | 5,259 (17) | 30.0% | 4,518 (25.7%) | 0 | |
| p-free: Left onto floor | 8,500 (17) | 48.4% | 4,545 (25.9%) | 0 | |
| p-shove: Up shoves crate (5, 3) to (5, 2) | 9,513 (17) | 54.2% | 4,545 (25.9%) | 0 | |
| undo-shove: the shove, then B | 9,513 (17) | 54.2% | 4,552 (25.9%) | 0 | |

Apart from the gameplay worst, in every scenario: tick 0, 5,530 M (level 1's display-off first tick); tick 8, 6,819 M (the scene change); tick 9, 7,378 M (level 3's display-off first tick, its picture).

**Where the cycles go.** `run600`'s worst tick, 306, is the first tick of a shove (Left at tick 306): inclusive M-cycles, against S7's breakdown of its worst Sokoban tick ([S7](2026-11-07-spike-s7-kernels.md) ▸ "The worst Sokoban tick"):

| part | compiled | S7 hand-lowered |
|---|---|---|
| phase 3 (`P3_0`) | 5,897 | 4,605 |
| — the hero's walk (`K0_walk`: the `on press left` trail, `step` and `slide`'s first segment inline) | 5,383 | |
| —— `grid.push` (the shove path: `blocked` twice, `pushable_at`) | 1,644 | 1,443 |
| —— `grid.slide_px` (of which `DivU16`, the `u16 / u16` division) | 726 (584) | 308 (260, a `u16 / u8`) |
| —— `draw_hud`'s text (`TextQueue` 653, `TextU16` 309 for `{moves:3}`, `TextU8`, `TextLit`) | about 1,200 | 972 |
| —— the history ring's push (`RingPush`) | 164 | |
| — the scene's `wait until solved()` (`all(crates, on_target(…))`) | 315 | |
| phase 6 (`Phase6`: shadow OAM, 5 `ObjActor` calls, the hero's slot and the crate pool's four) | 3,018 | 1,831 |
| VBlank handler | 396 | |

**Why it is dearer than S7, and why it passes anyway.** The same causes as the platformer's (every `fn` through its static frame, no value kept in a register across statements, `props_at` per call), plus a `u16 / u16` division where S7 divided by a `u8` and the task's per-tick work through frame slots. But Sokoban's work is one hero's move a press, not a physics step every tick, so the compiled worst is 1.31 times S7's (the platformer's is 1.71 times) and stays under the gate.

## Caveats

- **The art is a placeholder.** The program declares sprites and a tileset with no files, so `scripts/plat_art.py` writes `fixtures/programs/assets/sprites/{hero,walker}.png` (every 16x16 frame paints both 8x16 units, so each actor draws two objects, as S7's ROM does) and `assets/tiles/level_tiles.png`. ldh-gb loads no tileset art yet, so the map's tiles are blank on screen; phase 6's cost does not depend on the pictures.
- **The scenario's setup is a poke, as S7's was.** The pokes write the hero's position and velocity, `lives` and `coins` at tick 8 by layout path, so the first measured tick runs from the poked state; the coin8 worst is that tick (the landing on the coin).
- **The first tick of a scene is left out of the gameplay worst** pending question 640, and listed. `ldh measure` today gates it, so its own figure for four scenarios is that tick's.

  > **Corrected (2026-11-15, leaf `cJbnRh`):** question 640 is ruled (a), and `ldh measure` lists a display-off tick apart and exempt, so its own figure is the gameplay worst in every scenario (above, under "`ldh measure` itself"). One part of a display-off tick still lands in the next tick's figure: the frame the first tick published is landed, and the LCD turned on, after the tick counter moves (ldh-gb runtime.asm ▸ MainLoop), so the tick after it is charged them: tick 1 is 16,091 M where the platformer's steady standing tick is 15,880, 211 M more, and its profile (`tick_costs` with PROFILE_TICK 1, against 2, under no keys) holds `FlushPublished` and `LcdOn`, a second HUD split and a larger drain, which tick 2's does not. That tick is gated, as the script's filter gated it.
- The program's own `test` blocks (F1–F8) have no ROM path (`ldh test --on rom` is not built); the agreement is on the frozen traces' inputs.
- **Sokoban** (added, leaf `nKrsTG`): its art is placeholder art written into WORKDIR, not committed; its tileset art is not loaded (the map's tiles show blank, as the platformer's); its figures are of level 3 reached by a poke and a restart, not S7's ROM's direct start; and S6's own scenario (each crate's `cell` set) has no input, since the interpreter's pokes do not reach a record's leaf, so its agreement test runs S6's path from level 1.
