# Spike S7: kernel performance, the whole tick (2026-11-07)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. The `plat` and `soko` ROM sources and every file they include are in `fixtures/roms/s7/`, which `crates/ldh/tests/it/measure_s7.rs` builds; `scripts/s7_reference.py` was retired with `s7.py`.

Job leaf `MYJqDT`, under the [spikes plan](2026-11-07-spikes-plan.md). The method and criteria were registered before the run, in [design part 10](design/10-risks-spikes.md) ▸ S7 (risk R7). The kernels lowered are [05](design/05-runtime-kernels.md) ▸ `std.platformer` ▸ The bodies and ▸ `std.grid` ▸ The bodies.

**Result. The platformer fails the 60% gate; Sokoban passes it.** The kernels were lowered from the frozen table the way a compiler would, with no hand-tuning. On that code, the platformer's level scene takes **77.1%** of the frame in its worst tick (the tick that picks up the 8th coin). Its run-and-jump ticks take **69.8%**, the kernel author's own worst case takes **69.6%**, and standing still takes **55.1%**. The gate is 60% (10,534 M-cycles). Sokoban level 3 takes **42.0%** at worst with `cell` at a shared offset, **42.1%** through a per-kind offset table, and **42.5%** with its walks looped over a list of kinds. No scene had a lag frame, except the paper scroller.

The authors' two levers were measured, and together they do not recover the platformer. `props_at` specialized for the constant map, plus box edges computed once per change of axis, bring movement ticks to **58.5–58.7%**, but the 8th-coin tick stays at **67.1%**. A third lever belongs to the runtime, not the kernel: S1's runtime clears all 160 bytes of shadow OAM every tick. Clearing only the unused tail as well takes movement ticks to about **53%**, and the coin tick to **61.7%**, still over the gate. Separately, the tick that applies a `goto` takes **90.8%**: its phase 5 is 13,479 M, made of S1's 10-M-a-byte clear of the scene union (about 7.7k) and the new scene's init copying its records and its 360-byte map shadow (about 5.8k). That is runtime code, not kernel code.

The paper scroller is a design input, not a gate. It runs at **107.4%** with 85 lag frames, and at **86.9%** with the levers and the OAM tail clear, against 85%. Its `ride` and its streaming are not built, so even this is a floor. Part 10 says what a FAIL changes, and the call is Ben's (see "What the FAIL changes").

Every figure below names the command that reproduces it. All figures are M-cycles (1 M = 4 dots). The frame is 17,556 M [V Pan Docs: 70,224 dots ÷ 4].

> **Update (2026-11-09, agent `spk`, job leaf `5C1zde`): phase 1 now masks opposing directions, and every whole tick is 20 M dearer. No verdict changes.** `include/rt7.inc`'s `ReadJoy` lacked S1's opposing-directions mask (04 §3; rulings ▸ Twelfth round 16, Fourteenth round 5: Up with Down, or Left with Right, reads as neither). It now calls `MaskOpposing`, copied from `spikes/s1/include/rt.inc` unchanged: branchless, **20 M a tick, constant** (call 6, body 10, ret 4). Re-measured with `python3 -B spikes/s7/s7.py all WORKDIR` (gbcli `0.1.0 (SameBoy ea667ad+patches.b0f50798)`, the same binary as the first run). The unmasked tree, copied to scratch and run with the same command, first reproduced every figure below exactly. Then, on all 50 scenarios of the 10 ROMs, `Ph1..Ph3` max went from 89 to 109, and `TickBegin..TickDone` min, max and mean, the whole tick's worst and mean, and the busiest `--frame-budget` frame each rose by exactly 20 M. Lag counts did not change, and neither did the end-state reads. The one exception is the scroller's run-right busiest frame (17,556 → 17,554), which is a frame that lags anyway. The percentages, old → new:
>
> - **Platformer, base (`plat`):** run-jump 69.8 → **69.9%** (12,255 → 12,275), stand 55.1 → 55.2%, ceiling 69.6 → 69.7%, coin8 77.1 → **77.2%** (13,535 → 13,555), goto 90.8 → 90.9%.
> - **Lever 1 (`platl1`):** 62.4 → 62.5, 51.1 → 51.3, 62.2 → 62.3, 70.8 → 70.9. **Lever 2 (`platl2`):** 66.1 → 66.2, 53.8 → 53.9, 65.9 → 66.0, 73.4 → 73.5. **Levers 1 + 2 (`platl12`):** 58.7 → **58.8**, 49.9 → 50.0, 58.5 → **58.6**, 67.1 → **67.2**. **Plus the OAM tail (`platl12o`):** 53.3 → 53.5, 44.5 → 44.6, 53.1 → 53.2, 61.7 → **61.8**, goto 85.5 → 85.6 (run-jump, stand, ceiling, coin8 in that order).
> - **Sokoban run600:** shared 42.0 → **42.1%** (7,367 → 7,387), per-kind table 42.1 → 42.2% (7,395 → 7,415), looped 42.5 → 42.6% (7,467 → 7,487).
> - **Scroller:** base run-right 107.4 → 107.5% (85 lag frames, unchanged), stand 96.0 → 96.1%; levers + OAM tail run-right 86.9 → **87.0%**, stand 78.3 → 78.5%. The margin against 85% goes from −1.9 to −2.0 points.
>
> The platformer still FAILS the 60% gate and Sokoban still PASSES. Movement ticks with both levers stay under 60% (58.6–58.8%), and the coin tick stays over it with every lever (61.8%). The tables below keep the first run's figures. For the 20 M, read the "phase 1 89 M" under "Where a worst tick goes" as 109 M. The push spans, the pair costs and the kernel spans do not include phase 1, so they are unchanged.

> **Update 2 (2026-11-09, agent `r19fix`, job leaf `HwXQiq`): the platformer's suspension and phase 4 are re-lowered from the current table, and every Level tick is 16 M dearer. No verdict changes.** `rom/plat/main.asm` lowered its scene's `suspend others` from Errata 3's rows: one test at the top of phase 3, and a second walk holding the scene's trail alone. Since then, Errata 4 asked for a test at the statement and a phase 4 skipped while suspended, Errata 5 for a second walk carrying every trail and F1's slot test in phase 4, and Errata 6 (`spikes/patterns.md`, SHA-256 `2344a4d188db0a83ca317a2eb1ebe57ac3c491e32e6acb2061efeb4a2cacb266`) for a freeze test before each `on hit` entry. Rulings ▸ Twenty-second round 2 ruled that last one. After the Nineteenth round, S2's interpreter diverged from this ROM (6 / 36 / 12 field-ticks). `LevelWalk` now tests the site's bit after the scene's trail. `LevelWalkS` carries the hero and both walkers under one CW_SUSP guard. `LevelCollide` returns at once while `wSuspend` is set, takes F1's slot test on the hero (once a pass, since no `on hit` here can kill) and on each walker, and puts K8's freeze test before the hero's `on hit`. The scene has no `emit`, so Errata 6's raise list does not apply. `python3 -B -I spikes/s2/plat_oracle.py WORKDIR` now agrees **0 / 0 / 0** with this ROM. Re-measured with `python3 -B spikes/s7/s7.py all WORKDIR` (gbcli `0.1.0 (SameBoy ea667ad+patches.b0f50798)`, the same binary). The tree before the change, copied to scratch and run with the same command, first reproduced the previous figures. Then, on all 25 platformer scenarios of the 5 builds:
>
> - **Phase 3 (`Ph3..Ph4`) is 9 M dearer on every Level tick**: min, max and mean each rose by exactly 9. That is the test at the statement on its run path (`ld a, [wSuspend]` / `and 1` / `jp nz`, 4 + 2 + 3; the CW_SUSP at the statement row).
> - **Phase 4 (`Ph4..Ph5`) is 7 M dearer on every Level tick**: min 193 → 200 or 203 → 210. That is the pass's suspension test (`ld a, [wSuspend]` / `and a` / `ret nz`, 4 + 1 + 2). F1's slot test costs the same as K6's on a live slot (9 for the hero, 7 for a walker), and, by count, 2 M more on a free walker slot (8 against 6). Its max rose by 15 (367 → 382, 330 → 345), the 7 plus **8 for the freeze test** on an overlapping pair. The pair span `LevelCollide.pair..LevelCollide.next` max went from 172 to 180 (FVf below: a hit is now **107 M** plus the handler, and a pass's prologue 56 M rather than 49, by count). Pairs that miss are unchanged.
> - **The whole tick's worst rose by 16 M** on run-jump, ceiling and coin8 (9 + 7) and by 24 on stand, whose worst tick enters the hero's `on hit` (+ 8). The goto tick's worst is unchanged, and its mean rose by 14. Lag counts did not change, and neither did any end-state read. `--frame-budget`'s busiest frame rose by the same 16 or 24, and the goto scenario's did not move.
>
> The percentages, old → new (run-jump, stand, ceiling, coin8, and goto where it moved): **`plat`** 69.9 → **70.0**, 55.2 → 55.3, 69.7 → 69.8, 77.2 → **77.3** (13,555 → 13,571), goto 90.9 unchanged. **`platl1`** 62.5 → 62.6, 51.3 → 51.4, 62.3 → 62.4, 70.9 → 71.0. **`platl2`** 66.2 → 66.3, 53.9 → 54.1, 66.0 → 66.1, 73.5 → 73.6. **`platl12`** 58.8 → **58.9**, 50.0 → 50.1, 58.6 → **58.7**, 67.2 → **67.3**. **`platl12o`** 53.5 → 53.5 (9,385 → 9,401), 44.6 → 44.8, 53.2 → 53.3, 61.8 → **61.9**, goto 85.6 unchanged. Sokoban and the scroller were not touched, and their figures are identical.
>
> > **Corrected (2026-11-09, `spikes/patterns.md` Errata 7, leaf `mk5GSM`).** The 8 M freeze test before the Hero's `on hit` was dead code, and it is dropped. No `on hit` in this scene reaches a suspend site, so no bit can be set within the pass, and the pass returns at its top while one is set. §10 lets the compiler leave the test out there. With it gone, the pair span's max is back to 172 M (from 180) and `Ph4..Ph5`'s max is 374 and 337 M (from 382 and 345), and only stand's worst tick moves: `plat` 55.3% (9,707 M), `platl1` 51.3, `platl2` 54.0, `platl12` 50.1, `platl12o` 44.7. Every other percentage above stands. Measured with `python3 -B -I spikes/s7/s7.py all WORKDIR`. `python3 -B -I spikes/s2/plat_oracle.py WORKDIR` still gives 0 / 0 / 0, and the four calibrations diverge as before.
>
> The platformer still FAILS the 60% gate. Movement ticks with both levers stay under it (58.7–58.9%), and the coin tick stays over it with every lever (61.9%). The estimate this leaf carried was "about 9 M per Level tick (the guard)", from the S2 finding's Update 6, which also gave 2 M per free slot in phase 4. Both are as measured, but the estimate left out phase 4's suspension test (7 M a tick) and Errata 6's freeze test, which is new (8 M per entered pair). The tables below keep the first run's figures. Add 16 M to every platformer whole tick (24 to stand), 9 to its phase 3 and 7 to its phase 4. **Not re-lowered:** Sokoban's `suspend others` (`include/soko.inc`) is still Errata 3's. It has no emit and no `on hit`, so re-lowering would add the test at the statement (about 9 M a tick) and a guard in a second walk that runs only on its win screen. No oracle compares it.

> **2026-11-15 (leaf `IWNaTi`): the platformer's figures above have moved by 39 M; Sokoban's have not.** Re-run with `python3 -B -I scripts/s7_reference.py WORKDIR plat:run-jump plat:coin8 soko:run600` (debug gbcli built 2026-11-13), `plat`'s run-jump whole tick is 12,330 M (70.2%) and coin8's 13,610 M (77.5%), each 39 M over the figures above. Sokoban's run600 is 7,387 M as recorded. The cause was not traced. The one later change to the platformer ROM on record is `PlatDraw16`'s ruled animation counter (leaf `Hn3eEA`). No verdict moves. `ldh measure` equals this spike's busiest `--frame-budget` frame on all three ([finding](2026-11-15-ldh-measure-against-s7.md)).

## The frozen table

- `spikes/patterns.md` has SHA-256 **`ce0e0b694e3abd69a2f844d9a4c5ada04b3d302ed1f297e9f31308cec4f22fa4`** (`shasum -a 256 spikes/patterns.md`). This is the hash after Errata 2 (the compiled walk and 04 §6's `rand`). I checked it before writing any `.asm`, recorded it in a job note on `MYJqDT`, and the file did not change during the spike.
  > **2026-11-09 (Update 2):** the platformer's suspension (`LevelWalk`, `LevelWalkS`) and phase 4 (`LevelCollide`) are now lowered from the table as amended by Errata 6 (SHA-256 `2344a4d188db0a83ca317a2eb1ebe57ac3c491e32e6acb2061efeb4a2cacb266`). The rest of every ROM is still as lowered from `ce0e0b69…`.
- **Every op lowers through a table row where one exists.** Where none does, the op lowers through a *composite*, which is a table defect, named X1–X32 in `spikes/s7/include/rows7.inc` and listed below under "Table defects". A composite uses only the table's own instruction forms, and its cost is counted per instruction. The table has rows for 1-byte ops, `px += imm` and `px` compares against an immediate. It has almost none for 16-bit (`fx`, `i16`) operands, references, shifts, `ceil`/`floor` or conversions. Both kernels are mostly made of these ops. So the composites carry much of the result, and part 10's "nothing peephole-merged across rows" still holds within them.

## What was run

- **gbcli** `0.1.0 (SameBoy ea667ad+patches.b0f50798)`, at `/Users/ben/git/gbcli/target/release/gbcli`, which is the binary S1 and S3 used. RGBDS is 1.0.4. Every measurement is deterministic, and the re-run of the whole suite from the final code reproduced the earlier figures exactly.
- **Code** (throwaway; everything is under `spikes/s7/`):
  - `include/rt7.inc` is S1's `spikes/s1/include/rt.inc`, copied because S1's tree is frozen to edits. It changes the following:
    - `DRAIN_B` is 170 (rulings ▸ Tenth round 3; S1 used 176).
    - The retired `SchedWalk` is dropped. Phase 3 is the compiled walk of `spikes/s1/include/cw.inc` (§9), included unchanged.
    - There are measurement labels around the tick and each phase.
    - The tick's commit group header is appended lazily, on the tick's first queued write (04 §7).
    - It adds three runtime routines: `PropsAt` (PG-1), `SetTile` and `DrawActor16`. `DrawActor16` builds phase 6 at 24-bit `px` with a camera, and the phase-5 pool pass now applies kills.
    - It adds an optional `RT_OAMTAIL` (the runtime lever).
    - S1's `Rand0`/`Range` are unchanged, and none of these scenes calls `rand`.
    - (**2026-11-09**) `ReadJoy` calls S1's `MaskOpposing`, copied, as `rt.inc`'s does (the update under the opening).
  - `include/rows7.inc` holds the composites (X1–X32), Lever 1's specialized read, and the frozen rows that S1's macros lacked (C8, L5, L6, L7, S7, S8, W7 and T6 as Errata 2 states it).
  - `include/platformer.inc` is `std.platformer` lowered: `control`, `accelerate`, `apply_gravity`, `try_jump`, `step`, `move_x`, `move_y`, `touch`, `touch_row`, `solid_at`, `col_blocks`, `row_blocks`, the four box edges, `cell_of` and `cell_start`. One source line per comment, with its rows below it. `LEVER_PROPS` and `LEVER_BOX` select the levers.
  - `include/grid.inc` is `std.grid` lowered: `push`, `place`, `ahead`, `blocked`, `same`, `pushable_at`, `at`, `cell_px`, `slide_px`, and a `u16 / u8` division routine. `PERKIND` and `KINDLOOP` select the offset layouts.
  - `include/soko.inc` is Sokoban level 3, read the way 05 ▸ "Sokoban's call sites" reads it: G-1's recommendation, `grid.same` for `==`, and PG-1's `.goal`.
  - The ROMs are `rom/plat` (platformer), `rom/platl1`, `rom/platl2`, `rom/platl12` and `rom/platl12o` (the levers), `rom/soko`, `rom/sokot` and `rom/sokotl` (the three layouts), and `rom/scroll` and `rom/scrolll12o` (the scroller). `rom/scroll/level1.inc` is generated by `s7.py` from the transcription.
  - `s7.py` is the driver.
- **Reproduce every figure** (gbcli runs sandboxed; the driver makes `WORKDIR/.gbcli/` itself):

  ```
  python3 spikes/s7/s7.py check WORKDIR    # kernel sanity: F1, F2
  python3 spikes/s7/s7.py all WORKDIR      # every ROM and scenario -> WORKDIR/s7-all.json
  python3 spikes/s7/s7.py <rom> WORKDIR    # one ROM: plat, platl1, platl2, platl12, platl12o, soko, sokot, sokotl, scroll, scrolll12o
  ```

  For each scenario, the driver boots to tick 8, applies the scenario's `--poke`s and saves the checkpoint `start`. It then runs `gbcli measure <SPAN> --at start --iterations N --keys K --frames 3000` for every span (N = 600, or 20 for one-press scenarios), `gbcli run --at start --frames 600 --keys K --frame-budget` for lag frames, and `--profile` for per-routine calls and costs. `gbcli build` writes its objects under `spikes/s7/build/`, and the driver deletes that directory after each build.

## Method: the whole tick

- **The whole tick** is the worst `TickBegin..TickDone` plus the worst `VBlankHandler..AudioTick`, plus 20 M (the interrupt dispatch 5 and `jp` 4 before the handler, and `ret`, `pop af` and `reti` after it). `TickBegin..TickDone` is all of the main code's work for one tick: `QTickBegin`, phase 1 (the joypad latch), phase 3 (the compiled walk, the kernel calls and their queue appends), phase 4 (the collision pairs), phase 5 (the lifecycle and any `goto`), phase 6 (the shadow-OAM build) and `Publish`. Summing the two maxima is conservative, because the handler's worst (a drain of the previous tick's writes) and the tick's worst need not fall in the same frame.
- **The cross-check** is `--frame-budget`'s busiest frame: active (non-HALT) cycles per frame, which counts everything the CPU did, the handler included. It agrees with the sum to within 1.1% wherever no frame lags. **Lag frames** are frames in which the CPU never halted.
- **The phase spans** are `Ph1..Ph3`, `Ph3..Ph4`, `Ph4..Ph5`, `Ph5..Ph6` and `Ph6..PhEnd`. The **kernel spans** are `KernelBegin..ControlEnd` (the `control` call with its argument stores), `ControlEnd..KernelEnd` (`step`, the same), `TouchBegin..TouchEnd` and `WalkEF..WalkEF.go`. The push spans are `HeroStep.pc..HeroStep.pr` (the `call` to `push` and its return).
- The VBlank handler is S3's, unchanged (`hwlayer.inc`), at B = 170. Its `AudioTick` is a bare `ret` without `MUSIC`, so **no music driver is counted** (deviation D12).

## Criteria (leaf MYJqDT)

| id | criterion | result |
|---|---|---|
| AOQ | worst tick ≤ 60% of the frame on the platformer scene and Sokoban level 3, with no lag frames | **FAIL on the platformer**: worst **77.1%** (13,535 M, the 8th-coin tick). Running and jumping reach **69.8%**, the author's worst case **69.6%**, standing **55.1%**. A `goto` tick reaches **90.8%** (phase 5 alone 13,479 M: the union clear and the new scene's init), which is runtime code. **Sokoban PASS**: **42.0%** (shared offset), **42.1%** (per-kind table), **42.5%** (looped walks). **No lag frame** in any platformer or Sokoban run |
| vfK | the paper scroller's worst tick is reported against 85%, as a design input, not a gate | **Reported, over 85%**: **107.4%** with 85 lag frames as lowered. With both levers and the OAM tail clear, **86.9%** and no lag. `ride` and streaming are unbuilt, so both are floors (below) |
| hkU | the shared-offset and per-kind-table lowerings of grid.push are both measured | **PASS**: both, and the looped-walk table form as well, on every path (below). The table adds **7 M per dynamic-kind access** |
| FVf | collision-pair cost at 24-bit px is reported per pair | **PASS**: **58–63 M** per pair when x misses (the common case), **95–100 M** when x overlaps and y misses, **99 M** plus the handler on a hit, plus 49 M per pass for the older owner's coordinates (below) |

## The platformer's level scene

The scenes come from `spikes/s4/platformer.ldh`: the hero, two walkers, eight coin tiles, the door, and the scene's `wait until won`. The kernel was first checked against the bodies' own model (`s7.py check`). Holding Right gives `vel.x` = 0.125, 0.25, … 1.5 at frame 12, then 1.5 from there on (F1). A full jump from (76, 120) rises **34.0 px** (F2), with exactly the y sequence 116, 112.25, 108.75, … 86.0, 86.0, 86.25, … 120.

**The level as transcribed traps the hero at START** (a corpus defect, reported for S4). Row 13's wall caps a jump from START at 9 px, and the spikes in columns 6–7 fill the floor, so a hero that runs from START dies, and so does every respawn. Gameplay scenarios therefore start the hero on the open floor at x = 72, as F1–F3 do, with `lives` poked to 99 so that no GameOver scene change lands inside the 600 ticks. The `goto` tick is measured on its own.

`python3 spikes/s7/s7.py plat WORKDIR` (base build). The whole tick is TickBegin..TickDone max + handler max + 20.

| scenario (keys, pokes) | whole tick worst | % frame | mean | lag | busiest frame (`--frame-budget`) |
|---|---|---|---|---|---|
| run-jump: from x 72, Right/Left with 10 jumps, 600 ticks | 12,255 | **69.8%** | 7,908 (45.0%) | 0 | 12,192 |
| stand: from START, walkers active | 9,671 | **55.1%** | 8,589 (48.9%) | 0 | 9,608 |
| ceiling: the author's worst case, a rising jump into row 7's block while running right, from (52, 66.5), vel (1.5, −4) | 12,215 | **69.6%** | 11,501 | 0 | 12,244 |
| coin8: F6's setup (coins 7), hero landing on the coin at (64, 112) while running | 13,535 | **77.1%** | 11,050 | 0 | 13,391 |
| goto: the last life lost on the spikes, `goto GameOver`, then Start back to Level | 15,944 | **90.8%** | 6,883 | 0 | 15,881 |

**Where a worst tick goes** (ceiling, base build): phase 3 9,610 M, of which `step` is 6,913, `control` 615, two walkers 768 each, and the walk, argument stores and `animate` the rest. Phase 6 is 1,650 M: 960 for S1's 160-byte OAM clear and about 200 per drawn actor. Phase 4 (2 pairs) is 203 M, phase 1 89 M, phase 5 115 M, and the handler 406 M. On the coin tick, `take_coin` adds 1,952 M: three `settile`s at 332 M each, including their queue appends, and `draw_hud` at 843 M, of which the text pieces take most and the queue append 243.

### Against the kernel author's estimates (05 ▸ std.platformer ▸ Cost)

| figure | estimate [I] | measured [V] | delta, and why |
|---|---|---|---|
| `control` | 500–600 | 439 standing, 487–619 running (`KernelBegin..ControlEnd`, its 42 M of argument stores included) | in range |
| `step`, standing | ≈ 3,400 | **4,104** (`ControlEnd..KernelEnd`, 70 M of argument stores included; profile 4,029) | **+21%** |
| `step`, running on flat ground | ≈ 4,300 | 4,780 mean over the run-jump scenario | +11% |
| `step`, worst (3 × 3 cells, both axes snapping) | ≈ 5,900 | **6,913** (ceiling max) | **+17%** |
| `props_at` per call | ~175 | **124**: the routine 74 (profile, `ret` included) + the call 50 (X22: four argument bytes to `hT`, the handle, `call`) | **−29%**: a row table in the map descriptor replaces "row × 20 by shifts" |
| `props_at` calls a tick (hero) | 8–15 | 5 standing, 11 in the ceiling case (plus 4 for the two walkers' probes) | in range |
| `touch` share of `step` | ~40% | 53% standing (2,184 of 4,104), 50% worst (3,435 of 6,913) | higher: 4 box edges and 4 `cell_of`s, re-derived |
| `props_at` share of `step` | ~half | 15–25% | the cost is elsewhere (next paragraph) |
| one hero | 4,000–6,500 (23–37%) | 4,600–7,500 (26–43%) | +15% |

**Where the extra goes.** The estimate expected half of `step` to be `props_at`, and assumed fns cost about what their bodies cost. The measured cost is in three other places:

- **Static-frame argument forwarding.** Every call stores each argument into the callee's frame (XFWD: L6 + S8 = 20 M per 2-byte argument). `step` forwards 4 arguments to each of `move_x`, `move_y` and `touch`. Each box-edge call takes 2 more, each `col_blocks` or `row_blocks` 4–5, and each `touch_row` 6.
- **`cell_of` and the box edges as calls.** `cell_of` is called about 15 times a tick, at 26 M of body plus 26 M of call, argument and result. A box edge costs 52–126 M of body plus about 56 M of call overhead, and `step` calls 8–11 of them.
- **Generic 16-bit loop tests.** Every `while r <= r1 max 3` is a signed 16-bit compare (X8, 20–22 M) on each pass.

None of this is slow code by hand-tuning standards. It is what the table produces for a body that is mostly calls of small `fn`s over 16-bit values.

### The levers (05 ▸ "The levers, if S7 finds it too slow, in order")

- **Lever 1, `props_at` specialized for the constant map** (`LEVER_PROPS`, `rom/platl1`). The read is inlined, with the map's width, height, row table (page-aligned) and flag table as immediates (X33 `XPROPS_K`, 58 M on the in-map path, against 124). The specialized fns take no map parameter, so its forwarding disappears too. This is a compiler optimization: `level` is a compile-time handle.
- **Lever 2, box edges computed once** (`LEVER_BOX`, `rom/platl2`). Each axis's two edges are computed once per change of that axis (`EdgesX` after an x move or snap, `EdgesY` after a y move or snap, and both at `step`'s entry). `move_x`, `move_y` and `touch` read the kept edges. This one is **a change to 05's bodies**, a restructuring of the kernel, not something a compiler infers.
- **The runtime lever, the OAM tail** (`RT_OAMTAIL`, `rom/platl12o`). Phase 6 draws from entry 0, then hides only the entries the last tick used past this tick's end, instead of zeroing all 160 bytes first. This changes §10's runtime, which part 10 does not gate.

The end state of every scenario (hero position and velocity, both walkers' x, lives, coins) is **identical across all five builds**, so no lever changes a bit of behavior. `python3 spikes/s7/s7.py <rom> WORKDIR`:

| build | run-jump | stand | ceiling | coin8 |
|---|---|---|---|---|
| base (`plat`) | 69.8% | 55.1% | 69.6% | **77.1%** |
| Lever 1 (`platl1`) | 62.4% | 51.1% | 62.2% | 70.8% |
| Lever 2 (`platl2`) | 66.1% | 53.8% | 65.9% | 73.4% |
| Levers 1 + 2 (`platl12`) | **58.7%** | 49.9% | **58.5%** | **67.1%** |
| Levers 1 + 2 + the OAM tail (`platl12o`) | 53.3% | 44.5% | 53.1% | **61.7%** |

Lever 1 saves 7.4 points (about 1,300 M) on a moving tick. Lever 2 saves 3.7 points (about 650 M). The OAM tail saves 5.4 points (942 M). **The two kernel levers recover movement ticks (58.5–58.7%) but not the coin pickup (67.1%), and the OAM tail does not recover it either (61.7%).** The coin tick's excess is not kernel code. It is `take_coin`'s three `settile`s and `draw_hud`'s text (1,952 M together), written by the game author on top of a 9,800 M movement tick.

## Sokoban level 3, and grid.push under both layouts

`spikes/s4/sokoban.ldh`'s level 3, with the hero at (5, 4) and crates at (2, 2), (5, 3) and (3, 4). Up pushes crate (5, 3) to (5, 2), and B undoes it: positions and `moves` were checked by reads before measuring. The 600-tick run (`run600`) holds 25 presses: shoves, a crate into the wall, free moves, shoves onto a target, walls, and six undos. The one-press scenarios take one path each, from the start or from a poked position.

`python3 spikes/s7/s7.py soko WORKDIR` (shared offset), `… sokot WORKDIR` (per-kind table, walks unrolled kind by kind), `… sokotl WORKDIR` (per-kind table, walks looped over a list of kinds):

| | shared offset | per-kind table, unrolled | per-kind table, looped |
|---|---|---|---|
| **run600 whole tick, worst** | **7,367 (42.0%)** | **7,395 (42.1%)** | **7,467 (42.5%)** |
| run600 mean | 3,343 (19.0%) | 3,344 | 3,345 |
| lag frames | 0 | 0 | 0 |

**`push` per path** (`HeroStep.pc..HeroStep.pr`: the `call` to `push` and its return; the argument stores before it add about 80 M):

| path | estimate, shared | **shared** | estimate, table unrolled | **table unrolled** | estimate, table looped | **table looped** |
|---|---|---|---|---|---|---|
| into a wall | ≈ 390 | **288** | ≈ 400 | **295** | ≈ 400 | **295** |
| onto a free cell | ≈ 715 | **641** | ≈ 735 | **655** | ≈ 790–840 | **679** |
| shoves a crate (slot 1 of 3) | ≈ 1,460–1,640 | **1,443** | ≈ 1,500–1,720 | **1,471** | ≈ 1,590–1,880 | **1,511** |
| crate blocked by a crate | ≈ 825–1,300 | **877** | ≈ 835–1,320 | **884** | ≈ 865–1,470 | **908** |
| crate blocked by a wall | (same row) | **725** | | **732** | | **748** |

**Deltas.** The estimate's "call into push ~30 M" includes the argument stores, and the measured spans exclude them. Adding the 80 M back, the wall path is 368 against 390 (−6%), the free path 721 against 715, and the shove 1,523, inside its range. `blocked` measures 120 M against the estimate's ~245, because `props_at` is 124 rather than 175 and `c.x as i16` is 8 M rather than a call (X29).

The per-kind table costs **11 M per dynamic-kind access against A4's 4**, so +7: the kind byte is at +0 of the base that is already in HL (X28). The estimate said 10–19 M. The unrolled table adds exactly 7 per access: 1 access on the wall path, 2 on the free path (`ahead(mover.cell…)`, `mover.cell = to`), and 4 on a shove (`place`'s two as well). The looped walk adds about 8 per visited slot on top. At most that is **+68 M (+4.7%)** on a shove.

**The worst Sokoban tick** is a shove or an undo with its HUD. `push` (1,443), the first slide step (`slide_px` 308 M, of which the `u16 / u8` division is 260, plus `DirScale` 59), `face`, `any(Pushable, …)`, the history ring and `draw_hud` (972 M with the padded `{moves:3}` piece) come to 4,605 M in phase 3. Phase 6 adds 1,831 (OAM clear 960 + 4 actors), and the handler 516 on the drain tick. **The layout choice is not what decides R7 for the grid kernel.** Its worst press is 42% of a frame on any layout.

## The paper scroller (design input, not a gate)

`python3 spikes/s7/s7.py scroll WORKDIR` and `… scrolll12o WORKDIR`. The setup:

- Level 1 of `spikes/s4/scroller.ldh` (128 × 17), as a RAM shadow.
- The hero, six walkers (the legend's three plus three near START, to fill `walkers[6]`, the scene part 10 names), the lift at column 55 running its script, and the checkpoint.
- The scene's `every frame` (the camera's dead zone, its clamp and the HUD `text` on every tick).
- Seven collision slots for the hero (6 walkers + 2 checkpoints).
- Keys: Right held for 600 ticks, with a jump every 40.

| build | scenario | whole tick worst | % frame | mean | lag |
|---|---|---|---|---|---|
| base | run-right | 18,856 | **107.4%** | 13,324 (75.9%) | **85** |
| base | stand | 16,857 | 96.0% | 13,853 (78.9%) | 0 |
| Levers 1 + 2 + OAM tail | run-right | 15,248 | **86.9%** | 10,597 (60.4%) | 0 |
| Levers 1 + 2 + OAM tail | stand | 13,753 | 78.3% | 11,411 (65.0%) | 0 |

**What costs.** Six walkers at about 845 M each (two `solid_at`s), `step` at 4,121–6,957, the camera and HUD at 1,144 a tick (the `text` alone is about 840, and it queues a write every tick), `lift_under` at 188, eight collision slots at 480–939, and phase 6 at 1,762–2,384 for 9 actors.

**What I could not measure, so the figures above are floors:**

- **`ride`** has no body in 05.
- **Streaming**: the column writes as the camera moves, the `edits 64` log that `props_at` would also have to search on a ROM map in bank 2, and despawn by distance. None is built.
- **The death sequence's `race` and `cut`** are lowered as a plain T wait.
- **Lifts**: only one lift is spawned.

Against 85%, the scroller does not fit even before these are added, unless both levers and a cheaper runtime phase 6 are in. Then the margin left is −1.9 points, which streaming must come out of.

## Collision pairs at 24-bit px (FVf)

§10's pass, per ordered pair, tests the pixel (integer) parts of the 16.8 `px` positions. For each axis it does a 16-bit subtract and a biased unsigned range test (`PAIR_AXIS` in `rom/plat/main.asm`; deviation D9).

| path | M per pair [I, instruction count] | measured [V] |
|---|---|---|
| slot test + x misses on the high byte | 40 + 18 loop step = **58** | `LevelCollide.pair..LevelCollide.next` min **40** (`s7.py plat`) |
| slot test + x misses on the low byte | 45 + 18 = **63** | the same span, 45 |
| x overlaps, y misses | 7 + 37 + 33–38 + 18 = **95–100** | — |
| a hit | 7 + 37 + 37 + 18 = **99** + the `on hit` handler | span max 172 (hit with the guard returning early) |
| per pass | **49** (the older owner's 2 × 2 bytes copied once) | phase 4 with 2 non-overlapping pairs: **203** (`Ph4..Ph5` min), = dispatch ~25 + 49 + 2 × 63 |

So at 24 bits a pair costs **about 60 M when it misses on x, about 100 M when it overlaps on x**, and the backlog's shmup with "50-odd pairs" would spend **3,000–5,000 M (17–28% of the frame)** in phase 4 alone. A `pos16` (8.8) position makes each axis an 8-bit subtract and compare, about 16 M against 37, so about 40 M a missing pair [I]. The slot test and the loop step (25 M) do not shrink. This is the number the backlog item "16-bit positions per kind" asked for.

## Lowering conventions S7 had to choose (the table is silent)

1. **Frames of procs and fns that never wait are static WRAM** (class `var`, `[nn]`). The table's `loc` is "DE + k, the frame inside the owner record", which only fits a script's frame. K1 says "callee frames are nested static slots", and S1 assumed such procs need no space in the actor. Arguments are stored into the callee's frame before the `call` (K1).
2. **`inout`, actor and read-only record parameters are 2-byte addresses** in that frame (K2). `rarg` is "load the address, then `ref.f`" (X1 + A4). `k: Body` and `pos: v2` (read-only records) go by address, not by copy.
3. **A record result** (`Hit`) is the callee's static return slot, copied by the caller (M1 per byte). A 2-byte record (`Cell`) travels in BC, like an `i16`.
4. **A value an op leaves in BC or A** is consumed by the immediately following store or `Return` without a `tmp` round trip. Otherwise it goes through `hT` (§1: "die at every op boundary unless a row says it leaves a result there").
5. **A4 at offset 0 is folded**: no `add 0`.
6. **A protocol walk** (`for p in Pushable`, `any(Pushable, …)`, `all(crates, …)`, `for g in Gridded`) is CW_POOL's slot test and step, with the walk variable in DE (DE saved around the walk) and the loop count in a static byte, because the body's calls clobber BC.

## Table defects (every construct with no row)

Each is lowered as named, and none was hand-tuned. The X-ids are in `spikes/s7/include/rows7.inc`.

| id | construct | lowered as | M |
|---|---|---|---|
| X1 | `rarg`: an address held in a frame slot, to HL | `ld hl, nn` / `ld a, [hl+]` / `ld h, [hl]` / `ld l, a` | 8 |
| X2–X4 | storing an argument's address (a field's, a constant's) | S8's form from HL; A1 + that; S6 × 2 | 10, 15, 12 |
| X5 | 2-byte `tmp` load/store | L6/S8 with `ldh` | 8 |
| X6 | 2-byte `ref.f` load/store | A4 + L7/S7's bytes | 9 |
| X7 | 16-bit `+=`/`-=` of a register operand (`vel.x += k.accel`) | W7 with BC | 10 |
| X8 | signed 16-bit compare of two operands | C11's method at 2 bytes | 20 / 22 |
| X9 | 16-bit `== 0` | `ld a, [hl+]` / `or [hl]` | 5 |
| X10–X11 | `i16 + u8` (the mixed-width row) | add/adc 0 | 6, 12 |
| X12 | `i16 − i16`, `i16 + i16` in registers | through HL | 14 |
| X13 | shifts (`cell_of`'s `>> 3`, `cell_start`'s `<< 3`, `cell_px`'s `<< 4`): **the table has no shift row at all** | `sra b` / `rr c` per step; `sla c` / `rl b` | 4 per bit |
| X14 | `px += fx` (fx → px sign extension; W4 is i8 only) | sign to `hT7`, then the chain | 25 |
| X15–X19 | `floor`, `ceil`, `as i16` of a `px`; `i16 → px` | byte moves, a frac test, `inc bc` | 6–27 |
| X20–X21 | copying a `px` field to a frame slot | M1 per byte | 20, 24 |
| X22 | **`props_at`'s call** (PG-1, unruled: a runtime routine, as S1's D2 lowered routines the table lacks) | four argument bytes to `hT0..3`, the handle in HL, `call PropsAt` | 50 + 74 |
| X23 | 16-bit `+= imm` on a frame slot | A3 + W7 | 15 |
| X24–X26 | 16-bit negate; `+= imm`; `−=` a frame slot | — | 8, 8, 13 |
| X27 | signed `px` compare of two `tmp`s (C11 with both operands already in `tmp`) | — | 30 |
| X28 | **the per-kind offset lookup** (06 ▸ Data layout's fallback) | kind byte, `and $3F`, a page-aligned table, add to L | 11 |
| X29–X30, X32 | `i8 → i16` (`c.x as i16`); `u8 → u16` | `add a` / `sbc a` | 8, 4, 3 |
| X31 | `px += i16` (`place`, `slide`: the integer bytes only) | — | 11 |
| — | **`Dir` as a unit `v2` times an int** (`dir * (next − done)`) | `DirScale`: a four-way `If`, as `ahead` | 49–67 |
| — | **`u16 / u16`** (`slide_px`; B8 is 8-bit only) | `DivU16U8`, a 16-step restoring routine (n ≤ 255) | 260 |
| — | **a protocol walk, `any`, `all`** | convention 6 | per slot 7 + 18 + body |
| — | **a protocol-typed optional reference** (`at` → `Gridded?`) | the slot address in BC, 0 for none | — |
| — | **`ring<T, N>` push and pop** (`history`; a full ring's behavior is G22, open) | inline: count and head, the item at `items + 4 × slot` | ~60 |
| — | **`{x:3}` of a `u16`** (K9 has an unpadded u8 piece only) | `TextU16W3`, a runtime routine | 185 |
| — | **indexing a ROM `let` array** (`LEVELS[level_no]`) | `add a`, an aligned table, a 2-byte load | ~25 |
| — | `min`, `max`, `abs`, `sign` (S4's G-8: types unstated) | `If` forms and stores; `SignHalf` | — |
| — | **T13: the winning branch's own record** | not nulled by any row; S7 nulls it (A1 + `ld [hl], 0`) | 8 |
| — | **`max N` on a `while`** | not checked on the ROM (the bound is the checker's) | 0 |
| — | `K14` for `pressed` and `released`; C4's `<=` form | the same forms on `hPressed` / `hReleased` | 5, 2 |
| — | rows S1's macros lacked although the table has them: C8, L5, L6, L7, S7, S8, W7, and T6 as Errata 2 states it (`rows.inc`'s T6 is the retired resume-first form) | written from the table | as frozen |

## DEVIATIONS

1. **D1, runtime:** `include/rt7.inc` is a copy of S1's `rt.inc` with the changes listed under "What was run". S1's tree was not edited. The phase-6 build, `PropsAt` and `SetTile` are S7's runtime code, not rows. A change to them is not a change to the table (§10).
2. **D2:** static frames for procs and fns that never wait, and read-only records passed by address (conventions 1–3).
3. **D3, corpus:**
   - The platformer's walker `'w'` at row 12, column 15 spawns inside row 13's wall. It is placed at y 88, standing on row 13.
   - START is a death trap (above), so the gameplay scenarios start at x 72 with `lives` 99, by `--poke` at the tick boundary, as the tests' `set` lines do.
   - The scroller's level has 3 walkers, 1 checkpoint and 2 lifts. The scene adds 3 walkers and spawns 1 lift.
4. **D4, Sokoban:**
   - Only level 3 is built: `LEVELS` points all three entries at it, and `level_no` starts at 2 (S6's `set level_no = 2`).
   - `step`'s first segment (up to `await grid.slide`) is one shared subroutine, and each of the four call sites lowers its own slide, storing to its own trail (T18's "once per call site"). The shared call costs about 10 M per press.
   - `slide`'s `if frames == 0` body is not lowered: the branch is, and it is never taken, since `frames` is a constant 8.
   - `Crate` has no trails, so no walk is emitted for it.
5. **D5, collision:** the overlap test is on the integer pixel parts (the drawn pixels). §10 says "AABB per ordered pair" without saying whether fractions count. Only the hero has `on hit` handlers, so each pair is entered once.
6. **D6, levers:** Lever 1 is a compiler specialization. Lever 2 changes 05's bodies, so a kernel author must make that edit, not the compiler. The OAM tail changes the §10 runtime.
7. **D7, scroller:** `ride`, streaming, the `edits` log, despawn by distance, and the death `race`/`cut` are not built. The map is a RAM shadow. The HUD prints `coins`' low byte (K9's u8 piece). The camera is an `i16`, compared against a `px` by widening the camera.
8. **D8:** the HUD's `on win` text goes to BG row 0. The window layer is not set up, and the queue cost is the same.
9. **D9, the scene-change tick:** S1's `ApplyScene` zeroes the whole union with a 10 M-a-byte loop: 768 bytes in the platformer (3 pages), about 7.7k M. Level's init then copies its records and the 360-byte map shadow with a byte loop (about 5.8k). Phase 5 on that tick is 13,479 M (`Ph5..Ph6` max in the `goto` scenario). That is runtime code, and the `goto` row reports it apart from the gameplay worst. The levers do not touch it: 90.8% on every build, 85.5% with the OAM tail.
10. **D10, whole-tick figure:** the sum of the two maxima, which is conservative. `--frame-budget`'s busiest frame agrees within 1.1% wherever no frame lags.
11. **D11:** no music driver in the handler (S3's `AudioTick` without `MUSIC`). The design's hUGEDriver tick would add to every frame.
12. **D12:** interpreter and compiler work stayed out of scope. No file outside `spikes/s7/` and this doc was changed. The gbcli quirks are reported below rather than in `project/gotchas.md`, since the brief allowed no edit there.

## What the FAIL changes

Part 10 ▸ S7: "hot procs become `asm` with `model`s (the hatch exists for this), or pool capacities in the examples shrink." Ben's call. The options, with what each recovers on the platformer's worst tick (77.1%):

- **Both kernel levers** (one compiler specialization and one rewrite of 05's `step` pieces): the coin tick goes to 67.1%, movement to 58.5–58.7%. **Not enough alone.**
- **Plus the runtime's OAM tail clear** (not a part-10 option, but a §10 routine): 61.7% / 53%. The coin tick is still 1.7 points over.
- **Hot procs as `asm` with `model`s.** By measured cost per tick, the candidates are:
  - `step` (4,104–6,913), or its pieces `touch` (2,098–2,817) and `move_y` (about 1,500);
  - `cell_of` and the four box edges, as calls (about 15 + 8–11 calls a tick at 50–180 M each, call overhead included);
  - `props_at`, already a routine (124 a call, 9–19 calls a tick with the walkers).

  A hand-written `step` that keeps its edges and cells in registers would plausibly take a third of the lowered one, but that is not measured here [I].
- **Pool capacities shrink.** A walker costs about 1,020 M a tick in the platformer (its `every frame` 770, its pair 60, its draw 190), 5.8% of the frame. Removing one walker takes the coin tick from 61.7% (all levers) to about 56% [I, by subtraction]. The level scene has only 2 walkers, so this costs gameplay. In the scroller, `walkers[6]` at about 1,040 each is the larger lever: 6.0 points per walker.
- **Not in part 10, and worth weighing first:**
  - the coin tick's 1,952 M are `take_coin`'s three `settile`s (332 each) and `draw_hud`'s text (843). A cheaper `text` lowering (K9 builds the string piece by piece through `__strcpy` and `__fmt_u8`, then copies it into the queue), or spreading the door's two `settile`s over two ticks, would recover the coin tick without touching the kernel;
  - and every `goto` tick needs a faster scene change: today the union clear (about 7.7k M) and the new scene's byte-loop init (about 5.8k) put that tick at 90.8% on their own. A clear of only the new scene's records, block copies, or running the change with the LCD off under a `cut` are the candidates.

**Sokoban needs none of this.** Its worst tick is 42% on every layout, so the per-kind table fallback is affordable: +7 M per dynamic-kind access, at most +4.7% on a push.

## gbcli and harness quirks met (for project/gotchas.md; the brief allowed no edit there)

- `gbcli sessions rm NAME` refuses a session that has named checkpoints (`refused`, exit 2) unless given `--with-checkpoints`. A driver that reuses session names and checkpoints must pass it, or it silently keeps the old head. My F1 check first "failed" this way.
- A constant `EXPORT`ed with `EQU` is not in the `.sym`, so `--read HERO0` is an unknown symbol. Read by address, or label the WRAM.
- Under worktree isolation, a Bash `for` loop and a Python heredoc containing `$D0…` poke strings were both refused as "too complex". Plain calls and the Write/Edit tools worked.
- An SM83 lesson for the next lowering: `inc l` sets Z, so a flag test before an address step is lost. My first `ceil` composite (X16) always rounded up because of this. F1 caught it: the hero's box read one row low, and `col_blocks` snapped it back 6 px. It was fixed before any figure was taken.
