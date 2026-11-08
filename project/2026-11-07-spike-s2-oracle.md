# Spike S2: the bit-exact oracle prototype and the numeric torture test

2026-11-07 · job leaf `2r5ADc` · risks R2, R13, R15 · criteria from [10 ▸ S2](design/10-risks-spikes.md), registered before the run and unchanged here.

**Verdict.** The numeric and order cases pass end to end against SM83 code running on gbcli. R15 **fails as worded**: aim vectors miss 1/256 in all 12 configurations measured, and two paper-game constants are inexact. The Pong and platformer ROM comparison was **not run**, because it is pending S1's builds and layouts. The platformer interpreter side was **not built**. The trace format and boundary protocol are written down and were exercised on real ROMs.

> **Update (2026-11-07, later the same day).** The Pong comparison has now been run, and the Pong half of sDx **FAILS as the design is written**. The interpreter running 04 as written diverges from S1's Pong ROM under all three key scripts. There are two causes, and both are semantic disagreements between S1's lowering and 04: the phase-3 order of the single kind `Ball` and the `rand` generator. With S1's two choices copied into the interpreter, there are **0 divergences** over 3 × 3,600 ticks. The tick boundary is one convention, not two. See [Pong against S1's ROM](#pong-against-s1s-rom-2026-11-07) below. The platformer half is still blocked.
>
> **Update 2 (2026-11-07, after the main thread's rulings).** The Pong half of sDx now **PASSES under the design's own configuration**: 0 divergences over 3 × 3,600 ticks. 04 §3 was corrected to S1's walk (kinds in declaration order, single and pooled alike), and S1's `rand` was replaced in `spikes/s1/include/rt.inc` with 04 §6's xorshift16, seed 1, `mod` range. See [Re-run under the rulings](#re-run-under-the-rulings-2026-11-07). The platformer half is still blocked, so sDx stays open.

## Criteria

| id | criterion | result | figures |
|---|---|---|---|
| sDx | zero divergences on the compared state over 3,600 ticks of Pong and the platformer scene, three key scripts each | **Pong half PASS; platformer not measured** | Pong, design configuration, against S1's ROM with 04's `rand`: **0 / 0 / 0** field-ticks (`pong-rally` / `pong-mash` / `pong-score`, 3,600 ticks each). Calibration: the superseded walk gives 2,760 / 2,336 / 486, S1's old LFSR 24,199 / 23,308 / 4,892 ([re-run](#re-run-under-the-rulings-2026-11-07)). The platformer is blocked on `std.platformer` kernel bodies (see Remaining). |
| 8p8 | every numeric case of 04 §6 identical on both sides | **PASS** | 249 arithmetic cases, 15 `sin`/`cos`, 36 `rand` and 36 `aim`: **0 mismatches**. The 5 D-MIXED-WIDTH rows were checked at type level. 20 literals agree with rgbasm's own `ROUND`. Calibration: making the interpreter's fixed-point product truncate instead of floor gives **45 mismatches**. |
| gZm | DAS-order and event-order cases identical (R13) | **PASS** | DAS: 120 ticks, 0 divergences. Event: 60 ticks, 0 divergences. Calibration: a ROM whose `ping` resumes at the emitter's slot gives **3 divergences**, the first at tick 9, `scene_fields.snap`, interpreter 1 against ROM 101. |
| Lyk | every spec constant representable; aim vectors within 1/256 (R15) | **FAIL** | 31 of 33 constants are exact. 0.05 and 0.02 (the raster car, a paper game) round to 13/256 and 5/256. Aim's worst component error is 1.26/256 to 3.69/256, so **12 of 12** configurations exceed 1/256 (below). |
| AOS | trace format and tick-boundary protocol written down for S0 | **PASS** | [spikes/s2/trace.md](../spikes/s2/trace.md), exercised by the three order-ROM runs above. |

## What was built (spikes/s2/)

- **`ldh_num.py`**: the numeric core. It holds the common-type table, every rounding row, saturation, literals, and the `SIN`/`ATAN`/xorshift/`aim` definitions. Values are raw two's-complement integers tagged with a 04 §6 type.
- **`rom/num/main.asm`**: the ROM side. A 48-bit two's-complement engine loads each operand by its type code, extends it, converts it to the common type and wraps it. It then adds, subtracts, multiplies, divides (signed, truncating; all-ones/0 on divide by zero), compares, saturates, shifts, floors/ceils/rounds and applies `as`. There are also routines in the shapes a compiler would emit: `u8×u8` shift-and-add, a signed `fx×fx` from the unsigned product with two corrections, and a signed 16/16 divide. On top of these sit `SINFX` (computed at boot by the ROM's own divider), `sin`/`cos` indexing, xorshift16 with two streams, and an octant `atan2` with quantization and the fx multiply. The SM83 computes every result. Python supplies only the inputs and the `SIN8`/`ATAN` byte tables.
- **`num.py`**: writes the vectors, builds, runs and compares. **`r15.py`**: checks the constants and the aim error.
- **`interp.py` + `programs.py`**: the interpreter prototype over a hand-built AST. It covers 04 §3's phases 1, 3, 4, 5 and 6, handler order (enter, resume, skip), `emit` that enters synchronously, `wait N`/`until`/`press`/`yield`, `while … max N` reset at each wait, spawn reserved at the statement and live in phase 5, `goto` taking effect in phase 5, `on hit` for both actors in phase 4 (older first), and single kinds with `K.alive`. `programs.py` holds Pong (spikes/s4/pong.ldh, statement for statement), the DAS and event cases, and the key scripts.
- **`include/order.inc` + `rom/das`, `rom/ev`, `rom/ev_swapped`**: the order cases hand-lowered. Each runs one tick per frame, reads rP1 in phase 1, walks the trails in declaration order, and writes the u32 `wTicks` last.
- **`oracle.py`, `layout/*.json`, `run_all.py`, `trace.md`**: the comparison and the protocol (see trace.md).

## R15: aim, in figures

`python3 -I spikes/s2/r15.py`. The reference is the exact `speed·(cos, sin)` of the quantized angle:

| speed | 16 dirs | 32 dirs | 256 dirs |
|---|---|---|---|
| 0.5 | 1.257/256 | 1.257/256 | 1.423/256 |
| 1 | 1.513/256 | 1.513/256 | 1.846/256 |
| 1.5 (shmup turret) | 2.770/256 | 2.770/256 | 3.269/256 |
| 2 | 3.026/256 | 3.026/256 | 3.692/256 |

There are two causes, both in the definitions:

1. The draft's `SIN[i] = round(127·sin)`, rescaled by /127, is off by up to **1.846/256** by itself.
2. The floored product adds up to 1/256.

With a direct table `round(256·sin)` (the same script, table replaced in a one-off run), the error drops to 0.49 at speed 1, 1.25 at 1.5 and 1.00 at 2 (the 16-dirs column, in 1/256). Speed 1.5 still fails, because floor alone costs up to 1/256.

So "within 1/256" cannot hold for a floored fx product at non-unit speeds. The criterion needs a different bound, or `aim` needs a rounded product. **That is a design decision for Ben, not something this spike changes.** In game terms the error is small: at most 0.29 px/f against the *true* angle at 16 directions, which is inside H3's 22.5°.

## Defects and gaps in the design found here (no design edits made)

1. **`sin`, `aim` and `rand` are underspecified** (04 §6 says "as drafted"). The spike's choices are marked `SPIKE CHOICE` in `ldh_num.py`, and the ROM matches them:
   - how `SIN[i]/127` becomes an fx: taken as `trunc(SIN·256/127)`; read literally under §6's integer row, it is 0 for most entries;
   - the operand types of `t × 256 / period`: taken as u16 × u32 product;
   - the layout of the 256-entry atan table: taken as one octant over the ratio `(min<<8)/max`;
   - the type of `rand`'s modulus: taken as u16;
   - `rand(-32768, 32767)`: the modulus wraps to 0, and the ROM's divider then returns `next()` itself;
   - a seed of 0 locks xorshift at 0 forever, with no diagnostic.
2. **`%` on fx/px** has no row in 04 §6. The interpreter refuses it.
3. **The compared state omits `ram` map contents** (06 ▸ Trace). The platformer's coins and door, and Sokoban's cells, change a `ram` map, and only side effects such as `coins` would catch a divergence there.
4. **Unspecified for the programs:**
   - hitbox placement inside the sprite, and whether overlap is taken on `floor(pos)` (taken: floor, strict);
   - whether generations reset when a scene restarts (taken: pools are fresh scene memory);
   - when map-legend spawns happen;
   - when `anim` advances, and whether re-assigning it restarts the animation;
   - `std.platformer`'s `control`/`step`, which have **no body in the design**, so S1 and S2 would each invent the kernel. The kernel's source must be fixed first, or a platformer comparison measures two inventions.
5. **gbcli has no `u32[…]` expression** (`gbcli help expressions` lists only `[ ]` and `u16[ ]`; going by the help text, not tried). The brief's and S0's `run --until "u32[wTicks] == N"` should be two u16 tests (trace.md).
6. The brief's literal-check idea, comparing against rgbasm: rgbasm reads a bare integer inside `MUL()` as an integer, so the test writes `-4.0`. Once that was fixed, rgbasm's `ROUND` agrees on all 20 literals, ties included.

## Reproduce

gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798), binary mtime Nov 7 18:03:14 2026, gbcli HEAD `764e4b3`. RGBDS 1.0.4. WORKDIR is any scratch directory.

- `python3 -I spikes/s2/num.py WORKDIR` (exit 0, mismatches 0); with `--mutate`, mismatches 45.
- `python3 -I spikes/s2/r15.py`
- `python3 -I spikes/s2/run_all.py WORKDIR`: both order ROMs agree, `ev_swapped` diverges as expected, and the 3 Pong traces are written. The Pong traces cover `on hit` and the speed-up only under `pong-track` (max hits 6, vx ±2). Under `pong-idle` the ball is never hit.
- After S1: `python3 -I spikes/s2/oracle.py WORKDIR/pong-idle.jsonl S1.gb spikes/s1/layout.json pong-idle WORKDIR`, then the same for `pong-track` and `pong-mash`. S1's layout must also give `$ready`, or let `wTicks` read 0 before tick 0.

## Remaining

- ~~Run the Pong ROM comparison when S1 lands.~~ Done later the same day; see [Pong against S1's ROM](#pong-against-s1s-rom-2026-11-07).
- Build the platformer in the interpreter. This needs the kernel defined first (gap 4) and the anim/map-spawn rules, which is why it was not built here.
- Fix the R15 ruling.
- `at` in this prototype names the statement kind per trail, not a source line.

## Pong against S1's ROM (2026-11-07)

Job leaf `2r5ADc`, agent `s2pong`, run later the same day. This section covers the Pong half of sDx. **The platformer half is still blocked:** `std.platformer.control`/`step` have no body in the design (gap 4), so neither side can be built without inventing the kernel.

**Verdict: FAIL as the design is written.** The interpreter runs 04 as written: the eleventh round's slot order, and `rand` as drafted. It diverges from S1's Pong ROM under all three key scripts. The divergences have two causes, and in both the ROM departs from 04. Neither is a numeric (04 §6) difference, so the "the interpreter copies the SM83 routine" ruling does not decide them; they are Ben's call. With both of S1's choices copied into the interpreter, the result is **0 divergences over 3 × 3,600 ticks**. That shows that everything else in S1's lowering agrees with the interpreter at every tick boundary: the arithmetic, collisions, `on hit` entry, `wait`/`wait until`, spawn and liveness, scene changes, and the pokes.

### The tick boundary: one convention, written two ways

The brief said S1 uses a different tick-boundary convention. It does not. S1's "the state at `--until u16[wTicks] == N` is the end of tick N−1" is trace.md's "record N is the state after tick N−1, read at `wTicks == N`". Both are the design's own convention (06 ▸ Trace: `run --until "u32[wTicks] == N"`, then `read`s). The run confirms it. `ticks` and every other field agree at all 10,800 boundaries in the `as-rom` configuration, and a one-tick offset would diverge on `Ball.pos.x` on every tick the ball moves. The real differences were in the layout file's format. `spikes/s2/s1layout.py` adapts S1's frozen `layout.json` rather than editing it, as follows (the docstring has the full list):

- `_about`, `_types`, `note` and `valid_when` are documentation and are dropped. S1's `$ready` (an object) becomes `pc == MainLoop`.
- Pool paths take the kind's name, as the trace does: `actors.paddles[i]` becomes `actors.Paddle[i]`, and `rng.0` becomes `rng.default`.
- Each actor's `kind` byte is its liveness: nonzero with bit 7 clear. Pool counts are derived from it. `trail.*` records are printed as the ROM's `at` (the nearest `.sym` label) and are never compared.
- `wTicks` is u16, so the oracle uses one u16 test where it would use two.
- Excluded, with reasons printed on every run: `measured.tear` and `measured.tear_unallowed` (04 §11); `anim_t`, a timer's internal counter; `sfx_requested_this_tick`, an effect; `scene.Play.b`, a script local; and `pools.Ball.count`, because `Ball` is a single kind and S1 lowers it as a one-slot pool.
- **S1's `layout.json` is stale.** It puts `wP1`, `wP2` and `wLoser` at `$C5F0–$C5F2`. A rebuild of `spikes/s1/rom/pong` against today's `spikes/s3/include` puts them at `$C5F2–$C5F4`, so `$C5F0` is now the high byte of `wVBlanks`. The adapter re-resolves S1's globals by symbol, from mklayout.py's own path-to-symbol map, and prints each address it moved. The `$D0xx` union offsets are `EQU`s in main.asm and do not move. This is the design's way anyway: 06 reads "the symbols the compiler emitted".

`trace.md` now records the reconciled convention and the layout keys (`$live`, `$pools`, `$at`, `$excluded`) for S0. It also corrects one wrong statement in place: the S3 hardware layer's `Publish` increments `wTicks` and only then sets `hFrameReady`, not the other way round. The flag is not compared.

### The three key scripts (programs.py)

| script | what it does | exercised, as-rom trace (design trace) |
|---|---|---|
| `pong-rally` | A key log made once by a closed-loop interpreter run in the as-rom configuration, then replayed open-loop on both sides. The player tracks the ball for 900 of every 1,200 ticks, then lets go. Start is pressed at tick 30 of every 600. | 5 serves (9), 5 CPU points (8), 1 CPU WINS, paddle up 579 / down 601 ticks, **40 rally hits (22), \|vx\| up to 3**, 25 wall bounces (21) |
| `pong-mash` | The existing LCG mash: idle, up, down, Start, up+Start and down+A, a new choice every 8 ticks | 21 serves (20), 21 CPU points (20), 4 CPU WINS, 4 returns to the title (3), paddle up 1,115 / down 1,106, 2 rally hits (4), 23 wall bounces (24) |
| `pong-score` | P6 and P7 after the serve, by pokes applied on both sides before the tick's phase 1. In each 600-tick cycle: Start at 30; the player sweeps up and down from 40 to 229; P6 at 120 (ball at x −7, vx −1: the CPU scores and serves toward the player); P7 at 220 (`p1` = 4, ball at x 159, vx 1: the player's fifth point, YOU WIN); Start at 260 back to the title | 12 serves, 6 CPU points, 6 player points, 6 YOU WIN, 6 returns to the title. **All 12 poke events land while the main script is in `wait until` with `moving` set**, which S1's D9 asked for. 66 field pokes in all. |

`pong-rally` replaces `pong-track` and `pong-idle` in this comparison: under them the ball was hit at most 6 times, and `|vx|` never passed 2. They are still defined, and `run_all.py` still traces them.

### Figures

Divergences counted as field × tick over 3,600 ticks; 36 fields, 3 liveness tests and 1 pool count are compared per tick:

| interpreter configuration | `pong-rally` | `pong-mash` | `pong-score` |
|---|---|---|---|
| `design`: `--order slot --rng design` (04 as written) | 24,361 | 23,320 | 5,109 |
| `rng-as-rom`: `--order slot --rng s1-lfsr` | 2,720 | 2,235 | 478 |
| `order-as-rom`: `--order spawn --rng design` | 24,356 | 23,308 | 4,892 |
| `as-rom`: `--order spawn --rng s1-lfsr` | **0** | **0** | **0** |

The two middle rows calibrate each other: each cause, alone, is caught at its first tick with both sides' statements.

### Divergence 1: `rand` (the ROM departs from 04)

- **First tick:** 1, in every script: `rng.default`, interpreter 1, ROM 44,257 (`$ACE1`). The interpreter is at Title `main: press`, and the ROM's scene trail at `TitleE`. No `rand` has run yet, so this is the seed.
- **First consequence:** tick 32 (rally, score) or 42 (mash): `Ball.vy`, interpreter 1, ROM −1. Both sides are in `wait 60` (ROM resume `PlayW1`) just after `let r = rand(0, 1)`. The interpreter's xorshift16(1) is `$8181`, and `$8181 mod 2` = 1. The ROM's LFSR step from `$ACE1` gives `$E270`, and `($70 × 2) >> 8` = 0.
- **Which is wrong:** the ROM. 04 §6 says `rand` is "as drafted": a 16-bit xorshift with shifts (7, 9, 8), seeded 1 at power-on (04 ▸ Semantics the draft didn't cover: "the power-on seed (default 1)"), with `rand(a, b) = a + next() mod (b − a + 1)` ([frame semantics](2026-11-07-frame-semantics.md) line 99). S2's own SM83 routine (rom/num) implements that and matched on 36 cases. S1's `Rand0`/`Range` (spikes/s1/include/rt.inc) is a Galois LFSR (shift right, taps `$B400`, seed `$ACE1`), with a multiply-shift range. It differs in generator, seed and range mapping, and S1's finding asked S2 to copy it. That is a semantic choice, not a numeric rounding, so the interpreter's default stays the design's. `--rng s1-lfsr` exists only to isolate the other cause. **For Ben:** either S1's lowering of `rand` is wrong, or 04 adopts S1's generator. The one-source rule of 04 §6 (`ldh schema tables`) makes either one function. The multiply-shift range is unbiased in a different way from `mod`, and is cheaper on the SM83.

### Divergence 2: phase-3 order of a single kind (the ROM departs from 04's text, and 04's text departs from its ruling)

- **First tick:** 96 (rally, score) or 106 (mash), with the LFSR copied: `actors.Paddle[1].pos.y` (the CPU paddle), interpreter 16,128 (63.0 px), ROM 16,384 (64.0 px). The interpreter is at `Ball h1: if`, `Paddle[1] h0: set` and `Play main: until`. The ROM is at `BallEF`, `PadEF` and `PlayC1`. This is the only field that diverges in this configuration (2,720 / 2,235 / 478 ticks). The CPU paddle runs one tick out of phase, and with a 24-pixel paddle that never changes a hit or a point in these runs.
- **Mechanism, tick 95:** the ball is at y 68 moving up. The interpreter runs `Ball` (a single kind) before the pool `paddles`, as 04 §3 now says: "the scene's single actors in declaration order, then pools in declaration order". So the CPU paddle sees y 67, and d = 67 + 4 − (64 + 12) = −5 < −4 moves it up. S1's walk (`PlayWalk`: `WALK_POOL PAD0`, then `WALK_POOL BALL0`) lowers `Ball` as a one-slot pool declared after `paddles`, so the paddle runs first, sees y 68 and d = −4, and does not move.
- **Which is wrong:** by 04's text, the ROM. But the eleventh-round ruling gives as its reason that "it is the walk S1 measured", and S1's walk puts the single kind after the pool. So the ruling's text and its stated reason disagree for the first program it was applied to. **For Ben:** either 04 §3 and §6 say the walk is in declaration order across kinds, single and pooled alike (`pool paddles` is declared before `actor Ball`, which gives S1's order), or S1's walk must visit single kinds first. Both are cheap. The first matches the measured walk. The second matches the text, and the OAM order stated alongside it.

### What was changed in spikes/s2/

> **Superseded (2026-11-07):** the `--order slot|spawn` flags below were replaced by `--order decl|singles-first`, and the `as-rom` configuration is gone; see [Re-run under the rulings](#re-run-under-the-rulings-2026-11-07). The commands in Reproduce below give the new rows.

- `interp.py`:
  - `--order slot` (default, 04 §3 as ruled) and `--order spawn` (the pre-ruling "spawn order", which is S1's walk for Pong). The phase-3 walk, `emit`, phase 4 and the trace's `at` all use the one order.
  - `--rng design` (default) and `--rng s1-lfsr`.
  - `pal` and `anim` added to every actor's root fields (01 ▸ actor body), so that the ROM's are compared.
  - Pokes from `programs.POKES`, applied before phase 1.
  - The DAS and event cases are unaffected; `run_all.py` re-run gives 0 unexpected results.
- `oracle.py`:
  - `$live`, `$pools`, `$at` (prints the ROM's statement through the `.sym`) and `$excluded`.
  - A u16 tick counter and `$hex` addresses.
  - Pokes sent as `writes` at the stop before their tick.
  - A per-field list of first tick and count.
- `s1layout.py` (new): the adapter above.
- `pong_oracle.py` (new): builds the ROM, adapts the layout, and runs 4 configurations × 3 scripts.
- `programs.py`: `pong-rally`, `pong-score` and `POKES`.
- `trace.md`: the reconciled convention and the new layout keys.

### Reproduce

gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798), binary mtime Nov 7 18:03:14 2026, gbcli `main` at `43c1122`; RGBDS 1.0.4; Python 3.14.7. WORKDIR is a scratch directory, and the driver makes WORKDIR/.gbcli/ itself.

- `python3 -I spikes/s2/pong_oracle.py WORKDIR` prints every first divergence, the table above, and the coverage of each script. It exits 1 while the `design` row is nonzero. It builds with `gbcli build . --src rom/pong --include include --include ../s3/include --out WORKDIR/pong.gb` from spikes/s1/, and deletes the `spikes/s1/build/` it creates.
- One cell by hand: `python3 -I spikes/s2/s1layout.py spikes/s1/layout.json WORKDIR/pong.sym WORKDIR/pong-layout.json`, then `python3 -I spikes/s2/interp.py pong pong-rally 3600 WORKDIR/t.jsonl --order spawn --rng s1-lfsr`, then `python3 -I spikes/s2/oracle.py WORKDIR/t.jsonl WORKDIR/pong.gb WORKDIR/pong-layout.json pong-rally WORKDIR`.
- It was run twice, in fresh workdirs, with identical figures.

### Not compared, and why

- `camera.x`/`y`: Pong has no camera, and S1's ROM has no camera symbol. The interpreter's 0, 0 is printed as "not compared".
- `gen` is compared, but Pong never kills, so it is 0 throughout on both sides. A kill/respawn case is the platformer's or S0's to cover.
- The CPU paddle never misses, because the ball's |vy| is 1 and the paddle moves 1 px a tick. So the player can score only by poke, which is why `pong-score` exists.

### Re-run under the rulings (2026-11-07)

Job leaf `2r5ADc`, agent `pongfix`. The main thread ruled on both causes above: 04 §3 now says the walk is kinds in declaration order, single and pooled alike (a single actor is a one-slot pool), slots in index order; and 04 §6's `rand` is kept, so S1's LFSR was a lowering bug (erratum in the [S1 finding](2026-11-07-spike-s1-lowering.md)). **Verdict: the Pong half of sDx PASSES:** 0 divergences in the design configuration under all three key scripts.

**What changed.**

- `spikes/s1/include/rt.inc`: `Rand0` is now S2's `rom/num` xorshift16 (7, 9, 8), verbatim, and returns HL = `next()` (A = its low byte; BC and DE kept). `Range` is `lo + r mod count` by a 16-step restoring remainder on HL (B = count, 0 meaning 256; C = lo). The seed is 1. The call sequence (`call Rand0` / `ld b, n` / `ld c, lo` / `call Range`) is unchanged, so Pong's main.asm is untouched. All 8 ROMs under `spikes/s1/rom/` build. S1's tests still pass (`python3 spikes/s1/s1.py pong WORKDIR`: P1–P7 7/7). The scheduler figures are unchanged (`python3 spikes/s1/s1.py sched WORKDIR`: plat11 526 M; syn64 3,041–3,158 M, mean 3,051.4), as expected, since `rand` is not in the walk. No WRAM symbol moved. ROM code after the seed's initialization moved: `Rand0` from `$11FB` to `$11FA` (the seed's code is a byte shorter), and `Range` from `$1215` to `$1227`.
- `interp.py`: `--order decl` is the default. It is the corrected 04 §3 order, computed from the program's declarations (kinds in `actors` order; for a pooled kind, its pools in declaration order, then slots in index order), never from spawn order. `--order singles-first` is the superseded first wording, and `--rng s1-lfsr` is S1's old generator. Both are kept only as calibration. `--order spawn` was removed: it gave S1's order for Pong only by accident.
- `programs.py`: `pong-rally`'s key log is now made by a closed-loop run in the design configuration, the one the ROM now runs, rather than in the old `as-rom` configuration. So its coverage changed slightly (below).
- `pong_oracle.py`: three configurations: `design`, `old-order` and `old-rng`. It exits 0 only if `design` is 0 and both calibration rows are nonzero in every script.
- `rand_cost.py` (new): the K12 cycle cost, below.
- `trace.md`: the order flags, and the statement that the `actors` list order is not compared.

**Figures** (field-ticks over 3,600 ticks; 36 fields, 3 liveness tests and 1 pool count per tick):

| configuration | `pong-rally` | `pong-mash` | `pong-score` |
|---|---|---|---|
| `design`: `--order decl --rng design` (04 as corrected) | **0** | **0** | **0** |
| `old-order`: `--order singles-first --rng design` | 2,760 | 2,336 | 486 |
| `old-rng`: `--order decl --rng s1-lfsr` | 24,199 | 23,308 | 4,892 |

Both calibrations are caught at the first tick the earlier run named. `old-order` first diverges at tick 96 (rally, score) or 106 (mash) on `actors.Paddle[1].pos.y`: interpreter 16,640, ROM 16,384. `old-rng` first diverges at tick 1 on `rng.default`: interpreter 44,257, ROM 1. Its first consequence is at tick 32 or 42, on `Ball.vy`.

Coverage of the design traces:

- `pong-rally`: 5 serves, 5 CPU points, 1 CPU WINS, 42 rally hits, \|vx\| up to 3, and 25 wall bounces.
- `pong-mash`: 20 serves, 4 CPU WINS, 3 returns to the title, and 4 rally hits.
- `pong-score`: 12 serves, 6 player points, 6 YOU WIN, and all 12 poke events in `wait until`.

**Rand's cost** (`python3 -I spikes/s2/rand_cost.py WORKDIR`: `gbcli measure` over Pong's serve sequence, the first serve after Start, seed 1, 3 iterations, all equal):

| span | before (LFSR) | after (04 §6) |
|---|---|---|
| `call Rand0` through its `ret` | 36 M | 116 M |
| `ld b` / `ld c` / `call Range` through its `ret` | 129 M | 236 M |
| the whole K12 sequence | **165 M** | **352 M** |

The frozen table's K12 cost of 6 + 38 + 30 (74 M) did not hold even for the LFSR: its 8-step multiply alone costs about 120 M. Two things make the new routine cost more. The first is the verbatim `x << 7` loop (7 × 8 M); a rotate-through-carry form of the same shift is cheaper but was not built, because the brief said to reuse the checked routine. The second is the 16-step remainder, about 13–14 M a step, depending on the data. In Pong it runs once a serve, so the cost does not matter here; a game that calls `rand` per actor per tick would want the cheaper shift and a small-count remainder.

**Reproduce** (same gbcli and RGBDS as above; WORKDIR a fresh scratch directory; run twice in fresh workdirs, identical figures; exit 0):

- `python3 -I spikes/s2/pong_oracle.py WORKDIR`
- `python3 -I spikes/s2/rand_cost.py WORKDIR`
- `python3 spikes/s1/s1.py sched WORKDIR` and `python3 spikes/s1/s1.py pong WORKDIR` (make `WORKDIR/.gbcli/` first; delete the `spikes/s1/build/` they leave)
- `python3 -I spikes/s2/run_all.py WORKDIR`: 0 unexpected results; the DAS and event cases have no actors, so the order change does not touch them.
- One cell by hand: as in Reproduce above, but `interp.py … --order decl --rng design` (the defaults).

**Still open.** `spikes/s1/layout.json` and `mklayout.py` still describe `rng.0` as the LFSR seeded `$ACE1`. Both are frozen and outside this leaf, and the adapter reads only the address. The table's K12 row (spikes/patterns.md, frozen) still names the LFSR and the 74 M cost; S1's erratum supersedes the generator, and the figures above supersede the cost.
