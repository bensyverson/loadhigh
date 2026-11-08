# Spike S2: the bit-exact oracle prototype and the numeric torture test

2026-11-07 · job leaf `2r5ADc` · risks R2, R13, R15 · criteria from [10 ▸ S2](design/10-risks-spikes.md), registered before the run and unchanged here.

**Verdict.** The numeric and order cases pass end to end against SM83 code running on gbcli. R15 **fails as worded**: aim vectors miss 1/256 in all 12 configurations measured, and two paper-game constants are inexact. The Pong and platformer ROM comparison was **not run**, because it is pending S1's builds and layouts. The platformer interpreter side was **not built**. The trace format and boundary protocol are written down and were exercised on real ROMs.

## Criteria

| id | criterion | result | figures |
|---|---|---|---|
| sDx | zero divergences on the compared state over 3,600 ticks of Pong and the platformer scene, three key scripts each | **not measured** | The Pong interpreter traces exist: 3 scripts × 3,600 ticks. The ROM side waits for S1's `spikes/s1/layout.json` and build. The platformer interpreter is not built (see Remaining). |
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

- Run the Pong ROM comparison when S1 lands.
- Build the platformer in the interpreter. This needs the kernel defined first (gap 4) and the anim/map-spawn rules, which is why it was not built here.
- Fix the R15 ruling.
- `at` in this prototype names the statement kind per trail, not a source line.
