# Spike S1: Céu-style lowering on hardware (2026-11-07)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. Pong's P1-P7 are `examples/pong/pong.ldh`'s tests.

Job leaf `4UqWgo`, under the [spikes plan](2026-11-07-spikes-plan.md). The method and criteria were registered before the run, in [design part 10](design/10-risks-spikes.md) ▸ S1 (risk R1). The design followed is [06 ▸ LIR, Trails, Data layout](design/06-compilation.md).

**Result.** Pong, lowered by hand from the pattern table, passes all seven of its tests (P1–P7) on gbcli. Its actor slots are 20 bytes (Paddle) and 27 bytes (Ball), against a limit of 48. The platformer's level scene takes 469 bytes of the scene union, against a limit of 1,024. **The scheduler fails both cycle limits.** The walk costs **498 M-cycles per tick at 11 trails** (limit 400) and **2,929 at 64 trails** (limit 1,500). Both figures match the pattern table's own arithmetic to within 4 M-cycles, so the cost comes from the walk's design, not from noise or a slip in the lowering. The platformer's tests were not run: its kernel bodies are S7's work, and here they are stubbed. Two more things failed outright. First, while lowering I found that the frozen table's signed comparisons C8–C11 are wrong (deviation D1). Second, one RGBDS error class comes back with no source line. Part 10 says what a FAIL changes, and the call is Ben's (see "What the FAIL changes").

> **Update (2026-11-07, agent `platorc`).** The platformer's tests have now been run, on S7's lowering of the scene (`spikes/s7/rom/plat`, base build) rather than S1's stubs: **F1–F8 pass 8/8 on gbcli, and 8/8 on S2's interpreter**, from one transcription of each test. With Pong's 7/7, PsM is met. See [The platformer's tests on gbcli](#the-platformers-tests-on-gbcli-2026-11-07) at the end. An extra check outside the corpus found one ROM departure from 04 §5 that no corpus test reaches.

> **Update (2026-11-08, agent `gaps1`, job leaf `UwiyIr`).** `include/rt.inc`'s phase 1 now masks opposing directions: `ReadJoy` calls a new `MaskOpposing` on the raw sample before it computes `hHeld`, `hPressed` and `hReleased` (04 §3; rulings ▸ Twelfth round 16). That adds **20 M per tick** to every ROM built from rt.inc, constant whatever is held: `call` 6, a branchless body of 10, and `ret` 4, by gbcli's SM83 table (`gbcli opcode 'call $1234'`, `'ld b, a'`, `'rrca'`, `'and b'`, `'and $50'`, `'ld c, a'`, `'add a'`, `'or c'`, `'cpl'`, `'$C9'`). **Every cycle figure in this finding predates the mask**, so an S1 ROM rebuilt now runs 20 M more per tick than recorded here. The S1 ROMs were not rebuilt or re-measured. Behavior is unchanged for any input that holds no opposing pair. See the [S0 finding](2026-11-07-spike-s0-e2e.md) for the mask's evidence.

## The frozen table

- `spikes/patterns.md` was written before any lowering. **SHA-256 `826be57b2069884d66473604692a8b8b4b7f72dc4441d02fa0b9c998693b88d1`** (`shasum -a 256 spikes/patterns.md`). It was recorded in a job note on `4UqWgo` before the first `.asm` was written, and the file has not changed since.
- **Errata found while lowering (D1).** Rows C8, C9, C10 and C11 applied `xor $80` to the high byte between two `sbc`s. `xor` clears carry, so the borrow from the lower bytes was lost, and `x < imm` gave the wrong answer whenever the low bytes borrowed. The lowering used the corrected form `C9F` in `spikes/s1/include/rows2.inc` instead: bias the high byte into `B` first, then run the chain (20 M-cycles; the frozen row claimed 14).
- **Errata step (2026-11-07), at the integrator's request.** Only S1 had lowered from the table, so patterns.md now carries the corrected C8 (14 M), C9 and C10 (20 M) and C11 (+9 M for the high byte's preparation), with an "Errata" note at its top naming the rows, the bug and the old hash. No other row and no §9 count changed. **The new SHA-256 is `79e5e674ed578912a3382ca6af22437fd2de7505bf25716010366b5af92057c0`**, and that is the hash S0 and S7 lower from. After the rows were corrected, `python3 spikes/s1/s1.py all WORKDIR` was re-run: P1–P7 pass, and every cycle figure is identical (Pong 1,035–1,107, plat11 526, syn64 3,041–3,158). The ROMs already used the corrected form, and the only edit after that re-run was a blank line in the note.

## What was run

- **gbcli**: `gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798)`. The binary `/Users/ben/git/gbcli/target/release/gbcli` has mtime Nov 7 18:03. That is the same binary S3 used, and it did not change during this run. gbcli's `refs/heads/main` moved during the run, from `6df3703c…` to `764e4b35…`, but the binary was not rebuilt, so every figure comes from the same build. After a session restart, a full re-run reproduced every figure exactly. RGBDS is 1.0.4.
- **Code** (throwaway, `spikes/s1/`):
  - `include/rows.inc` and `include/rows2.inc` hold the table rows as macros, one per row id. `rows2.inc` holds C9F (D1), K5, the `jp` forms, and the small store composites.
  - `include/rt.inc` is the runtime. It boots, runs the tick's phases 1, 3, 4, 5 and 6, and contains §9's walk verbatim, the per-pool walk macro, and §10's routines. It includes S3's `hwlayer.inc` unchanged, with B = 176 and E = 5.
  - `include/sched.inc` is the scaffold for the two scheduler ROMs.
  - `rom/pong/main.asm` is Pong, lowered. `pong.lir` is its LIR.
  - `rom/plat11/main.asm` holds the platformer level scene's records and trails. `rom/syn64/main.asm` holds the 64-trail scene.
  - `s1.py` is the driver. `mklayout.py` writes `layout.json`.
- **Reproduce every figure** (gbcli runs sandboxed here). Make `WORKDIR/.gbcli/` first:

  ```
  python3 spikes/s1/s1.py all WORKDIR          # builds 3 ROMs; P1–P7; the three scheduler measures
  python3 spikes/s1/mklayout.py WORKDIR/pong.sym   # rewrites spikes/s1/layout.json
  ```

  The scheduler figure is `gbcli measure SchedBegin..SchedEnd --session s1-<rom> --iterations 60`, taken after a 600-frame run with keys (`A@0 -A@5 RIGHT@100 -RIGHT@300` for the scheduler ROMs; for Pong, `UP@0 -UP@100 DOWN@150 -DOWN@400` after entering Play). `gbcli build` leaves `spikes/s1/build/obj/`; delete it after a run.

## Criteria (leaf 4UqWgo)

| id | criterion | result |
|---|---|---|
| w7u | patterns.md exists and its hash was recorded before any lowering | **PASS**: `826be57b…`, noted before lowering. The errata step (D1) gives the hash `79e5e674…`; Errata 2 (2026-11-07, fourth session: the compiled walk and 04 §6's `rand`) gives `ce0e0b69…`; Errata 3 (2026-11-08: T16's suspension union and a pooled `suspend others`, rows S1 never lowered) gives the table now in force `0714ba1c25a8b590fff607f38a7c601f6400b3a4fffb26803bd27b6aebc0600c` (`shasum -a 256 spikes/patterns.md`) |
| PsM | Pong and the platformer scene run correctly per their tests on gbcli | **PASS** (updated 2026-11-07): Pong 7/7; the platformer F1–F8 8/8 on S7's `rom/plat`, and 8/8 on the interpreter ([below](#the-platformers-tests-on-gbcli-2026-11-07)). *Was:* "Platformer not measured … its kernels have no body in the design and are S7's to lower"; 05's bodies and S7's lowering of them have since landed |
| But | scheduler ≤ 400 M per tick at 11 trails, ≤ 1,500 at 64 | **FAIL**: 498 at 11, 2,929 at 64 |
| hoj | Pong actor slot ≤ 48 B; platformer scene ≤ 1,024 B of scene union | **PASS**: Paddle 20, Ball 27; platformer 469 B |
| 5Q9 | every RGBDS error class met maps to a source line (R16) | **FAIL on one class**, plus a silent failure (below) |

### Pong's tests (P1–P7, spikes/s4/pong.ldh)

All seven pass (`s1.py pong`). Each one runs the ROM from boot, uses `--poke` at a tick boundary for the tests' `set` lines, and reads the state back.

| test | observed |
|---|---|
| P1 | row 6 of the map reads `PONG`; Start reaches Play |
| P2 | holding Up for 200 frames leaves `paddles[0].pos.y` at 8 |
| P3 | the ball stays at x = 76 for 60 ticks, then moves 1 px a tick: x = 76, 76, 76, 75, 74, 73, 72 at +59…+65 |
| P4 | `vy` goes −1 → 1, and `bloop` is requested |
| P5 | \|vx\| after the 4th, 12th and 16th hits is 2, 3, 3 |
| P6 | `p2` = 1, `loser` = player, and the next serve moves with vx −1 |
| P7 | `YOU WIN` appears on row 8; Start brings back `PONG` |

**A defect in the transcribed tests, for S2.** P6 and P7 `set` the ball past an edge at tick 2. At that point the scene script is still inside `wait 60`, so its `wait until` cannot see the exit, and the score cannot change by the tick the test expects. An interpreter would fail these tests too. The driver runs them after the serve (`moving` = 1) instead.

### Scheduler cycles

| ROM | trails (resumed / counting / null) | owners | `measure` SchedBegin..SchedEnd (60 iterations) | bodies (4 M `ret` each) | **walk overhead** | table's prediction (§9) |
|---|---|---|---|---|---|---|
| plat11 | 11 (7 / 0 / 4) | scene + hero + 2 walkers | 526 (min = max) | 28 | **498** | 498 |
| syn64 | 64 (28 / 12 / 24) | scene + ship + 24 slots | 3,041 min, 3,158 max | 112 | **2,929** | 2,933 |
| Pong (Play) | 5, with the real bodies | scene + 2 paddles + ball | 1,035–1,107 | (the bodies) | ≈ 354 by the table | — |

**Calibration.** The table's per-path counts are: resumed 35, null 13, counting 35, table end 11, live slot 36, and 29 for the per-tick dispatch. The plat11 measurement matches the sum of those counts to the cycle, and syn64's minimum is within 4 M-cycles. That minimum comes from ticks in which no `wait N` falls due; the maximum adds a due timer's T6 re-arm. So the measurement reads the table's walk, and every M-cycle of the overhead can be traced to a row.

**Where the cost is.** At 11 trails, the four live owners cost 47 M-cycles each before any trail is visited: 36 for the slot loop and 11 for the table end. That is 188, about 40% of the total. Each resumed trail then adds 35. At 64 trails, most of the 24 pool slots' cost is the slot loop plus the `every frame` trail's resume. The idle `on hit` trail adds only 13. Neither limit can be met by tuning the instructions: the 11-trail limit leaves 36 M-cycles per trail including the owner loop, and the walk's resumed path alone is 35.

### WRAM

| item | bytes | detail |
|---|---|---|
| Pong Paddle slot | **20** | header 2, actor base 12, `cpu` 1, 1 trail 4, table end 1 |
| Pong Ball slot | **27** | header 2, base 12, `vx vy moving hits` 4, 2 trails 8, table end 1 |
| Pong Play scene record | 8 | id, `b` (index, gen), 1 trail, table end |
| Pong scene union | 91 used (1 page reserved) | `$D000–$D05A` |
| platformer scene record | 16 | id, `won`, 3 trails, table end, 1 frame byte |
| Hero slot | 43 | 14 + `vel` 4 + `body` 5 (`State`: grounded, was_grounded, coyote_left, buffer_left, hurt) + `dead` + `killed`; 4 trails 17; race state 1 |
| Walker slot | 25 | 14 + `dir`, `squashed`; 2 trails 9 |
| `map level … ram` shadow | 360 | 20 × 18 cells |
| **platformer scene union** | **469** (616 with page padding) | records 109 + map 360 |
| syn64 scene union | 770 with padding | pool B's 12 × 25-byte slots get stride 32 by §9's page rule: 84 bytes of padding |
| hardware layer (S3, unchanged) | 1,476 WRAM + 13 HRAM | queue 1,024 + 256 slack (S3's default `QSIZE`), shadow OAM 160, state 36 |
| runtime (rt.inc) | 44 WRAM + 8 HRAM | tick, scene, input, rand, text buffer 32; `hT0..hT7` |
| stack | 256 | `$DF00–$DFFF` |

The platformer figures assume that kernel procs that never wait need no frame space in the actor (06 ▸ Frames, flow-typed liveness). The `State` field list is from 05 ▸ `std.platformer`. If S7 gives `step` locals that are live across a wait, the Hero slot grows.

### RGBDS error classes met (R16)

| class | tool | mapped to |
|---|---|---|
| symbol already defined (`PAD_RIGHT` against hardware.inc) | rgbasm | file:line |
| `ldh` operand not in `$FF00–$FFFF` | rgbasm | file:line, plus `within=<macro>` and the `from file line` chain to the call site |
| `JR` target out of range | rgblink | file:line inside the macro, plus the `from` chain |
| undefined symbol (a local label after a macro's global) | rgblink | file:line |
| obsolete string-as-number (warning) | rgbasm | file:line |
| **section's fixed address out of range** (`WRAM0[$D000]`) | rgblink | **no file or line**, only the section's name |

A compiler can map the last class through its own table of section names, but RGBDS does not give the line, so 5Q9 fails as written. **A worse case raised no error at all.** The linker put a floating ROM0 section at `$0012`, below `$0100`. A resume label there has high byte 0, which is the null-trail encoding, so every trail resumed there silently stopped running. The first plat11 measurement (344 M) was false because of this. `rt.inc` now reserves `$0000–$00FF` with guard sections. A compiler must do the same, or assert that every resume label is at `$0100` or above.

> **Erratum (2026-11-07, main thread, after S2's Pong comparison):** S1's `rand` (`Rand0`/`Range` in `include/rt.inc`, and the frozen table's K12 wording) is a Galois LFSR with taps `$B400`, seed `$ACE1` and a multiply-shift range. 04 §6 defines `rand` as the drafted xorshift16 (7, 9, 8), seed 1, `a + next() mod (b − a + 1)`, which S2's SM83 routine implements and matched on 36 cases. 04 is kept and S1's routine is the lowering bug: one LFSR step per call makes consecutive outputs share 7 of 8 bits (taps `$B400` leave the low byte a plain shift), which a game's dice would show. S0 and S7 lower `rand` with S2's routine; the routine is runtime code, which the table says is not part of its hash (§10), and K12's naming of the generator is read as superseded by this note.

## DEVIATIONS

1. **D1, table errata:** C8–C11 lost the borrow (above). The corrected `C9F` was used throughout, and patterns.md was then corrected in an errata step (new hash `79e5e674…`).
2. **D2:** `clamp(pos.y, 8, 120)` has no row. It is a `std` fn, lowered inline as its body: two `If`s and stores. Pong's `center(...)` with constant arguments was lowered as K9 at the computed column.
3. **D3:** K5 and K6 use T2's `jp` form where the target was out of `jr` range, at +1 M each.
4. **D4:** `SETREF` stores through a reference with A4 offsets taken relative to the current `HL`, not to the record base each time. The table's "HL = record base" would need a base reload that it has no row for.
5. **D5:** phase 4 enters `on hit` with the other actor's slot index in `hT6`, and the handler resolves it without the generation check, since a pair found live this phase cannot be stale. §10 says "slot index", which matches; the skipped check is not in the table.
6. **D6:** the platformer scene was measured for structure and WRAM only. Its bodies are stubs. **No kernel body is assumed, so S2 has nothing from S1 to mirror for the platformer.**
7. **D7, owner order:** the walk visits pools in declaration order and slots in index order. 04 §3 says "actors in spawn order". These agree for Pong but not for the platformer, whose map legend spawns walker 0, then the hero, then walker 1 (by row scan). The design should either say spawn order means pool and slot order, or pay for an order list.
8. **D8:** at a scene change the runtime blanks the text rows Pong uses (0, 6, 8 and 12) through the queue. The design does not say what happens to the old scene's background on `goto`.
9. **D9:** P6 and P7 were run after the serve (see the test defect above).
10. Interpreter and compiler work stayed out of scope. No files outside `spikes/s1/`, `spikes/patterns.md` and this doc were changed.

## What the FAIL changes

Part 10 ▸ S1: "trail record layout, a per-owner trigger bitmask instead of a trail walk, a cap on branches per actor, or `par` limited to scenes." The measurements point at the walk, not at the record layout or at `par`. The cost is the per-owner loop plus a 35 M-cycle resume for every `every frame` and `wait until` trail. The options, for Ben (none measured here):

- **A per-owner trigger bitmask** (part 10's option): skip owners and trails whose bit is clear, so that idle handlers and counting timers cost nothing.
- **A compiled walk per kind** (my addition, not in part 10): the compiler knows each kind's trails. An `every frame` handler that never waits can be a direct `call` (about 10 M), an `on hit` that never waits can leave the walk entirely, and only trails that really suspend need the generic record test.

Either one changes 06 ▸ Trails ("each handler is a trail … guarded by the trigger test the scheduler runs").

## NES 2 KB check (on paper; not a criterion)

Assumptions: the same AoS slots and 4-byte trail records with 2-byte resume addresses. The NES has 2,048 bytes of internal RAM; `$0100–$01FF` is the 6502 stack and one page is the OAM shadow, which leaves 1,536.

| category | Pong | platformer level |
|---|---|---|
| actor slots, including trails and frames | 67 (2 × 20 + 27) | 93 (43 + 2 × 25) |
| scene records, `var`s | 11 | 18 |
| scene union `ram` map shadow | 0 | 360 (an NES full screen is 32 × 30 = 960) |
| hardware layer | GB as built: 1,476 + 21 HRAM. An NES layer must use a ≤ 256-byte update queue plus about 80 of state | same |
| runtime (input, rand, text buffer, temps) | ~52 | ~52 |
| stack | 256 | 256 |
| OAM shadow | 256 | 256 |
| **total with an NES-sized queue** | ≈ 1,000 of 2,048 | ≈ 1,370 of 2,048 |

Both fit, but only if two things shrink. **The hardware layer's queue must shrink:** S3's 1,280 bytes alone would overflow, so it needs ≤ 256 bytes. **The `ram` map shadow** is the largest item in the scene: a full-screen `ram` map on the NES (960 bytes) would not fit beside the rest. Actor slots and trail records are not the constraint. The page rule (a slot never crosses a page) carries over to the 6502's `abs,X` addressing.

## For S2 (the trace)

`spikes/s1/layout.json` maps each field path to `{address, type}`, with a `$ready` key: vars, the scene id, the Play scene's `b`, each paddle's and the ball's header (kind, gen), pos, base fields, kind fields and trail records, the RNG state, and the tear counters. `wTicks` is `u16` (gbcli has no `u32[…]`). The addresses are those of the build made by `s1.py`. Rebuild and re-run `mklayout.py` after any change to the ROM. RNG stream 0 is a 16-bit Galois LFSR (shift right, taps `$B400`, seed `$ACE1`, one step per `rand`), with `rand(lo, hi) = ((low byte × (hi − lo + 1)) >> 8) + lo`. S2 must copy this exactly, or the two sides will serve differently.

## gbcli quirks found (for project/gotchas.md; the brief allowed no edit there)

- A `--keys` release that falls after a `--until` stop is dropped, so the button stays held, and the next `pressed` edge never comes. A press at `@0` can also be missed. Use `@1` and finish key sequences inside `--frames` runs.
- `gbcli` refuses `sessions rm` with no JSON in a directory that has no `.gbcli/`. Create it first.

## The platformer's tests on gbcli (2026-11-07)

Job leaf `4UqWgo`, criterion PsM, agent `platorc`. **Verdict: PASS.** `spikes/s4/platformer.ldh`'s tests F1–F8, as now placed, pass **8/8 on the ROM** and **8/8 on the interpreter**, and the two sides agree on every test.

**What ran.** The ROM is S7's lowering of the level scene (`spikes/s7/rom/plat`, the base build without the levers, read and not edited), built with gbcli from `spikes/s2/` so that the objects land in the ignored `spikes/s2/build/`. S1's own `rom/plat11` has stub kernel bodies, so it cannot run these tests. The interpreter is S2's (`spikes/s2/interp.py` running `plat_program.py`, which is 05's bodies statement for statement). The driver is **`spikes/s2/plat_tests.py`**. It sits in `spikes/s2/` and not `spikes/s1/` because it drives S2's interpreter and reads the ROM through S2's layout (`spikes/s2/layout/plat.json`).

Each test is written **once**, against a "side": the interpreter, or one `gbcli serve` session that runs tick by tick to `u16[wTicks] == k + 1`, with `write` pokes and `read`s at the boundary. Both sides therefore get the identical input script, as 07 ▸ `ldh test` says `--on rom` should. The statements follow 07's definitions:

- `press b` is one tick with b held. `hold b for N` is N ticks with b held, then released.
- `hold b until c within N` holds b, a tick at a time, until c holds after a tick. b then stays held until `release b`. F4's `release right` after it implies that reading; 07 does not say.
- `expect within N: c` tests the current boundary, then each of up to N ticks.
- `set` is a poke of the compared state's raw value at the current boundary.
- `in Level` is power-on, since Level is the start scene.

Two gaps were read the same way on both sides:

- **F6's tile test (G6) is PG-1's `props_at(level, 19, 11).exit`**, as the test's comment asks. On the ROM the map shadow's cell holds `door_open` (6), the only tile with `exit`.
- **`shown(s)` (G12)** is the text drawn and on screen. On the ROM, the BG map's tiles at `center(s, 8)`'s cells hold s; S7's glyph tiles are ASCII codes. On the interpreter, a `text` of s was issued and the display backlog is empty.

`python3 -I -B spikes/s2/plat_tests.py WORKDIR` (exits 0; 2.5 s):

| test | interpreter | ROM | what both sides read |
|---|---|---|---|
| F1 | PASS | PASS | `Hero.vel.x` 1.5 after 12 ticks of Right and still 1.5 after 42, from x 72 with both walkers squashed |
| F2 | PASS | PASS | a held jump from (76, 120) rises exactly 34.0 px |
| F3 | PASS | PASS | a 1-tick press rises 6.5 px (< 34) |
| F4 | PASS | PASS | from (24, 88) on row 13's left part, a press on coyote frame 5 jumps; after a reset, a press on frame 7 does not (`vel.y` 2.0) |
| F5 | PASS | PASS | a fall onto walker 0 at (64, 120) squashes it and bounces within 4 ticks; running at walker 1 kills within 8 |
| F6 | PASS | PASS | the 8th coin within 4 ticks, the door cell `door_open`, then YOU WIN within 4 from (144, 88) |
| F7 | PASS | PASS | 1 life on the spikes at (48, 120): GAME OVER within 120: after **92 ticks on the interpreter and 93 on the ROM** (below) |
| F8 | PASS | PASS | a fall from (40, 4) lands at y 16 on row 4's ledge within 30; from (40, 45) at vy −4 the hero rises through it to y + 16 < 32 within 16 |

**F7's one tick is the read, not the state.** On the ROM, the tick's queued text reaches VRAM in the VBlank after the boundary stop, so a VRAM read at boundary k + 1 sees tick k's text one boundary later. The interpreter's `shown` is true after the tick's own drain. S0's compare.py reads `display` at the next stop for the same reason. S2's oracle compares the display state itself (backlog, tear and the shown buffer, after the drain) and finds no difference over 3 × 3,600 ticks (S2 finding ▸ The platformer against S7's ROM). A `test --on rom` that reads VRAM must allow for that tick.

**What the tests do not pin** (they pass under readings that differ from 05):

- **F4 tests coyote frames 5 and 7, not 6.** A kernel whose coyote window is frames 1–5 (`coyote_left > 1`) passes F4 too. S2's oracle covers frame 6 with a scripted press (S2 finding).
- **F8 does not test the one-way rule's pixel edge** (feet on the ledge's top row before a fall). S2's oracle covers that with a poke.

**An extra check, not a corpus test (X1), found a ROM departure from 04 §5.** It runs F6's win, then pokes walker 0 onto the frozen hero while YOU WIN is up. 04 §5 freezes "every other script, handler, timer and `when`" during `suspend others`, `on hit` included.

- The interpreter: PASS, `killed` stays false.
- The ROM: **FAIL**, `killed` becomes true. S7's phase 4, `LevelCollide` (`spikes/s7/rom/plat/main.asm:632`), never tests `wSuspend`, although its phase-3 walk does (`LevelWalk`, line 191).

No script or corpus test reaches this, because nothing moves while the scene is suspended. It is a lowering bug to fix in the compiler's phase-4 emitter, not something to copy. The printout reports X1 beside the criterion's count, not in it.
