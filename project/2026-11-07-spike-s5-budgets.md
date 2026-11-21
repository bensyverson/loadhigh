# Spike S5: static budgets against measured ROMs (2026-11-07)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them.

Job leaf `Nq7ijD`, under the [spikes plan](2026-11-07-spikes-plan.md). The method and criteria were registered before the run, in [design part 10](design/10-risks-spikes.md) ▸ S5 (risk R5, `ldh budget`'s credibility). The model follows [06](design/06-compilation.md) ▸ Budgets and Memory layout, [09](design/09-assets.md) ▸ Budgets, and `spikes/patterns.md` §8–§9. The ROMs are S7's platformer and Sokoban builds ([S7 finding](2026-11-07-spike-s7-kernels.md)) and S1's compiled-walk ROMs cw11 and cw64.

**Result. WRAM fails narrowly on how the records are placed. ROM data passes. OAM is exact only when the bound comes from the spawns. The static cycle estimate fails.**

- **WRAM.** The model gets every *byte of content* exactly right on both games. But the hand lowering spread its records out with gaps (16-byte starts, page-aligned maps and rings), and the design names no such placement rule. Against the lowering's extent, the model is **−7.7%** (platformer) and **−5.7%** (Sokoban), so both fail the 5% limit. The lowering's own placement rule, written as a model option, reproduces both extents exactly.
- **ROM.** Data passes exactly on both games. The code part is not modeled, because the table has no byte column.
- **OAM.** The design's capacity rule gives 6/6 on the platformer but 10 against 8 measured on Sokoban. Counting what the scenes spawn gives 8/8.
- **Cycles.** The bound is sound: it is never below what gbcli measures, and the walk model is exact. But it is loose. 7 of 14 platformer blocks and 6 of 10 Sokoban blocks are more than 25% over their measured worst. The worst cases are +175% on the VBlank handler and +65% / +74% on the whole tick. Every delta has one cause: **a worst path through each branch and callee, taken independently**, combines branches that cannot happen together (detail below). Part 10 lists what a FAIL changes, and the call is Ben's (see "What the FAIL changes").

All figures are M-cycles (1 M = 4 dots). The frame is 17,556 M.

## The frozen table

`shasum -a 256 spikes/patterns.md` gives **`ce0e0b694e3abd69a2f844d9a4c5ada04b3d302ed1f297e9f31308cec4f22fa4`**, the hash the brief names. I checked it before writing any model code and noted it on `Nq7ijD`. The file was not edited.

## What was run

- **gbcli** `0.1.0 (SameBoy ea667ad+patches.b0f50798)` at `/Users/ben/git/gbcli/target/release/gbcli`, the binary S1, S3 and S7 used. RGBDS 1.0.4.
- **Code** (throwaway; all of it is under `spikes/s5/`):
  - `decls.py` holds both games' declarations, hand-encoded from `spikes/s4/platformer.ldh`, `spikes/s4/sokoban.ldh` and 05's kernel signatures (the brief allowed this). It also holds the runtime's fixed WRAM, as S3's and S1's runtime declare it.
  - `model.py` computes WRAM per scene (§8 slots, the scene union, the page rule), the OAM worst case, ROM data and §9's compiled walk.
  - `wcet.py` is the static cycle estimate (below).
  - `games.py` holds per-ROM configuration: loop bounds, each trail's resume blocks, and the measured span for each block.
  - `s5.py` and `s5measure.py` are the driver.
  - `mkopcodes.py` writes `opcodes.json`, every SM83 opcode's length and cycles as `gbcli opcode '$NN'` reports them, so that no timing is typed by hand.
- **Reproduce** (gbcli runs sandboxed; the driver makes `WORKDIR/.gbcli/`):

  ```
  python3 spikes/s5/mkopcodes.py                # opcodes.json (once)
  python3 spikes/s5/s5.py build WORKDIR         # plat, soko, cw11, cw64 (.gb, .sym, .map)
  python3 spikes/s5/s5.py static WORKDIR        # the model -> WORKDIR/s5-static.json
  python3 spikes/s5/s5.py measure WORKDIR       # gbcli spans -> WORKDIR/s5-measured.json
  python3 spikes/s5/s5.py report WORKDIR        # the comparison tables -> WORKDIR/s5-report.json
  ```

  `measure` uses S7's scenarios, keys and pokes, by importing `spikes/s7/s7.py` without writing bytecode. For each scenario it boots to tick 8, sets checkpoint `start`, and runs `gbcli measure FROM..TO --at start --iterations N --keys K --frames 3000` (N = 600, or 20 for one-press scenarios). The OAM count is 40 `--read [wShadowOAM + 4i]` reads, 2 frames after `start`. Spans that happen once per press need N = 1. The driver's N = 20 found no complete span for those, and I re-measured them by hand on the driver's sessions: `gbcli measure 'TakeCoin..$181D' --session s5-plat-coin8 --at start --iterations 1 --keys "RIGHT@1 -RIGHT@30" --frames 3000 --dir WORKDIR`, then the same form for `HeroStep..$080E` (`s5-soko-p-shove`, 1 iteration), `SlidePx..$0887` (`s5-soko-run600`, 5) and `Undo..$040E` (`s5-soko-run600`, 6). The `$` addresses are each call site's return address in this build (`wcet.call_return`).

## The static cycle estimate: how it costs a block

06 ▸ Budgets defines the estimate as "the sum of per-op costs from the pattern table". `wcet.py` computes it over the built ROM. For each block it takes the shortest and the longest path from the entry to the `ret` (or to the span's end label), and adds each instruction's M along the path. That is the table's own sum: S1 and S7 lowered only rows and composites, the table says "nothing is peephole-merged across rows", and every row's cost is the sum of its instructions' timings. Working on the ROM instead of on a row list sidesteps three things: RGBDS macro expansion, the 32 composites, and the runtime routines.

- **The composites X1–X32** (S7's rows the table lacks) are costed per instruction, exactly as they are assembled. So the model treats them as if the table already had their rows. A pre-lowering model can't cost them at all until the table has those rows (DEVIATION 1).
- **Branches.** `min` and `max` are taken over both arms of every branch.
- **Calls.** A call is costed at the callee's own bound, computed once and charged at every call site. The bound does not depend on the caller's arguments.
- **Loops** are capped by the source's `max N` (a `while … max 3` header is visited at most 4 times). Runtime loops are capped by their constant (OAM clear 160, DMA wait 40, `DivU16U8` 16) or by their data's bound: the longest string piece, a pool's capacity, a u8's digits. `TextU8`'s digit loop has a whole-call cap of 30 visits for 255. The bounds are listed in `games.py`. An unbounded loop or an unannotated `jp hl` is an error that names its address, so no bound is guessed.
- **Indirect jumps.** Each walk's `rst $08` site is mapped to the resume blocks its trail can hold: its idle entry and its wait blocks, read from the scripts. `CallScene`'s `jp hl` is mapped to that phase's scene routine.
- **Two modeled routines.** S3's SP-threaded `DrainCore` is charged by 06's drain model: 5.5 M per unit of the worst static tick's queue charge (04 §7: length + E per entry, plus H). That is 43 units on the platformer (draw_hud's 12-byte text and three settiles) and 28 on Sokoban. The HRAM DMA routine is charged at its ROM copy's bound, 168.
- **Fixed per-tick costs** (06 ▸ Budgets):
  - **The compiled walk:** §9's per-shape counts, from the declared trail shapes (`model.walk`). It reproduces S1's measured walk exactly: **cw11 239, cw64 1,030** (S1's `python3 spikes/s1/s1.py sched WORKDIR cw11,cw64`: 239 and 1,030).
  - **The shadow OAM build:** phase 6, analyzed.
  - **The STAT handler's lines × 67:** 0 here. Neither scene has a raster band or a STAT split; S7 drew the HUD on BG row 0 (S7 D8).
  - **The VBlank handler:** analyzed, with the drain model above.

## Criteria (leaf Nq7ijD)

| id | criterion | result |
|---|---|---|
| 7bA | WRAM and ROM within 5%, OAM exact, on two games | **FAIL as written, on WRAM placement and on OAM's capacity rule.** WRAM: **−7.7%** (platformer, 2,160 vs 2,340) and **−5.7%** (Sokoban, 2,022 vs 2,145) against the lowering's extent. Every byte of the delta is placement padding: the model's content is exact, and with S7's placement rule the extent is exact too (616, 554). ROM: data **exact** on both games (771/771, 450/450, after one measuring artifact below). Code is not modeled. OAM: platformer **6 = 6**. Sokoban: capacity rule **10 vs 8**, spawn rule **8 = 8** |
| tQe | cycle estimate within 25% per block, each delta explained | **FAIL**: 7 of 14 platformer blocks and 6 of 10 Sokoban blocks are more than 25% over their measured worst (tables below). Each delta is explained, and they share one cause. Every static min ≤ measured min, and every static max ≥ measured max, so the estimate is a sound bound but a loose one |

## WRAM per scene

`model.wram` covers the runtime's fixed layer, `var`s, and static frames (S7 convention 1: everything that never waits gets its own frame, with no overlay). For the scene union it builds each scene record, the pools (§8 slots, §9 stride), the `ram` map shadows and the rings, and takes the largest scene. The measured figures come from `WORKDIR/<rom>.map`: `WRAM0` sections, plus the union's extent, which is the end of the last record placed by the lowering's `DEF`s (`spikes/s7/rom/plat/main.asm`, `spikes/s7/include/soko.inc`). The linker sees only the 768-byte `ds` that S7 reserved by hand, and S7 found that EXPORTed `EQU`s are absent from the `.sym`.

| item | platformer model | measured | Sokoban model | measured |
|---|---|---|---|---|
| queue lane (QSIZE 1,024 + 256 slack) | 1,280 | 1,280 | 1,280 | 1,280 |
| shadow OAM | 160 | 160 | 160 | 160 |
| hw state, rt wram | 38 + 50 | 38 + 50 | 38 + 50 | 38 + 50 |
| kernel frames | **175** (159 declared + 4 temps + 12 Lever-2) | 175 | **39** (36 declared + 3 walk counts) | 39 |
| vars + program frames | 21 | 21 | 24 | 24 |
| **fixed sections** | **1,724** | **1,724** | **1,591** | **1,591** |
| scene union, §8 packing | 436: record 4, Hero 32, Walker × 2 40, map 360 | extent **616** (reserved 768) | 431: record 9, ring 256, Hero 60, Crate × 4 64, map 42 | extent **554** (reserved 768) |
| union, S7's placement rule | **616** | 616 | **554** | 554 |
| union, 06's "pools page-aligned" | 1,128 | — | 1,066 | — |
| **total** | **2,160 (−7.7%)** | 2,340 | **2,022 (−5.7%)** | 2,145 |

Every slot size matches the lowering: Hero 32 and Walker 20, Hero 60 and Crate 16, and scene records of 4 and 9. **The deltas:**

- **The union's placement (−180, −123).** S7 starts each owner on a 16-byte boundary and each ring and map shadow on a page. §8 says only that a slot never crosses a page. 06's memory table says pools are "page-aligned", which would cost 1,128 and 1,066. The design names neither S7's rule nor a choice between its two readings, so the model can't know which one a compiler uses.
- **Frames the design doesn't name.** The 4 platformer temps (`solid_at`'s `cx`, `cy`, kept across `props_at`'s call), Sokoban's 3 walk counts and its 2 routine temps, and the 12 bytes of Lever 2's edge frames. Lever 2's frames sit in every build, base included, because S7's frame section is unconditional. I found these items by reading S7's frame labels. A pure-declaration model gets 159 and 36, which is −16 and −3 bytes (under 1% of the total).
- The fixed layer is the runtime's own declaration, so it matches by construction. The design says the queue lanes are sized "by the checker from the drain model's worst backlog" (Revision 3), but no runtime built so far sizes them that way.

## ROM by bank

Everything is in ROM0: 9,655 bytes used on the platformer (extent 10,031) and 6,879 on Sokoban (extent 7,049), from the `.map` summary. The model's data, from the declarations (flag pages, map row tables and cells, descriptors, the `Body` record, slot templates per spawn, pool address tables, scene tables), matches the `.sym` label spans byte for byte: **771 and 450**. The report first printed 759 and 438, because it measured `SceneInitTbl` up to the next label, `SceneWalkTbl` (4 bytes); the four tables are 16. The rest of ROM0 is the runtime (`hw code` 1,469 and `rt code` 987, both fixed), the header, guards and vectors (336), alignment gaps (376 and 170, from the page-aligned tables), and program code. **Code is not modeled**: the table gives cycles per row, not bytes, so a pre-lowering estimate of code size is impossible from it. After lowering, the compiler knows its code size exactly. So the 5% test on ROM only tests data and layout here (DEVIATION 2).

## OAM

06 ▸ Budgets defines the worst case as Σ pool capacity × objects per metasprite (16 × 16 in 8 × 16 mode = 2 objects). The measured figure counts shadow-OAM entries with Y ≠ 0, two frames after `start`, maximized over every scenario.

| scene | capacity rule | spawn rule (legend count) | measured |
|---|---|---|---|
| platformer Level (Hero 1, walkers[2]) | 6 | 6 | **6** |
| Sokoban Level 3 (Hero 1, crates[4]) | **10** | 8 (three `$` in the legend) | **8** |

The capacity rule is a bound, not a prediction: `crates[4]` holds three crates on level 3. It is exact only when every pool fills. With no `spawn` statement anywhere, the legend is the true worst, and the model gets it exactly.

## Cycles: the platformer

Static [min, max] from `s5.py static`; measured [min, max] over the five scenarios from `s5.py measure` (goto excluded; the scene-change tick is S7's `goto` row, and `ApplyScene` is charged 0 here). The measured worsts reproduce S7's to the cycle: step 6,838 here against S7's 6,913, which includes 70 M of argument stores, and the whole tick 13,535.

| block (span) | static | measured | max delta | ≤ 25% |
|---|---|---|---|---|
| control (`Control..ControlEnd`) | 424–823 | 439–571 | +44% | no |
| step (`Step..KernelEnd`) | 1,880–8,526 | 4,029–6,838 | +25% | yes |
| touch (`TouchBegin..TouchEnd`) | 904–4,344 | 2,184–3,435 | +26% | no |
| animate | 73–134 | 87–120 | +12% | yes |
| take_coin | 875–3,572 | 1,952 | +83% | no |
| Hero every frame | 13–13,315 | 13–8,854 | +50% | no |
| Walker every frame | 13–852 | 738–846 | +1% | yes |
| phase 1 | 89 | 89 | 0 | yes |
| phase 3 | 52–17,706 | 1,960–10,757 | +65% | no |
| phase 4 | 35–779 | 193–367 | +112% | no |
| phase 5 (no goto) | 25–271 | 115 | +136% | no |
| phase 6 | 1,023–1,673 | 1,564–1,670 | +0.2% | yes |
| tick (`TickBegin..TickDone`) | 1,327–20,646 | 4,055–12,936 | +60% | no |
| VBlank handler (`..AudioTick`) | 40–1,595 | 406–579 | +176% | no |
| whole tick (+ handler + 20) | 1,387–22,261 | 4,481–13,535 | +64% | no |

## Cycles: Sokoban level 3

| block | static | measured | max delta | ≤ 25% |
|---|---|---|---|---|
| grid.push call (`HeroStep.pc..pr`) | 205–1,836 | 269–1,576 | +17% | yes |
| step's first segment (Up site) | 446–4,790 | 1,259–3,040 | +58% | no |
| slide_px | 290–322 | 307–308 | +5% | yes |
| undo (on press b) | 11–3,468 | 1,595–2,423 | +43% | no |
| solved() | 43–793 | 196–389 | +104% | no |
| phase 1 | 89 | 89 | 0 | yes |
| phase 3 | 60–9,269 | 454–4,605 | +101% | no |
| phase 4 | 29 | 29 | 0 | yes |
| phase 5 | 25–271 | 157 | +73% | no |
| phase 6 | 1,043–2,133 | 1,829–1,831 | +16.5% | yes |
| tick | 1,349–11,919 | 2,680–6,831 | +74% | no |
| VBlank handler | 40–904 | 406–516 | +75% | no |
| whole tick | 1,409–12,843 | 3,106–7,367 | +74% | no |

## Every delta, explained

The model gets straight-line code exactly: phase 1, phase 4 on Sokoban, the walker body (+1%), slide_px, and phase 6 (+0.2%). Every delta above 25% has one cause: **a path's worst branch is chosen at each branch independently, and at each callee independently**. The traces come from `Analyzer.trace` (`WORKDIR/s5-static.json` ▸ `trace`, `routines`).

- **Flags that exclude one another.** `touch_row`'s `if p.hazard`, `if p.pickup && !hit.picked` and `if p.exit` are taken together on every cell (972 M per row). But in `tileprops level_tiles`, each tile kind carries exactly one flag. Touch's bound (4,258, over 3 rows) charges every visited cell as a coin, a spike and the door at once. The same holds in control (+44%): `accelerate`'s worst arm (189) and `try_jump`'s jump arm (342) are each costed at their worst, without knowing which ones a tick can take together.
- **Pixel tests every pair passes.** Phase 4's bound (779) enters the `on hit` handler on both pairs, with the stomp path. Measured play never overlaps both walkers at once.
- **Rare events in every tick.** Phase 5's bound frees a killed slot in every pool (271 against 115 or 157). Phase 3's bound resumes each trail at its costliest block: the hero's death sequence (`HeroB2W`, with `draw_hud` and the life lost) together with `take_coin` (3,572), the scene's first-tick `draw_hud`, and both walkers' `wait 30` kill.
- **Values at their type's range.** `draw_hud` prints `lives` and `coins` as u8s. The bound charges 3 digits and 25 subtractions each (TextU8 484); play prints one or two digits. That is most of take_coin's +83% (1,921 bound against 843 measured, S7).
- **The VBlank handler** (+75%, +176%): S3's `TearScan` walks the stopped group's records at worst (997 and 388). The drain is charged the whole worst tick's queue (236 and 154). The measured handler never stops mid-group in these runs, so `TearScan` exits early, and the drain that follows a coin tick is the 579.
- **The whole tick** sums all of the above.

None of these is a wrong row or a wrong timing. Every static min is at or below the measured min, and every static max is at or above the measured max: **the table's arithmetic held everywhere.** The looseness is the estimate's path model. A context-free worst path over code made mostly of small branching calls is far above any tick a game reaches.

## DEVIATIONS

1. **D1, the estimate costs the assembled ROM, not a row list.** By the table's own rule they are the same sum. The 32 composites are costed per instruction, as S7 assembled them, so they are priced as if the table had their rows. The frozen table alone can't estimate any block that uses one, and almost every kernel block does.
2. **D2, ROM code is not modeled.** The table has no byte column. Only data, the runtime's fixed sections and the alignment layout are compared.
3. **D3, WRAM's "measured" union** is the extent of the lowering's `DEF` placement. The linker sees only S7's hand-sized 768-byte reservation.
4. **D4, frames** follow S7's conventions (no overlay of static frames), not a frame-overlay pass the design might add. The temp and walk-count items were identified from S7's labels.
5. **D5, the drain** (`DrainCore`, SP-threaded) is charged by 06's 5.5 M per unit over a worst-tick queue charge hand-derived from the declarations' writes. It is not analyzed.
6. **D6, the scene-change tick** is excluded (`ApplyScene` charged 0), as S7 reported it apart from gameplay. The STAT term is 0, since neither scene has a band or a split.
7. **D7, Pong** (S1) is not used. It runs the retired runtime walk, not the compiled walk (see the brief's errors below). S1's compiled-walk ROMs, cw11 and cw64, check §9 and match exactly.
8. **D8, once-per-press spans** were re-measured by hand at 1–6 iterations (commands above), because the driver's 20-iteration measure found no complete span. The Sokoban step-segment span is the Up site's, so only Up presses count.
9. No file outside `spikes/s5/` and this doc was changed. `spikes/s7/s7.py` is imported read-only, with `sys.dont_write_bytecode`.

## What the FAIL changes

Part 10 ▸ S5: "the per-op cost table, or dropping the static cycle estimate from edition 1 (measure only)". Ben's call. The options, with figures:

- **Keep the estimate as a labeled bound.** It never under-reported here, so as a ceiling it is safe: 22,261 static against 13,535 measured on the platformer's whole tick (127% of the frame against 77%). But it would flag the platformer at every tick, and Sokoban at 73% against 42%. An author can't act on a figure that is 1.6–1.8× the truth.
- **Measure only for edition 1** (part 10's second option). `ldh measure` already attributes cycles to blocks through the `.sym`. On straight-line blocks the estimate is exact, so it costs nothing to keep there.
- **Keep the estimate, but give it the facts that cut the infeasible paths.** This is not in part 10, and it is not measured here; the leverage comes from the deltas above [I]:
  - per-tile flag exclusivity, which `tileprops` declares (touch's 4,344 would come down toward the 3,435 measured);
  - value ranges for printed fields;
  - "at most one of these handlers per tick" for death, pickup and scene-start blocks.

  That is a path-sensitive analyzer, which is a larger tool than "a sum of per-op costs".
- **The per-op table.** Its costs were right everywhere. It needs **the 32 composite rows** (S7) before any pre-lowering estimate can run at all, and a **byte column** for a pre-lowering ROM estimate.
- **WRAM's FAIL is a design gap, not a model gap.** The design should rule on one placement rule for owners, rings and map shadows (§8's packing, 06's page-aligned pools, or S7's 16-byte starts). The model then computes it exactly, as it already does for S7's rule (616 and 554). OAM should report the spawn-derived worst beside the capacity bound.

## WHAT IN THE BRIEF IS WRONG

- **"S1's pong, cw11, cw64 — the compiled-walk scenes":** Pong is not a compiled-walk ROM. S1's `rom/pong` runs the retired runtime `SchedWalk` (patterns.md §9 ▸ Retired), so only cw11 and cw64 are compiled-walk scenes. Those two carry stub bodies, so they check the walk and nothing else.
- **"the STAT handler's lines × 67 M per band line":** 67 is S3(c)'s frame-budget cross-check, which includes a halting test loop's wake. S3 measured **54 M per line** for the handler itself. 06's text still says 50. Here the term is 0 either way.
- **"WRAM … from the .sym/.map":** neither file can show the union's contents, because S7 reserved the union by hand and its `EQU`s are not in the `.sym`. The measured union comes from the lowering's source.
- **"OAM exact":** under 06's own definition (pool capacities), OAM cannot be exact whenever a pool is not full, as on Sokoban level 3 (10 vs 8).
- **The ROM criterion** can't test code against a table that has no byte column.
