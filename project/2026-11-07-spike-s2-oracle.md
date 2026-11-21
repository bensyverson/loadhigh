# Spike S2: the bit-exact oracle prototype and the numeric torture test

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. The frozen traces and numeric vectors are a static set in `fixtures/traces/`, and `trace.md` is now `project/design/trace.md`.

2026-11-07 · job leaf `2r5ADc` · risks R2, R13, R15 · criteria from [10 ▸ S2](design/10-risks-spikes.md), registered before the run and unchanged here.

**Verdict.** The numeric and order cases pass end to end against SM83 code running on gbcli. R15 **fails as worded**: aim vectors miss 1/256 in all 12 configurations measured, and two paper-game constants are inexact. The Pong and platformer ROM comparison was **not run**, because it is pending S1's builds and layouts. The platformer interpreter side was **not built**. The trace format and boundary protocol are written down and were exercised on real ROMs.

> **Update (2026-11-07, later the same day).** The Pong comparison has now been run, and the Pong half of sDx **FAILS as the design is written**. The interpreter running 04 as written diverges from S1's Pong ROM under all three key scripts. There are two causes, and both are semantic disagreements between S1's lowering and 04: the phase-3 order of the single kind `Ball` and the `rand` generator. With S1's two choices copied into the interpreter, there are **0 divergences** over 3 × 3,600 ticks. The tick boundary is one convention, not two. See [Pong against S1's ROM](#pong-against-s1s-rom-2026-11-07) below. The platformer half is still blocked.
>
> **Update 2 (2026-11-07, after the main thread's rulings).** The Pong half of sDx now **PASSES under the design's own configuration**: 0 divergences over 3 × 3,600 ticks. 04 §3 was corrected to S1's walk (kinds in declaration order, single and pooled alike), and S1's `rand` was replaced in `spikes/s1/include/rt.inc` with 04 §6's xorshift16, seed 1, `mod` range. See [Re-run under the rulings](#re-run-under-the-rulings-2026-11-07). The platformer half is still blocked, so sDx stays open.
>
> **Update 3 (2026-11-07, agent `platorc`).** The platformer half has now been run and **PASSES**: the interpreter, running 05's `std.platformer` bodies as written, agrees with S7's base platformer ROM at every tick boundary, **0 / 0 / 0** over 3 × 3,600 ticks, with no lag frame. Four calibration mutants are each caught. **With Pong's 0 / 0 / 0, sDx is met.** See [The platformer against S7's ROM](#the-platformer-against-s7s-rom-2026-11-07). One ROM departure from 04 §5 was found by reading and confirmed by a targeted check, but no script reaches it.

> **Update 4 (2026-11-09, agent `spk`, job leaf `5C1zde`): R13's two order rulings. The interpreter keeps both, and the frozen table's compiled walk breaks the first.** Rulings ▸ Fourteenth round 9 settled the two "Inherited ambiguities" of the [scheduler-walk recommendation](2026-11-07-rec-scheduler-walk.md). **gZm's PASS below was not evidence about the compiled walk.** Its order ROMs (`include/order.inc`, PROG 1–3) lower each wait as a due tick compared with `wTicks`, not as the table's T record. The same event case lowered through `spikes/patterns.md` §9 diverges. The details are in [R13's order rulings](#r13s-order-rulings-2026-11-09) at the end.

> **Update 5 (2026-11-09, agent `pat`, job leaf `qLcTZY`): the table is re-frozen for R13, and ROMs lowered from it agree with the interpreter.** `spikes/patterns.md` Errata 4 (SHA-256 `9e2444c057b1141f44a12a65c7d5bc820bd5309deba8e06091e8d415f30a0d48`, was `0714ba1c…`) adds the K8 raise, a `for`/`any`/`all` row (F1), a slot test that skips a kill-pending slot in CW_SLOT, CW_POOL and F1, CW_KILL, and the suspension rules of Fifteenth round 2 and 3. Lowered from it (`spikes/s2/include/r13.inc`), r13-wait, r13-for and the new r13-walk agree with the interpreter with **0 divergences** each, the r13-wait ROM taking the yield branch (timer 0 → 2) that ev_cw_fix did not. The same programs lowered from Errata 3's rows diverge: 3, 2 and 5 field-ticks, and 3 with CW_KILL alone left out. The interpreter now stops a killed slot for the rest of its tick (Fifteenth round 1). `python3 -B -I spikes/s2/run_all.py WORKDIR` exits 0. See [The re-frozen table against the interpreter](#the-re-frozen-table-against-the-interpreter-2026-11-09) at the end.

> **Update 6 (2026-11-09, agent `n19`, job leaf `24xAuE`): the Nineteenth round. The suspension rows are now run, not only counted, and the platformer comparison no longer passes against S7's ROM as built.** `spikes/patterns.md` Errata 5 (SHA-256 `0b2bc1019e637e2987c0abd11883b55f9f7c3a7901fee8eb1524d5271833a78d`, was `9e2444c0…`) applies rulings ▸ Nineteenth round 1–5. The interpreter now applies a suspension's start and end at the statement (Fifteenth round 2 and Nineteenth 1; it applied both from the next tick, and it ran the issuer's whole owner, not only its script). `emit` skips frozen and kill-pending owners, phase 4 skips a pair with a slot killed this tick, and a `wait press` counts from the next tick. ROMs lowered from Errata 5 (`spikes/s2/include/r19.inc`) agree with it on r19-susp, r19-kill and r19-press with **0 divergences**. The same programs lowered from Errata 4 diverge by 45, 13 and 19 field-ticks, and Errata 5's walks without K8's freeze test diverge by 15. `python3 -B -I spikes/s2/run_all.py WORKDIR` exits 0. **`python3 -B -I spikes/s2/plat_oracle.py WORKDIR` now diverges** (plat-run 6, plat-exit 36, plat-mash 12): S7's platformer ROM lowers its scene's `suspend others` from Errata 3's rows, so its actors run in the tick the suspension starts. A copy of S7's `main.asm` with only its phase 3 and phase 4 re-lowered from Errata 4 and 5 gives **0 / 0 / 0** (`python3 -B -I spikes/s2/plat_relower.py WORKDIR`, then `PLAT_SRC=WORKDIR/plat-e5 python3 -B -I spikes/s2/plat_oracle.py WORKDIR plat-run plat-exit plat-mash`), so the divergence is S7's stale lowering, not the interpreter; S7's file is not edited here, and sDx's platformer half needs that re-lowering (or a ruling that it may wait) to stand again. See [The Nineteenth round against the interpreter](#the-nineteenth-round-against-the-interpreter-2026-11-09) at the end.
>
> > **Superseded in part (2026-11-09, Update 7).** S7's platformer ROM has since been re-lowered (leaf `HwXQiq`), and `plat_oracle.py` agrees with it **0 / 0 / 0** again. `plat_relower.py` is retired.

> **Update 7 (2026-11-09, agent `r19fix`, job leaves `QZEpr1` and `HwXQiq`): a raised record frozen in its tick, the Twenty-second round, and the platformer passing again.** An independent review of f27ec7f found that a wait an `emit` enters ahead of the walk, frozen at its turn in the same tick by a suspension the emitter then reaches, waited **one tick too long in both executors**: a `yield` resumed at t + 2 and a `wait N` at t + N + 1. The oracle could not see it there, since both sides were wrong the same way. For a `wait press` they diverged, because the table tested the edge from t + 2. 04 §3 and §5 leave no room for the extra tick, so it was fixed as a bug, not ruled. `interp.py` no longer adds a frozen tick to a wait entered that tick, tests the freeze before each `on hit` entry (Twenty-second round 2), and reads `K.alive` false once killed this tick (Twenty-second round 3). `spikes/patterns.md` Errata 6 (SHA-256 `2344a4d188db0a83ca317a2eb1ebe57ac3c491e32e6acb2061efeb4a2cacb266`, was `0b2bc101…`) adds a per-tick raise list that the skipping guard takes back. A new program, r19-freeze, lowered from Errata 6 (`rom/r19_freeze`), agrees with the interpreter with **0 divergences**, and lowered from Errata 5 (`rom/r19_freeze_e5`) it diverges by 18 field-ticks. No existing S2 trace changes. S7's platformer is re-lowered from the current table, and **`plat_oracle.py` agrees 0 / 0 / 0 against S7's own ROM**. See [Errata 6 against the interpreter](#errata-6-against-the-interpreter-2026-11-09) at the end.

> **Update 8 (2026-11-09, agent `e7`, job leaf `mk5GSM`): every skip of a raised record takes its raise back, and an `emit` no longer enters a pooled script on a frozen slot.** An independent review of 27f487b found that Update 7's invariant, "only a guard ever skips a frozen record", was false. In a pooled kind holding a `suspend others` site, the CW_SUSP owner test skips the site's script on every slot but the issuer's, and it took no raise back. So a slot that the same `emit` had entered and raised ahead of the walk waited a tick late. The review also found that K8's freeze test left out the entered script's own bits, so the same script on a later slot was entered after an earlier slot had suspended. And the raise list had no stated bound and a quadratic take-back. The interpreter was right on both programs (a hand trace of 04 §3 and §5 agrees), so it is unchanged, and its two new tests are guard tests. `spikes/patterns.md` Errata 7 (SHA-256 `3d86581d8670bd35f2488f86f1b42fe2d6f0388980b1e4c2657c1a3ccccc21fe`, was `2344a4d1…`) replaces the list with a per-record mark, a link chained from a head word. The mark is set and tested in O(1), unmarked in O(raises), and needs no bound. Every skip path takes back by it, the owner test's included, and the freeze test holds the script's own bits. Two new programs, r19-owner and r19-self, lowered from Errata 7, agree with the interpreter with **0 divergences**. Lowered from Errata 6, they diverge by 1 and 11 field-ticks. `rom/r19_freeze`, re-lowered from Errata 7, still agrees. S7's dead phase-4 freeze test is dropped, and `plat_oracle.py` still gives 0 / 0 / 0. See [Errata 7 against the interpreter](#errata-7-against-the-interpreter-2026-11-09) at the end.

> **Update 9 (2026-11-09, agent `e8`, job leaf `QwUJY0`): kinds shared across scenes.** An independent review of ad5cc02 found nothing serious, and three gaps in the text. Errata 7 stated marking per scene, but a kind's code is shared by every scene it lives in, and nothing fixed where that code found `wRaisedH`, `wSuspend` and `wSuspOwner` in each scene. The reason given for K8's freeze-test change was untrue in a handler body's first block. And this finding called the 24-slot tick's 1,410 M "close to" 1,500, where the tick's entries alone cost 1,632 (corrected in place below). `spikes/patterns.md` Errata 8 (SHA-256 `d4aeb49cbe8f781db773f13d7ffc33ac1a1491a79c6978e6a2b125e168f1c264`, was `3d86581d…`) makes the suspension words program-fixed, outside the scene union. It puts K8's dispatch per scene, reached from a kind's shared code through a 3-byte vector per event (+ 4 M per emit, measured), so a scene with no suspend site neither tests the freeze nor marks. A new two-scene program, r19-scenes, lowered from Errata 8, agrees with the interpreter with **0 divergences**. Lowered as the review read Errata 7 (one dispatch carrying scene A's mark into scene B), it diverges by 11 field-ticks. The interpreter is unchanged. See [Errata 8 against the interpreter](#errata-8-against-the-interpreter-2026-11-09) at the end.

> **Update 10 (2026-11-09, agent `e9`, job leaf `10ykSB`): the raise follows the emitter's place in the walk.** An independent review of ad74542 (rev-e8) found one serious defect in Errata 8 and three gaps. K8 raise fixed each entry's raise when its dispatch was compiled, while Errata 8's one dispatch per scene and event serves every emitter of the event in the scene. So kind M, behind J, raised J as if it were K, ahead of J, and J's yield resumed a tick late. Two more cases, one found here and one the review suspected, have the same cause: an `emit` nested in an event handler runs at its enterer's turn, and an `emit` in phase 4 raised and marked after RAISE_UNMARK, leaving `wRaisedH` set through phase 5 and across a scene change. `spikes/patterns.md` Errata 9 (SHA-256 `cff1fd3ddba6ab865a4a1f6607a231c2af22f34d073ce76e5581c8395657d2d5`, was `d4aeb49c…`) keeps the emitter's place in one program-fixed byte, `wEmitPos`. A block at its own turn (or phase 4) stores it before its first `emit`, and a nested `emit` inherits it. A raise whose emitters disagree compares it (+ 6 M per emitting block, + 8 or 9 per compared raise, measured); a raise whose emitters agree stays static, so r19-scenes' ROM is byte-identical to Errata 8's. Five new cases, r19-m, r19-nest, r19-hit, r19-vec (which observes the vector) and r19-sw (which tests the scene change's clear of `wSuspend`), each agree with **0 divergences** on ROMs lowered from Errata 9 and diverge on Errata 8's lowering or on a ROM without the piece they test. The interpreter is unchanged. See [Errata 9 against the interpreter](#errata-9-against-the-interpreter-2026-11-09) at the end.

> **Update 11 (2026-11-09, agent `e9`, job leaf `10ykSB`): a scene's main starts at its first turn.** The independent review of 2d6cf0d found that nothing stored `wEmitPos` before a new scene's main's first block, which the two-scene ROMs ran inside the scene change, so an `emit` there read a stale place (its r19-start2: 1 field-tick). The cause was the ROMs, not the rule: 04 §3 starts a new scene's scripts in its first tick, the interpreter runs the main's first block at the main's first turn, and `r19.inc` does too, while `include/r19_scenes.inc` ran it early and its comment said the interpreter did the same. `spikes/patterns.md` Errata 10 (SHA-256 `a6c208955e264a26617f76929f0b820215e05ddb28c9e0334cbc458a9dc4dcf5`, was `cff1fd3d…`) states that the scene change and start-up set the main's resume to its entry and run nothing of it, so the block is a block at its turn and stores its own place. It also fixes the order of K8 raise's pooled compares where phase 4 can reach an entry. Re-lowered so, every earlier case still agrees, and r19-start and r19-start2 agree with **0 divergences**; the early run diverges on r19-start2. The interpreter is unchanged. See [Errata 10 against the interpreter](#errata-10-against-the-interpreter-2026-11-09) at the end.
>
> *Later the same day:* the verifying review found §9 still quoting r19-sw's old 9 field-ticks; it now gives 48 (and 9 under Errata 9). That one-line correction moves patterns.md's SHA-256 from `a6c20895…` to `7ff90c72e82cc55e3daec05f1d4615c208baf0d91e391e3c8c92963a6460e401`; the table's content is otherwise Errata 10.

## Criteria

| id | criterion | result | figures |
|---|---|---|---|
| sDx | zero divergences on the compared state over 3,600 ticks of Pong and the platformer scene, three key scripts each | **PASS** (updated 2026-11-07; was "Pong half PASS; platformer not measured") | Pong, design configuration, against S1's ROM with 04's `rand`: **0 / 0 / 0** field-ticks (`pong-rally` / `pong-mash` / `pong-score`, 3,600 ticks each). Calibration: the superseded walk gives 2,760 / 2,336 / 486, S1's old LFSR 24,199 / 23,308 / 4,892 ([re-run](#re-run-under-the-rulings-2026-11-07)). Platformer, against S7's base `rom/plat`: **0 / 0 / 0** field-ticks (`plat-run` / `plat-exit` / `plat-mash`, 3,600 ticks each, no lag frame). Each of four calibration mutants diverges ([platformer](#the-platformer-against-s7s-rom-2026-11-07)). *Was:* "The platformer is blocked on `std.platformer` kernel bodies". |
| 8p8 | every numeric case of 04 §6 identical on both sides | **PASS** | 249 arithmetic cases, 15 `sin`/`cos`, 36 `rand` and 36 `aim`: **0 mismatches**. The 5 D-MIXED-WIDTH rows were checked at type level. 20 literals agree with rgbasm's own `ROUND`. Calibration: making the interpreter's fixed-point product truncate instead of floor gives **45 mismatches**. |
| gZm | DAS-order and event-order cases identical (R13) | **PASS** | DAS: 120 ticks, 0 divergences. Event: 60 ticks, 0 divergences. Calibration: a ROM whose `ping` resumes at the emitter's slot gives **3 divergences**, the first at tick 9, `scene_fields.snap`, interpreter 1 against ROM 101. **2026-11-09:** these ROMs keep due ticks, not the table's T records. Event lowered through the table's compiled walk (`rom/ev_cw`) diverges, **9** field-ticks, the first at record 8 (`scene_fields.b`, interpreter 1, ROM 101). With the proposed fix (`rom/ev_cw_fix`) it gives 0 ([R13's order rulings](#r13s-order-rulings-2026-11-09)) |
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

> **Update (2026-11-08, agent `gaps1`, job leaf `UwiyIr`): the 256 table, reproduced.** `python3 -I spikes/s2/r15.py` now measures both tables: the 127 draft (`ldh_num.SINFX`, which rom/num still builds) and the design's `round(256·sin)` read directly as fx (`ldh_num.SIN256FX`; 04 §6, rulings ▸ Tenth round 2). It checks both against 1/256 and against the adopted bound of 4/256, and it exits 1 if any configuration of the design's table exceeds 4/256 (it exits 0). The 127 figures in the table above are unchanged. The 256 table's figures, worst component error vs the quantized angle, in 1/256:
>
> | speed | 16 dirs | 32 dirs | 256 dirs |
> |---|---|---|---|
> | 0.5 | 0.743 | 0.743 | 0.750 |
> | 1 | 0.487 | 0.487 | 0.499 |
> | 1.5 | 1.230 | 1.230 | 1.249 |
> | 2 | 0.974 | 0.974 | 0.999 |
>
> The table alone is off by at most 0.499/256 (against 1.846/256 for the 127 table). **The 4/256 bound holds in all 12 configurations for both tables:** 0 of 12 over it with the 256 table, whose worst is 1.249, and 0 of 12 with the 127 table, whose worst is 3.692 at speed 2 and 256 dirs. Against 1/256, 3 of 12 still fail with the 256 table, all at speed 1.5, and 12 of 12 with the 127 table. **The paragraph above was wrong about which column it quoted.** Its "0.49 at speed 1, 1.25 at 1.5 and 1.00 at 2" matches the **256-dirs** column (0.499, 1.249, 0.999). The 16-dirs column is 0.487, 1.230 and 0.974. Two consequences: the 4/256 bound would also have held for the old table at these speeds, with 0.31/256 to spare, so the table change buys margin rather than passing a bound that would otherwise fail; and the bound has not been measured at speeds above 2 px/f.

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
- `python3 -I spikes/s2/r15.py` (**2026-11-08:** both tables, against 1/256 and 4/256; it exits 1 if the design's 256 table exceeds 4/256)
- `python3 -I spikes/s2/run_all.py WORKDIR`: both order ROMs agree, `ev_swapped` diverges as expected, and the 3 Pong traces are written. (**2026-11-09:** it also builds `rom/ev_cw`, which diverges, and `rom/ev_cw_fix`, which agrees, and runs `test_interp_order.py` and `test_interp_keys.py`; see [R13's order rulings](#r13s-order-rulings-2026-11-09).) The Pong traces cover `on hit` and the speed-up only under `pong-track` (max hits 6, vx ±2). Under `pong-idle` the ball is never hit.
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

## The platformer against S7's ROM (2026-11-07)

Job leaf `2r5ADc`, agent `platorc`. **Verdict: the platformer half of sDx PASSES, so sDx is met.** The interpreter runs `spikes/s4/platformer.ldh`'s level scene, using 05 ▸ `std.platformer` ▸ The bodies exactly as written, with PG-1's recommended `props_at`. It agrees with S7's lowering of the same scene (`spikes/s7/rom/plat`, the base build, read and not edited) at every one of 3 × 3,600 tick boundaries. No run had a lag frame. Each of four one-step mutants of the interpreter is caught, and the write-watch localization names the statement on each side.

### What was built (spikes/s2/)

- **`plat_program.py`**: the scene as a hand-built AST, statement for statement. Every statement carries its source line: `@L<n>` for platformer.ldh and `@K<n>` for 05-runtime-kernels.md. The trace's `wrote` therefore names a kernel line, for example `pos.y @K204` against the ROM's `MoveY+73`. It also holds `calibrations()`, the four mutants.
- **`interp.py`**, extended for the platformer, and inert for a program that declares none of these features. Pong's and S0's traces are unchanged (below). The additions:
  - records, as flattened fields (`vel.x`, `body.hurt`, `hit.pickup.x`);
  - `inout` arguments, as references into the caller's store;
  - `fn`s and `proc`s with parameters and `return`, run to completion because they never wait;
  - labeled record construction (`TileCell(x: …, y: …)`), tuples, `as` checked as 04 §6 says, `<<`/`>>`, `ceil`/`floor`, and a field of a call's result (`props_at(…).solid`);
  - a `ram` map's shadow, with `props_at` and `settile`, and the legend's spawns at scene start;
  - `race` (branches in textual order; the first to complete ends it), `suspend others` (other owners' trails and timers freeze, and so does `on hit`) and `kill` (freed in phase 5);
  - PG-2's bottom-centered hitbox, and phase 6's animation step.
- **`plat_scripts.py`**: the three key scripts and their pokes.
- **`layout/plat.json`**: the ROM's map, written from main.asm's EQUs.
- **`plat_oracle.py`**: the driver. It builds the ROM from `spikes/s2/` and deletes the `spikes/s2/build/` that gbcli leaves. It compares through S0's `compare.py` machinery (display read after the drain, lag from `wVBlanks`, write-watch localization), adding `$scoped` paths.
- **`plat_tests.py`**: S1's PsM criterion (S1 finding ▸ The platformer's tests on gbcli).
- **`oracle.py`**: `flatten` also emits `maps.<m>.r<r>c<c>`. **`trace.md`**: the two layout additions.

**One change to the interpreter's existing behavior: `goto`.** The prototype ended the tick's phase 3 at a `goto` and skipped phase 4. 04 §3 says "the issuing trail stops at once, and the other trails of this and later owners still run their turns this tick", and S7's ROM does that. The interpreter now raises a trail stop and runs the rest of the tick. Pong could not show the difference, since its actors write nothing that survives the scene change. Re-run after the change: Pong is 0 / 0 / 0 and both calibration rows are unchanged; S0's table is identical to its finding, cell for cell (both under Reproduce).

### Choices where the design is silent (each the same on both sides)

| choice | 04/05/09 | here | the ROM |
|---|---|---|---|
| when a scene's map spawns are live | silent | live for the scene's first tick | LevelInit copies them live in phase 5 |
| a `ram` shadow across `goto` | silent | it is the showing scene's, reset at scene start | in the union, re-copied by LevelInit |
| the type of a shift | silent (PG-3) | the left operand's type | same |
| a hitbox smaller than its sprite | silent (PG-2) | bottom-centered, (2, 1) for 12×15 | `PAIR_AXIS` biases for the same box |
| the animation counter | 09 says only that `anim run` sets `frame` "each tick" | **copied from S7's `DrawActor16`**: a u8 per actor, stepped in phase 6 only while `anim` is not none, never reset by a new `anim`, stepped before the frame is chosen, running for frozen owners; `anim` holds the anim's id (its first frame + 1) | the same |
| `on hit` during `suspend others` | 04 §5 freezes "every other … handler" | frozen | **not frozen** (departure, below) |

The animation row is a **real gap for Ben**. The `plat-cal-anim` mutant, which takes 09's other natural reading (a new `anim` restarts its cycle), diverges on `Hero.frame` from the first run start in every script: 584 / 214 / 111 field-ticks. The author's own guard, `if h.anim != hero.run { h.anim = hero.run }`, suggests the restart reading. 09 should say which.

> **Correction (2026-11-14, leaf `u6V1iY`):** ruled the restart reading (rulings ▸ Twelfth round 18; 04 §7 ▸ Animation), with a frozen actor's counter stopped too, and since rulings ▸ Eighty-second round 7 `interp.py` runs it: the base configuration now restarts, stops for frozen actors and wraps at the cycle's length, and `plat-cal-anim` is the mutant that keeps S7's `DrawActor16` counter (`anim_s7`). S7's ROM was not rebuilt, so the base configuration no longer agrees with it on an animating actor's `frame`, and the 0 / 0 / 0 rows here are history (fixtures/README.md ▸ traces).

### The key scripts (plat_scripts.py)

Each is a key log made once by a closed-loop run of the interpreter in the design configuration, then replayed open-loop on both sides, as `pong-rally` is. None ever holds Left with Right (gbcli masks it; S0 finding). START traps the hero (S7 D3), so pokes put it back on the open floor at (72, 120), as F1–F3 do. Every script ends with the same exit segment (ticks 3,000–3,599): coins poked to 7, the coin at row 15 column 8 restored, walker 0 squashed; then the bot takes the 8th coin, which opens the door, jumps through row 13's gap and runs to the door. YOU WIN, Start, `restart()`, `goto Level`.

- `plat-run`: 600-tick cycles. Left into the coin and the spikes; a floor bot that jumps at walker 1 (a stomp, or a death); a drop onto row 4's one-way ledge, then off it, with an A press on coyote frame 6 (even cycles) or 7 (odd); a rise through the ledge (F8's setup); a fall from feet on the ledge's top pixel row (one-way's edge); a last run.
- `plat-exit`: the exit bot in all six cycles. In odd cycles walker 0 is alive.
- `plat-mash`: an LCG mash of none, Right, Left, A, Right+A, Left+A, Start and B, 6 ticks a choice.

What the design traces exercised (`plat_oracle.py`'s count; poke effects excluded):

| | jumps | coins taken | deaths (hazard / walker) | stomps | walker kills | door opens | wins | GameOvers | ticks running / airborne |
|---|---|---|---|---|---|---|---|---|---|
| `plat-run` | 20 | 5 | 6 (5 / 1) | 1 | 2 | 1 | 1 | 0 | 1,470 / 741 |
| `plat-exit` | 18 | 12 | 3 (0 / 3) | 0 | 3 | 4 | 3 | 0 | 459 / 498 |
| `plat-mash` | 71 | 4 | 14 (7 / 7) | 1 | 2 | 1 | 1 | 4 | 765 / 1,796 |

### Figures

Field-ticks over 3,600 ticks. Each tick compares 55 fields, 3 liveness tests and 3 display fields:

- `ticks`, `scene`, `lives`, `coins`, `rng.default` and `camera.x`/`y`;
- `Level.won` and the 10 changeable map cells (8 coins and the 2 door cells), these two only while both sides are in Level;
- the hero's 17 fields: base, `vel`, `body`, `dead`, `killed` and `gen`;
- each walker's 10 fields;
- `display`: `tear`, the shown buffer, and whether the backlog is empty.

| configuration | `plat-run` | `plat-exit` | `plat-mash` | first divergence (`plat-run`, else the first script that diverges) |
|---|---|---|---|---|
| **`plat`: 05's bodies and the choices above** | **0** | **0** | **0** | none |
| `plat-cal-anim`: a new `anim` restarts its cycle | 584 | 214 | 111 | tick 206, `Hero.frame` 1 vs 2. Last writers: the interpreter's phase 6 after `anim @L110`; the ROM's `DrawActor16+30` |
| `plat-cal-coyote`: `can` uses `coyote_left > 1` | 322 | 0 | 0 | tick 346 (frame 6's press), `Hero.pos.y` 23.0 vs 17.25 px. The ROM writes `vel.y` at `TryJump.fi2+35` (K150, the jump), and the mutant does not |
| `plat-cal-hitbox`: the hero's box is its 16×16 sprite | 169 | 9,700 | 7,973 | tick 3,383, `Hero.killed` 1 vs 0 (`@L65`, which the ROM never writes) |
| `plat-cal-oneway`: `from_above` uses `<=` | 600 | 0 | 0 | tick 500 (the edge poke), `Hero.pos.y` 16.0 (it lands) vs 17.25 (it falls through) |

`plat_oracle.py` exits 0 only if the `plat` row is 0 and every mutant diverges somewhere. Two mutants are caught only by `plat-run`, because only it reaches coyote frame 6 and the one-way pixel edge. The first run of the scripts reached neither, and both mutants passed all three scripts with 0. The two setups were added for that reason, and the `plat` row stayed 0 after they were added. F4 and F8 do not pin these edges either (S1 finding).

**Lag and `display`.** S7's runtime is S3's layer, which drains once a frame. Revision 3 of 04 §7 makes the drain tick-locked, and the two agree when no frame lags. **No run lagged**: lag frames were 0 in all 15 runs, from `wVBlanks − wTicks`. `tear` is 0 on both sides, and the backlog is empty after every tick's drain on both sides: the HUD text and a coin's settiles are well under B = 170. `tear_unallowed` is 0.

### Departures found

- **ROM, 04 §5:** S7's phase 4, `LevelCollide` (`spikes/s7/rom/plat/main.asm:632`), runs `on hit` while `suspend others` holds. Its phase-3 walk tests `wSuspend` (`LevelWalk`, line 191), but phase 4 does not. Nothing moves while YOU WIN is up, so no script or corpus test reaches it. `plat_tests.py`'s extra check X1 pokes walker 0 onto the frozen hero: the interpreter keeps `killed` false, and the ROM sets it. This is a lowering bug, not something to copy. The fix belongs in the phase-4 emitter: skip frozen owners' handlers.
- **Not compared, recorded for S7 and the compiler:** `LevelInit` (main.asm:180–187) draws the map to VRAM only when the LCD is off, at boot. So after a win or a GameOver, the restarted Level's shadow has its coins back but the screen keeps the old background, with taken coins erased and GAME OVER's text still showing. Neither side runs 04 §7's implicit `cut` at scene start. Both queue the first tick's writes through the budget instead, which gives the same display state here because they fit.
- **05, prose against body:** the prose says one-way tiles stop a hero "falling with its feet at or above the tile's top before the move". The body says `was_bottom < cell_start(r)`, "feet clear of row r". Feet whose last pixel is the tile's top row are "at" the top in the prose and not clear in the body. Both sides run the body, and the `plat-cal-oneway` mutant is the prose's reading. The prose should say "above".

### Deviations

- Walker 0's legend cell (row 12, column 15) is inside row 13's wall. It is placed at y 88 on both sides, as S7 D3 places it (`spawn_at` in plat_program.py). START's trap (S7 D3) is worked around by pokes, not by editing the map.
- `pools.walkers` is not compared: it has no single ROM address. Each slot's liveness is compared every tick, and that determines the count.
- `$scoped`: `Level.won` and the map cells are compared only while both sides are in Level. The scene itself is compared every tick, so a scene mismatch cannot hide behind this.
- Map cells are an addition to 06's compared state, and pokes may restore one: the exit segment pokes the coin at (15, 8) back.

### Reproduce

gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798) at `/Users/ben/git/gbcli/target/release/gbcli`; RGBDS 1.0.4; Python 3.14.7. WORKDIR is a scratch directory; the drivers make `WORKDIR/.gbcli/` themselves.

- `python3 -I -B spikes/s2/plat_oracle.py WORKDIR`: the table above, coverage, first divergences and their localization. Exits 0. Use `… WORKDIR plat-run` for one script, design row only.
- `python3 -I -B spikes/s2/plat_tests.py WORKDIR`: F1–F8 on both sides, and X1.
- Regression after the interpreter changes: `python3 -I -B spikes/s2/pong_oracle.py WORKDIR` gives design 0 / 0 / 0, old-order 2,760 / 2,336 / 486 and old-rng 24,199 / 23,308 / 4,892, exit 0. `python3 -I -B spikes/s0/s0.py build WORKDIR`, then `… compare WORKDIR`, gives the S0 finding's table exactly, `s0-mash`'s registered 3,118 FAIL included; it exits 1 for that reason, as it did before. (**2026-11-09:** `s0-mash` is now refused as D-KEYS-OPPOSING and not compared, under the reworded Qf7, so `s0.py all` exits 0; S0 finding, 2026-11-09 update.)

## R13's order rulings (2026-11-09)

> Agent `spk`, job leaf `5C1zde`. The two rulings of rulings ▸ Fourteenth round 9, checked in the interpreter and against the table's lowering. gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798), RGBDS 1.0.4, Python 3.14.7.
>
> **The rulings.** (i) A `wait N` (or `yield`) entered in tick t through an `emit` resumes in tick t + N (t + 1), even when the walk reaches the waiting record later in tick t. (ii) `for k in ks` skips a slot killed earlier in the same tick.
>
> **The interpreter's cases** are `programs.R13_WAIT` and `programs.R13_FOR`, with scripts `r13-wait` and `r13-for`, written out as LoadHigh in `programs.py`. `spikes/s2/test_interp_order.py` holds 8 tests: `python3 -B -I -m unittest discover -s spikes/s2 -p 'test_interp_order.py'`.
>
> - **(i) was already the interpreter's behavior, and its 4 tests were green on their first run.** `wait N` stores a due tick, `ticks + N`, so a record the walk reaches later in the same tick is not due. The cases: the scene emits into a later actor's `wait 2` and `yield`; one actor emits into a later actor's `wait 3`; and a later actor emits into an earlier actor's `wait 2`, whose record the walk has already passed. To show the tests bite, a scratch copy of `interp.py` was mutated to count such a wait once at the target's turn, as the table's T record does. The 3 forward cases failed (b reached 2 at tick 6, not 7; c at tick 5, not 6; d at tick 22, not 23), and the backward case passed, as it should. The mutant was never in the tree.
> - **(ii) the interpreter had no `for` statement.** Its 4 tests failed first (`ValueError: for`, red). The new statement `("for", name, pool, body)` iterates the slots live at loop entry and skips one whose kill is pending when the loop reaches it. After it, all 8 pass. Mutation: with the skip removed (scratch copy), `test_for_skips_a_slot_killed_earlier_this_tick` fails, (3, 7) against (2, 5), and the other 7 pass. The case: three Mortals with ids 1, 2 and 4, where the scene names id 2 at tick 5 and that Mortal kills itself in its turn, before Counter's `for k in ms`. Counter sees 2 slots, id sum 5, in tick 5. That is the same as in tick 6, after phase 5 frees the slot.
>
> **The ROM side of (i): the table's compiled walk resumes such a record a tick early, as the recommendation suspected.** CW_T (`spikes/patterns.md` §9, `spikes/s1/include/cw.inc`) counts a T record's timer at its owner's turn and resumes the record when the count reaches 0. T6 stores N. A record that an emit wrote ahead of its turn in tick t is therefore counted in t, and it resumes in t + N − 1. A `yield` (T7, timer 0 with the resume set) resumes in t itself. The case was built cheaply on S2's event program, whose `on press a` enters `on ping`, a later handler of the same owner, through the emit. The walk then reaches `on ping`'s record later in the tick, which is ruling (i)'s situation ("whatever the owner order"). `include/order.inc` PROG 4 (`rom/ev_cw`) lowers it as the table does: `on press a` and `every frame` as D handlers, `on ping` as a T record with T6 and T10, K8's idle test, and `cw.inc`'s `CW_T` included unchanged. `python3 -B -I spikes/s2/run_all.py WORKDIR` (exit 0) compares it with the interpreter's `event` trace through `oracle.py`. It gives **9 field-ticks**, the first at record 8: `scene_fields.b`, interpreter 1, ROM 101, with `n` 0 against 1. Each of the 3 accepted pings resumes one tick early (`b`, `n` and `snap` are 3 ticks each).
>
> **What the lowering must do, and the fix measured.** After an `emit`'s synchronous entry into a handler whose record lies *ahead of the emitter in this tick's walk*, the emitter raises that record's timer by 1 if the entry left its resume set. A yield's timer 0 counts as 1, so it becomes 2. The walk takes the extra count back at the record's turn in the same tick, and the wait then resumes at t + N (t + 1). Whether the record is ahead is static for an emit into the scene, into another kind (kinds are walked in declaration order), into a later handler of the same owner, and from phase 4 (never ahead). It is dynamic only between two slots of one pooled kind, where it is a compare of the two slot bases. PROG 5 (`rom/ev_cw_fix`) adds the fix to PROG 4's emit and costs nothing in the walk. Per accepted entry it costs 26 M after a wait (29 when the timer's low byte carries), 31 M after a yield, and 11 M when the entry left no wait [I, by instruction count]. It agrees with the interpreter: **0** divergences. Two limits apply. The event program's wait is `wait 3`, so the fix's yield branch (timer 0 → 2) is not exercised on the ROM. And a handler that can be entered this way and that yields needs a T record, not an R one, since an R record has no timer to raise. Ruling (i) is not yet in `spikes/patterns.md`'s rows (K8, T6, T7, §9) or in design 06. That is an integration note for the main thread, since this leaf edits neither.
>
> Two alternatives were weighed and rejected. Counting every timer in a separate phase-2 pass, as 04 §3's wording suggests, still resumes a timer-0 yield in t, and it costs a second visit to every T record every tick. A "written this tick" bit in the resume's high byte, which is free since resumes sit below $8000, needs a test on every visit of every record and a clear on every resume.
>
> **The ROM side of (ii): no ROM case was built, because the table has no row to lower.** `spikes/patterns.md` has no row for `for k in pool`. S7 lowered its protocol walks (`for p in Pushable`, `any`, `all`) as CW_POOL's slot test (S7 finding ▸ convention 6). That test treats a kill-pending slot (bit 6 of the kind byte, §8) as live, as the walk must for the slot's own turn. Lowered that way, a `for` would visit a slot killed earlier in the tick and diverge from ruling (ii). No S7 scenario kills a slot before such a walk, so no S7 figure is affected. **What the lowering must do:** a `for`/`any`/`all` slot test must skip a kill-pending slot as well as a free or reserved one. Since live kind ids are 1–63, one test covers all three: `ld a, [de]` / `dec a` / `cp $3F` / `jr nc, skip`. That is 7 M for a visited slot and 8 for a skipped one [I], against CW_SLOT's test at 8 live. A slot killed by the loop's own body, and not yet reached, is skipped by the same test. **What a ROM case would cost:** no S2 ROM has pools, kills or a phase-5 lifecycle. A case on `order.inc`'s pattern would need a 3-slot pool, the kill row K4, a phase-5 pass and the slot test above, about 80 lines plus a layout with liveness. But it would test a row written for the case, not one from the frozen table, so it would add little beside the interpreter test until the table has a `for` row.
>
> **Superseded in part (2026-11-09, Update 5).** "Ruling (i) is not yet in `spikes/patterns.md`'s rows" and "no ROM case was built, because the table has no row" no longer hold: patterns.md Errata 4 carries both rulings, and the ROM cases are built against it, below. The slot test above is F1's, and it costs 7 visited and 8 skipped as stated; "against CW_SLOT's test at 8 live" compared a different span, since CW_SLOT's own test with the jump not taken is 7 too (`ld a, [de]` 2, `add a` 1, two `jr` not taken 2 + 2).

## The re-frozen table against the interpreter (2026-11-09)

> Agent `pat`, job leaf `qLcTZY`. gbcli 0.1.0, RGBDS 1.0.4, Python 3.14.7, as above.
>
> **What changed in the table.** `spikes/patterns.md` Errata 4 (SHA-256 `9e2444c057b1141f44a12a65c7d5bc820bd5309deba8e06091e8d415f30a0d48`; the previous freeze was `0714ba1c25a8b590fff607f38a7c601f6400b3a4fffb26803bd27b6aebc0600c`) applies rulings ▸ Fourteenth round 9 and Fifteenth round 1–3. The **K8 raise** is the fix measured above as `rom/ev_cw_fix`, now `cw.inc`'s `EMIT_RAISE`. A handler that `emit` can enter ahead of the walk and that can yield is a T record. **F1** is a row for `for k in pool`, `any` and `all`. Its slot test, `ld a, [de]` / `dec a` / `cp $3F` / `jr nc`, skips free, reserved and kill-pending slots alike. **CW_SLOT** and **CW_POOL** take the same test, so the walk skips a slot killed earlier in the tick. **CW_KILL** (`ld a, [de]` / `bit 6, a` / `ret nz`) follows each trail in a kind's walk that can kill its own slot. §9's suspension now freezes at the statement, through a guard after each trail and kind holding an `others` or cut site. T16 gains a park test for a site an `emit` can reach while another script's bit is set, and T17 gives a cut its own bit. The rows' text is in patterns.md; this section is the evidence.
>
> **The interpreter.** Fifteenth round 1 was not its behavior: a slot killed in its own first trail still ran its later trails, and a slot killed by an earlier owner's emit still ran its turn. A new program, `programs.R13_WALK`, with script `r13-walk`, is written out as LoadHigh in `programs.py`. Mortals with ids 1, 2 and 4 each add their id to `after` and count `mains` in their script. At tick 5 Mortal 2 kills itself in its second handler. At tick 10 the scene's `emit doom` kills Mortal 4 before its turn. At tick 15 Mortal 1 kills itself in its last handler, which leaves only the script after it. There are 4 new tests in `test_interp_order.py`, class `WalkSkipsKilledThisTick`. All 4 failed against the old `turn` (after 7 for 5; (5, 2) for (1, 1); mains 3 for 2; (1, 1) for (1, 0)). A fifth test, `after` 7 at tick 4, was green during red and was removed. `interp.py`'s `turn` now returns as soon as its owner is killed, before each handler and before the script, and all 12 order tests pass (`python3 -B -I -m unittest discover -s spikes/s2 -p 'test_interp_order.py'`). The tick-15 test is the only one that needs the check before the script, since the check before each handler catches every other case. That was found by removing that check alone: the other three tests stayed green, which is why the tick-15 kill was added. The keys tests (12) still pass. Pong, S0's program and the event cases have no `kill`, so the change cannot reach them. The platformer has one kill, at the end of a walker's script, where nothing follows it in the walk. Its comparison is re-run below, under S7.
>
> **The ROMs.** `spikes/s2/include/r13.inc` lowers the three programs from the new rows, with `cw.inc` included. Its PROG 1, 3 and 5 are `rom/r13_wait`, `rom/r13_for` and `rom/r13_walk`. r13-wait's Late has three T records, its yielding `on ping` among them, and the scene's and Early's emits raise each record that lies ahead (both statically). Late's emit back into Early raises nothing, since Early lies behind it. r13-for's Counter runs F1 over a 3-slot pool. r13-walk's Mortal walk is three D handlers, a CW_KILL after each of the two that can kill, and an R script. The runtime's spawn and phase-5 pass are reduced to these slots (§10, not frozen). The calibrations are each program lowered from Errata 3's rows. They are PROG 2, 4 and 6 (`rom/r13_wait_e3`, `r13_for_e3`, `r13_walk_e3`), plus PROG 7, `rom/r13_walk_nokill`: Errata 4's CW_SLOT with CW_KILL left out. The layouts (`layout/r13-*.json`) compare every var, each actor's liveness, generation and base fields (and `id`), and the pool count. The camera and `rng` are not compared, since none of these programs moves or draws either.
>
> **Figures** (`python3 -B -I spikes/s2/run_all.py WORKDIR`, exit 0, "run_all: 0 unexpected results"):
>
> | ROM | lowered from | ticks | divergences (field-ticks) | first |
> |---|---|---|---|---|
> | `r13_wait` | Errata 4 | 60 | **0** | — |
> | `r13_wait_e3` | Errata 3 | 60 | 3 | tick 6, `vars.c` 1 against 2 (the yield, a tick early); then `b` at 7 and `d` at 23. The backward case `e` agrees on both |
> | `r13_for` | Errata 4 (F1) | 12 | **0** | — |
> | `r13_for_e3` | Errata 3 (S7's convention 6) | 12 | 2 | tick 6, `seen` 2 against 3 and `idsum` 5 against 7 |
> | `r13_walk` | Errata 4 (CW_SLOT, CW_KILL) | 20 | **0** | — |
> | `r13_walk_e3` | Errata 3's CW_SLOT, no CW_KILL | 20 | 5 | tick 6, `after` 5 against 7; `after` 2 ticks, `mains` 3 |
> | `r13_walk_nokill` | Errata 4's CW_SLOT, no CW_KILL | 20 | 3 | tick 6; `after` 1 tick, `mains` 2 (ticks 5 and 15). The emit's kill at tick 10 agrees: the slot test alone handles a kill before the turn |
>
> The oracle numbers a record by the tick that ends at it, so its "tick 6" is the interpreter's tick 5, where the key is pressed. `run_all.py` now counts a calibration as diverging only when `oracle.py` ran and reported a divergence. Before, any exit 1 counted, and two broken layouts (an address `wMs+15+1`) crashed the oracle and passed as calibrations on the first run.
>
> **Costs, measured** (`python3 -B -I spikes/s2/r13_cost.py WORKDIR`: `gbcli measure` between labels in `r13.inc`, which emit no code; exit 0, "0 spans differ from their counts"). The K8 raise costs 26 after a wait and 31 after a yield. The F1 loop costs 153 over 3 visited slots and 131 with one skipped (init 13, 7 + body 23 + 16 per visited slot, 8 + 16 per skipped slot, − 1, + 3). CW_SLOT costs 11 on a reserved slot (tick 0) and 11 on a kill-pending one (tick 10). CW_KILL costs 6 alive and 9 killed. Each equals its per-instruction count. The script was written after the labels and was green on its first run, so it shows agreement, not a caught mutation. The CW_KILL killed span ends at the next slot's label, which only the killed path reaches within it.
>
> **The other lowerings that cite the table**, checked against the rows Errata 4 changed:
>
> - **S1.** Its compiled-walk ROMs use `cw.inc`'s CW_SLOT and CW_POOL, whose code changed. Every slot in them is live, and the live paths cost the same (20 and 35). Re-measured with `python3 -B -I spikes/s1/s1.py sched WORKDIR cw11,cw64,cw64p,cw64l` (after `mkdir WORKDIR/.gbcli`): raw 267, 1,138–1,225, 1,713–1,800 and 1,510–1,597, identical to the frozen figures. So 239, 1,030, 1,605 and 1,402 stand. S1's Pong, plat11 and syn64 ROMs use the retired runtime walk and no changed row.
> - **S0.** `spikes/s0/rom/main.asm` uses CW_SLOT for its two single actors, which are always live. `python3 -B -I spikes/s0/s0.py all WORKDIR` gives doctor, build, compare, r16, power and probe all PASS, with s0-idle, s0-track and s0-mash2 at 0 / 0 / 0. The seeds are unchanged: seed1 915 and 997 from record 66, seed2 798 and 135 from 74. No S0 figure or verdict moves.
> - **S7.** Its ROMs include `cw.inc`, so a rebuild takes the new CW_SLOT. That matters only on a free slot, which now costs 11, not 9: the platformer's walkers after their death, and any free scroller slot. That adds 2 M per such slot per tick. Its kill, in a walker's script, is the last trail of its walk, so no CW_KILL applies. Its protocol walks (`grid.inc`, convention 6) are its own code, not `cw.inc`'s. Lowered by F1 instead, a visited slot costs 7, against convention 6's 7 where it used `jr` and 9 where it used `jp`, and a skipped free slot costs 8 against 6 or 7. No S7 scenario kills a slot before such a walk, so no S7 state changes. S7 was not re-run. Its figure nearest a gate is the platformer's movement ticks with both levers, 58.5–58.7% against 60%, about 250 M under, and 2 M per free slot cannot move a verdict either way. The platformer comparison was re-run against S7's ROM rebuilt with the new `cw.inc`, under the changed interpreter: `python3 -B -I spikes/s2/plat_oracle.py WORKDIR` (exit 0) gives **0 / 0 / 0** over 3 × 3,600 ticks (plat-run, plat-exit, plat-mash), and its four calibration mutants still diverge. So sDx's platformer half stands.
>
>   > **Superseded in part (2026-11-09, Update 6).** That 0 / 0 / 0 held because the interpreter, like S7's ROM, still applied a suspension from the next tick. Errata 4's CW_SUSP at the statement applied to S7's scene-level `suspend others` too, and this paragraph did not say so. Under the interpreter brought to Fifteenth round 2 and Nineteenth 1, S7's ROM as committed diverges (6, 36, 12), and a copy re-lowered from Errata 5 agrees (0 / 0 / 0): see the next section.
> - **S5's model** (`spikes/s5/model.py`) charges `SLOT_FREE = 9` per free slot. Under Errata 4 it is 11, so the model's minimum (every slot free) rises by 2 per slot. Its maximum (every slot live) does not move, and neither does S5's verdict, which rests on the maximum. A kind with a trail that can kill its own slot before a later trail would add CW_KILL's 6 (9 killed) to the maximum, and none of S5's games has one. S5 was not re-run, and `model.py` still holds Errata 3's 9.

## The Nineteenth round against the interpreter (2026-11-09)

> Agent `n19`, job leaf `24xAuE`. gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798), RGBDS 1.0.4, Python 3.14.7, as above.
>
> **What changed in the table.** `spikes/patterns.md` Errata 5 (SHA-256 `0b2bc1019e637e2987c0abd11883b55f9f7c3a7901fee8eb1524d5271833a78d`; the previous freeze was `9e2444c057b1141f44a12a65c7d5bc820bd5309deba8e06091e8d415f30a0d48`) applies rulings ▸ Nineteenth round 1–5. The **second walk** now carries every trail of the first, in the same order. Each run of trails that a suspension can freeze sits under a CW_SUSP guard that is tested at its turn. So the trails after the issuer run in the tick its body ends, and those before it stay frozen for that tick. A pooled `others` issuer's script runs in each slot of its kind behind a new CW_SUSP owner test [I]. K8 gains a **freeze test** before each entry where a suspension can be active, and a **slot test** (F1's) before each entry into an actor's handler. The **K8 raise** takes a `wait press` by its yield branch, and a handler that an emit can enter ahead and that can reach `wait press` is a T record. §10's phase 4 tests both slots of a pair with F1's test before each side. T16's park test is retired, since no entry can now reach a site while another script's bit is set. The 65,534 bound is ruled. The rows' text is in patterns.md; this section is the evidence.
>
> **The interpreter.** None of the four rulings was its behavior, and one older rule was not either. `suspend` set `suspender` to the issuing owner, and `tick` read it once at the top of phase 3. So a suspension started and ended from the next tick, and the issuer's other handlers kept running. Rulings ▸ Fifteenth round 2 (at the statement) had been applied to the table, by Errata 4, but not here. Three new programs, written out as LoadHigh in `programs.py`, test the rulings:
>
> - `programs.R19_SUSP` (script `r19-susp`): Pre, Mid and Post. Mid's `on press a` suspends with `{ s += 1; emit ping; wait 3; emit ping; s += 1 }`, A is pressed at 5, and B at 12 emits ping unsuspended.
> - `programs.R19_KILL` (script `r19-kill`): three overlapping Mortals. A at 5 makes Mortal 2 kill itself in phase 3 before Caller's emit. B at 10 makes Mortal 1 kill itself in its own `on hit`.
> - `programs.R19_PRESS` (script `r19-press`): the scene's `emit go` enters Late's `wait press a` and `wait until flag == 1` ahead of Late's turn. Late's `emit back` enters Early's `wait press b` behind the walk.
>
> `spikes/s2/test_interp_r19.py` holds **10 tests** (`python3 -B -I -m unittest discover -s spikes/s2 -p 'test_interp_r19.py'`). All 10 failed against the old `interp.py`, each with the old rule's value: the freeze start (5, 5, 5, 5) for (5, 5, 4, 4); Post's timer [1, 2, 2, 2, 2, 2, 3] for [1, 1, 1, 1, 2, 2, 3]; the issuer's other handlers (7, 7) for (5, 4); the end's deltas (0, 1, 0, 1) for (1, 1, 0, 0); `pg` 22 for 0 and 33 for 11; `pinged` 7 for 5; `hits` 14 for 5 and 5 for 1; and `g` [0, 2, 2, 2, 4, 4] for [0, 1, 1, 1, 2, 2]. The cases where the old and new rules agree are left out of the unit tests, since they were green before the change: the `wait until` entered ahead, the `wait press` entered behind, and the body's `s`. The ROM comparison covers them. `interp.py` now makes four changes. It keeps the issuing script as (owner, script label) and tests `frozen` at each trail's turn, so a frozen trail neither runs nor counts its timer, and the suspension starts and ends at the statement. `emit` skips a frozen or killed handler, tested at each entry. `collisions` stops a pair once either slot is killed. A `wait press` records the tick it was entered and is due only on a later tick's press. All **34** interpreter tests pass (12 order, 12 keys, 10 r19). To show each rule is caught on its own, five mutants of an in-memory copy of `interp.py` were run against the 10 tests; the tree was never edited, and the script was not committed. Each mutant reverts one rule, and only that rule's tests fail. Emit entering a killed slot fails 1 test. Emit entering a frozen owner fails 2. Phase 4 firing a pair with a killed slot fails 2. A `wait press` seeing its entering tick fails 1. Freezing by owner rather than by script fails 3: the start, the end and the issuer's other handlers. Pong, S0's program and the event cases have no `suspend`, no `wait press` entered by an emit and no kill, so the change cannot reach them. The platformer's one `suspend` does reach it (below).
>
> **The ROMs.** `spikes/s2/include/r19.inc` lowers the three programs from the new rows, with `cw.inc` included. Its runtime is `r13.inc`'s, plus a phase 4 reduced to the Mortal pairs. PROG 1, 4 and 6 are `rom/r19_susp`, `rom/r19_kill` and `rom/r19_press`. The calibrations are each program lowered from Errata 4's rows: PROG 2, 5 and 7, `rom/r19_susp_e4` (the second walk is the issuer alone, and K8 has no freeze test), `rom/r19_kill_e4` (K6's liveness test in K8 and phase 4) and `rom/r19_press_e4` (an R record with no raise). PROG 3, `rom/r19_susp_nofreeze`, has Errata 5's walks but no K8 freeze test, to show the freeze test is caught on its own. The layouts (`layout/r19-*.json`) compare every var, and each actor's liveness, generation and base fields (and `id`), and the pool count.
>
> **Figures** (`python3 -B -I spikes/s2/run_all.py WORKDIR`, exit 0, "run_all: 0 unexpected results"):
>
> | ROM | lowered from | ticks | divergences (field-ticks) | first |
> |---|---|---|---|---|
> | `r19_susp` | Errata 5 | 20 | **0** | — |
> | `r19_susp_e4` | Errata 4 | 20 | 45 | tick 6, `pg` 0 against 11 (the body's emit enters the frozen Pre and Post); then `ma`, `post` and `pt` at 9, where the ROM keeps Post frozen in the tick the body ends |
> | `r19_susp_nofreeze` | Errata 5's walks, no freeze test | 20 | 15 | tick 6, `pg` 0 against 11; nothing else diverges |
> | `r19_kill` | Errata 5 | 16 | **0** | — |
> | `r19_kill_e4` | Errata 4 | 16 | 13 | tick 6, `pinged` 5 against 7; `hits` 5 against 14 at 6 and 1 against 5 at 11 |
> | `r19_press` | Errata 5 | 24 | **0** | — |
> | `r19_press_e4` | Errata 4 | 24 | 19 | tick 6, `g` 1 against 2 (the `wait press` sees the press that entered it). The `wait until` and Early's `wait press` agree on both |
>
> As in the previous section, the oracle's "tick 6" is the interpreter's tick 5.
>
> **Costs, measured** (`python3 -B -I spikes/s2/r19_cost.py WORKDIR`: `gbcli measure` between labels in `r19.inc`; exit 0, "0 spans differ from their counts"). The 11 spans each equal their per-instruction count:
>
> - CW_SUSP at the statement: phase 3's form 9 run and 10 to the end; the kind walk's 8 run and 11 leaving it. These were [I] in Errata 4.
> - CW_SUSP guard in the second walk: 9 skipped (tick 6) and 8 run (tick 8, after Mid's body has ended in that walk).
> - K8's freeze test: 8 run (tick 12) and 9 skipped (tick 5, the body's emit).
> - K8's slot test on an absolute slot: 9 live and 10 kill-pending (tick 5).
> - The K8 raise after a `wait press`: 31, the yield's branch.
>
> The script was written after the labels and was green on its first run, so it shows agreement, not a caught mutation. A span inside the suspension has its head press A at tick 5, as the key script does.
>
> **The other lowerings that cite the table**, checked against the rows Errata 5 changed:
>
> - **S1.** No S1 walk ROM has a suspend site, an emit or a collision pass, and `cw.inc` gained macros without changing any. Re-measured with `python3 -B -I spikes/s1/s1.py sched WORKDIR cw11,cw64,cw64p,cw64l` (after `mkdir WORKDIR/.gbcli`): raw 267, 1,138–1,225, 1,713–1,800 and 1,510–1,597, identical. So 239, 1,030, 1,605 and 1,402 stand.
> - **S0.** `spikes/s0/rom/main.asm` has no suspend site and no emit. Its phase 4 enters the Ball's `on hit` for two singles that are always live, where F1's slot test and K6's liveness test cost the same (9) on a live slot. `python3 -B -I spikes/s0/s0.py all WORKDIR`: doctor, build, compare, r16, power and probe all PASS, with s0-idle, s0-track and s0-mash2 at 0 / 0 / 0. The seeds are unchanged: seed1 915 and 997 from record 66, seed2 798 and 135 from 74. No S0 figure or verdict moves.
> - **S7.** Its platformer and Sokoban each lower one scene-level `suspend others` from Errata 3's rows: a top CW_SUSP and a second walk with the scene's trail alone. Errata 4 already asked for CW_SUSP at the statement after the scene's trail, and Update 5 did not say that S7's ROMs lack it. Errata 5 adds the actors to the second walk under a guard. Under the changed interpreter, **`python3 -B -I spikes/s2/plat_oracle.py WORKDIR` now diverges**: plat-run 6, plat-exit 36, plat-mash 12 field-ticks (its four calibration mutants still diverge). The first divergence is plat-exit's record 85 (tick 84). There the scene's main has just entered its `suspend others` body (its `at` is `@L160`, the body's `wait press start`), and the interpreter writes nothing for the Hero in that tick, while the ROM runs the Hero's step, so `Hero.pos.x` is 35,520 against 35,904 until the restart. To check the cause, `python3 -B -I spikes/s2/plat_relower.py WORKDIR` writes a copy of S7's `main.asm` with only its phase 3 (the guard at the statement, and the second walk carrying the actors) and its phase 4 (skipped while `wSuspend` is set, §10, which S7's `LevelCollide` did not test) re-lowered. `PLAT_SRC=WORKDIR/plat-e5 python3 -B -I spikes/s2/plat_oracle.py WORKDIR plat-run plat-exit plat-mash` then gives **0 / 0 / 0**. That copy shows lag frames 1, 3 and 1, one per win, against 0 for S7's ROM. Each falls in the `goto Level` tick, where the actors now run their turn after the body ends and before the scene restarts. A scene change's tick is exempt from the tick budget (04 §3 ▸ Lifecycle), and lag changes no compared state. **So sDx's platformer half holds against a ROM lowered from Errata 5, not against S7's ROM as committed.** S7's file is not edited here. Re-lowering it moves S7's cost figures by about 9 M per Level tick (the guard) and 2 M per free slot in phase 4 (F1's test, 8 skipped against `jr z`'s 6). S7's figure nearest a gate is about 250 M under, so neither can move a verdict. The Sokoban is not compared by an oracle. Re-lowered, it gains the same guard, about 9 M per tick, and its suspended ticks are a win screen outside every measured tick.
> - **S5's model** (`spikes/s5/model.py`) charges only the unsuspended first walk (CW_SUSP's 8), which Errata 5 does not change. The second walk used to cost less than the first. It now costs the first walk plus its guards, about 8 M per run, in a tick that starts suspended and ends the suspension. For one site that is about three runs, so about 25 M over the first walk at most [I]. S5 was not re-run. Its verdict rests on the unsuspended maximum, and `model.py` still holds Errata 3's figures (Update 5).

## Errata 6 against the interpreter (2026-11-09)

> Agent `r19fix`, job leaves `QZEpr1` and `HwXQiq`. gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798), RGBDS 1.0.4, Python 3.14.7, as above.
>
> **The defect.** The independent review of f27ec7f found it (its probes were `probe_rev_r19_freeze.py` and `probe_rev_r19_q15q16.py`, kept outside the tree). An `emit` enters a waiting handler whose record lies ahead of the emitter in the walk. Later in the same tick, before that record's turn, a suspension freezes it. The emitter's own `suspend others` after the emit is the simplest way. 04 §3 says the entering tick's turn "neither counts the wait nor resumes it", and 04 §5 says a frozen trail neither runs nor counts its timer, so freezing that turn should change nothing. Both executors added a tick. `interp.py`'s `freeze()` pushed the deadline back for every frozen turn, this uncounted one included. The table's K8 raise adds one count for CW_T to take back at the record's turn, and a guard or the first walk's test at the statement skipped CW_T, so the raise stood. So a `yield` resumed at t + 2 and a `wait N` at t + N + 1, on both sides alike, which the oracle cannot see. For a `wait press` the two disagreed. The interpreter's `since` test saw a press at t + 1, while the raised timer made the table test the edge only from t + 2. The integrator judged that the design text leaves no room here and ruled it a fix. Reading 04 §3 and §5 again found nothing that supports the extra tick.
>
> **The interpreter.** `programs.R19_FREEZE` (script `r19-freeze`) is the case, written out as LoadHigh in `programs.py`. The scene's `on press a { emit go; suspend others { yield } }` enters three `on go`s of Late ahead of Late's turn: `yield; gy += 1`, `wait 2; gw += 1` and `wait press b; gp += 1`. A is pressed at 5 and 12, and B at 6 and 14. Expected: `gy` at 6 and 13, `gw` at 7 and 14, `gp` at 6 and 14. `spikes/s2/test_interp_r19.py` gains four tests: the yield, the wait, and the two Twenty-second-round probes (Q15, three overlapping Boxes whose first `on hit` suspends; Q16, `Solo.alive` read after Solo's `kill` in the same tick). All four failed against the old `interp.py`, each with the old rule's value: `gy` (7, 14) for (6, 13), `gw` (8, 15) for (7, 14), `late` 4 for 0, and `seen` 1 for 0. Two more tests were green on their first run, the `wait press` at (6, 14) and Late frozen at 5. They were removed, since a test that is green before the change tests nothing, and the ROM comparison covers both. `interp.py` now makes three changes. A `wait N` or `yield` records the tick it was entered, and `freeze()` adds no tick to a wait entered this tick. `collisions()` tests `frozen` before each `on hit` entry. `K.alive` reads false for a slot killed this tick. All **38** interpreter tests pass (12 order, 12 keys, 14 r19). **No existing trace changes.** Every program and script pair (das, event, r13-*, r19-susp/kill/press, five Pong scripts, three S0 scripts, and the platformer and its four calibrations under its three scripts, 31 pairs) was dumped before and after the change, and every file is byte-identical. None of those programs freezes a record in the tick an emit entered it, reaches a site in an `on hit`, or reads `alive` after a same-tick kill.
>
> **The table and the ROMs.** `spikes/patterns.md` Errata 6 (SHA-256 `2344a4d188db0a83ca317a2eb1ebe57ac3c491e32e6acb2061efeb4a2cacb266`; the previous freeze was `0b2bc1019e637e2987c0abd11883b55f9f7c3a7901fee8eb1524d5271833a78d`) adds a **raise list**. In a scene with a suspend site, each raise notes its record's timer address in `wRaised`, and the list is emptied at the top of phase 3. A CW_SUSP guard whose run holds a record K8 raise can reach takes that tick's raises in the run back on its skip path. The first walk's test at the statement jumps into the second walk wherever such a record lies later, so only a guard ever skips a frozen record.
>
> > **Corrected (2026-11-09, Update 8).** "Only a guard ever skips a frozen record" was wrong. In a pooled kind holding a `suspend others` site, the CW_SUSP owner test also skips one, and Errata 6 took nothing back there. The list also had no stated bound, and its take-back was quadratic. `spikes/patterns.md` Errata 7 replaces the list with per-record marks; see [Errata 7 against the interpreter](#errata-7-against-the-interpreter-2026-11-09). Errata 6 also applies the Twenty-second round: §10's phase-4 entries take K8's freeze test, and K6 takes F1's slot test. `include/r19.inc` lowers r19-freeze as PROG 8 (`rom/r19_freeze`, Errata 6) and PROG 9 (`rom/r19_freeze_e5`, Errata 5: no list, and the test at the statement goes to the end). `layout/r19-freeze.json` compares every var and Late's liveness, generation and base fields.
>
> **Figures** (`python3 -B -I spikes/s2/run_all.py WORKDIR`, exit 0, "run_all: 0 unexpected results"; every earlier row of the tables above is unchanged):
>
> | ROM | lowered from | ticks | divergences (field-ticks) | first |
> |---|---|---|---|---|
> | `r19_freeze` | Errata 6 | 20 | **0** | — |
> | `r19_freeze_e5` | Errata 5 | 20 | 18 | tick 7, `gy` 1 against 0 (the yield a tick late); `gw` from 8; `gp` from 7 for 14 ticks, since the ROM's `wait press b` misses B at 6 and waits for B at 14 |
>
> The oracle's "tick 7" is the interpreter's tick 6, as before.
>
> **Costs, measured** (`python3 -B -I spikes/s2/r19_cost.py WORKDIR`; exit 0, "0 spans differ from their counts", 16 spans). The five new spans are on `rom/r19_freeze` at tick 5 unless noted: the raise and note after a yield **50**, after a `wait 2` **45**; the test at the statement into the second walk **9** run (tick 4) and **10** taken; the guard's skip path with three raises taken back **187**. The script's new spans were added after the code and were green on their first run, so they show agreement, not a caught mutation.
>
> **The platformer.** S7's `spikes/s7/rom/plat/main.asm` is re-lowered from the current table (leaf `HwXQiq`). Phase 3 gets the test at the statement after the scene's trail, and a second walk that carries the actors under a guard. Phase 4 is skipped while the site's bit is set, takes F1's slot tests and puts K8's freeze test before the Hero's `on hit`. The scene has no `emit`, so the raise list does not apply. `python3 -B -I spikes/s2/plat_oracle.py WORKDIR` now gives **0 / 0 / 0** against S7's own ROM (it was 6 / 36 / 12 at the base). It shows lag frames 1, 3 and 1, one per win, in the `goto Level` tick, where the actors now run their turn after the body ends. A scene change's tick is exempt from the tick budget. The four calibration mutants still diverge (plat-run 584, 322, 169, 600; plat-exit 214, 0, 9,701, 0; plat-mash 111, 0, 7,973, 0, for anim, coyote, hitbox and oneway). `plat_relower.py` is retired, since its replacements no longer apply. S7's cost figures are in the [S7 finding](2026-11-07-spike-s7-kernels.md)'s update.
>
> **Not re-lowered.** S7's Sokoban (`include/soko.inc`) still lowers its `suspend others` from Errata 3's rows. No oracle compares it, and its suspended ticks are a win screen. S1's Pong ROM still lowers `Ball.alive` by Errata 5's K6, at the same cost. The Pong traces are unchanged, so nothing in its scripts reads a ball killed in the same tick.

## Errata 7 against the interpreter (2026-11-09)

> Agent `e7`, job leaf `mk5GSM`. gbcli, RGBDS and Python as in Errata 6's section.
>
> **The defects.** The independent review of 27f487b found them, with probes kept outside the tree (`rev-e6-probe.py`, `rev-e6-probe2.py`). (1) In a pooled kind holding a `suspend others` site, the second walk visits the site's script in every slot behind the CW_SUSP owner test, which skips every slot but the issuer's while the site's bit is set (`jr nz, .skip`). Errata 6 made the guards take a frozen record's raise back, but not this test. So a slot that an `emit` entered and raised ahead of the walk, frozen in that tick by another slot's suspension, kept the raise, and its wait ended a tick late. (2) Since Errata 5, K8's freeze test left out the bits of the entered handler's own script. In a pooled kind, that let the emit's later entry into the same script on another slot go ahead after an earlier slot had reached `suspend others`. Rulings ▸ Nineteenth round 2 says an `emit` does not enter a frozen owner's handler, and 04 §5 makes `suspend others` freeze every owner but the issuing script's, so that slot is frozen. The interpreter does not enter it, and the interpreter is right. On a one-slot owner, the excluded bit can be set only while the handler is mid-body, when K8's idle test refuses the entry anyway, so the exclusion never did anything there. (3) The raise list had no stated bound. `wRaisedN` and its entries share one page, so it held 127 entries, and RAISE_NOTE's `add a` wraps at 128. Its take-back searched the list once per record, which is quadratic: a 24-slot pool raised and then frozen in one tick costs about 4,200 M to take back.
>
> **The interpreter.** `programs.R19_OWNER` and `R19_SELF` (scripts `r19-owner`, `r19-self`) are one pool of two W, whose `on go` either suspends others for 3 ticks (the leader) or yields. The scene's `on press a { emit go }` enters both slots ahead of the walk, at 5 and again at 14, by which time the leader has turned itself into a follower. In r19-owner the follower is in slot 0. It is frozen from 5 through 8, being before the issuer in the walk, and the leader's body ends at 8. So the yield's first unfrozen turn is 9, where `gy` counts. At 14 both slots yield, and `gy` reaches 3 at 15. In r19-self the leader is in slot 0. It suspends at its entry, so the emit's entry into slot 1 is into a frozen owner and is not made, and `gy` stays 0 until 15, when it reaches 2. `interp.py` gives exactly these ticks, unchanged. `test_interp_r19.py` gains two tests that encode them (16 tests now). They are **guard tests, not red/green**: they were green on their first run because the interpreter was already right, and the pattern table was the side that differed.
>
> **The mechanism, and why.** A per-tick fact, "this record was raised this tick", must reach whichever path skips the record's turn, and it must be cleared before a later tick reads it. The options weighed were these. Keep the list but index it: the skip path still needs O(1) membership, so it needs a per-record datum anyway. Store a tick stamp in the record: it aliases after 256 (or 65,536) ticks, and a record frozen that long would be wrongly taken down, which is unsound. Let CW_T consume a mark: that costs about 7 M on every turn of every raisable record, every tick (168 M a tick for a 24-slot pool), even in a scene that never suspends. Clear the marks statically after each tick with a raise: that costs 4 M per raisable record, linear in the records that could be raised, not in those that were. **Chosen:** a 2-byte link before each raisable record, chained from a head word (`wRaisedH`, idle $FFFF). A raise pushes the record (RAISE_MARK, 23 M). Because the end of the chain has the high byte $FF, a marked link's high byte is never 0, so a skip path tests one byte at the record (RAISE_TAKE, 11 M, or 19 taken back). RAISE_UNMARK walks the chain after phase 3 (8 M empty, 28 + 17 per link). No bound is needed, since each record holds its own link. RAM is 2 bytes per raisable record plus 2, about what Errata 6's list held. For each raise that a suspension then freezes, the cost is about 57 M (mark 23, take 17 at a static address, unmark 17), so the reviewer's 24-slot case costs about 1,410 M where Errata 6 cost about 4,660 (24 notes, the search, the clear). That is linear, but still close to phase 3's 1,500 M in that one tick, and `ldh budget` reports it like any other cost. In a scene with a suspend site and a raise, a tick with no raise pays 8 M for RAISE_UNMARK's test, where Errata 6 paid 5 for RAISE_CLEAR. A skip path pays 8 M when the chain is empty, as before. Unmarking after phase 3, not at its top, means phase 5's frees and a `goto`'s union clear never meet a marked link.
>
> > **Corrected (2026-11-09, Update 9).** "Still close to phase 3's 1,500 M in that one tick" understated the tick. The 1,410 M is the mechanism's own cost. The same tick's 24 entries cost at least 24 × (20 + 9 + 8 + 31) = 1,632 M by the table's figures (K8's per-handler 20, the slot test 9, the freeze test 8, the raise after a yield 31), whatever the mechanism. So that tick's phase 3 is about 1,632 + 1,410 ≈ 3,040 M, twice the 1,500, not close to it. The 1,500 is S1's criterion for the walk's own overhead at 64 trails ([S1 finding](2026-11-07-spike-s1-lowering.md) ▸ Criteria), not a limit the toolchain enforces. By 06 ▸ Budgets, no cycle figure is an error. `ldh budget` charges such a tick in the emitting block's static upper bound, from these rows, and reports each scene's bound against 100% of the frame (17,556 M) with a 60% headroom line; `ldh measure` reports a measured tick over the frame as W-TICK-OVERRAN. About 3,040 M is 17% of the frame, so this tick warns about nothing on its own. It costs headroom, and the report shows how much.
>
> **The ROMs.** `include/r19.inc` lowers r19-owner as PROG 10 (Errata 7) and 11 (Errata 6: the owner test skips with no take-back, and there is no freeze test, since the only site is in the entered script), and r19-self as PROG 12 and 13 from the same code. PROG 8 (`rom/r19_freeze`) is re-lowered from Errata 7: each record has its link, the guard's skip path takes back with RAISE_TAKE_A, and RAISE_UNMARK follows phase 3. PROG 9 keeps the same layout, with its links unused, so `layout/r19-freeze.json`'s trail addresses moved to +18, +24 and +30 for both. `spikes/s1/include/cw.inc` gains EMIT_RAISE_M, RAISE_MARK, RAISE_TAKE_TEST, RAISE_TAKE, RAISE_TAKE_A, RAISE_UNMARK and RAISE_UNMARK_ROUTINE. Errata 6's macros stay for the calibrations, and no existing macro's code changed.
>
> **Figures** (`python3 -B -I spikes/s2/run_all.py WORKDIR`, exit 0, "run_all: 0 unexpected results"; every earlier row is unchanged):
>
> | ROM | lowered from | ticks | divergences (field-ticks) | first |
> |---|---|---|---|---|
> | `r19_freeze` | Errata 7 (was Errata 6) | 20 | **0** | — |
> | `r19_owner` | Errata 7 | 20 | **0** | — |
> | `r19_owner_e6` | Errata 6 | 20 | 1 | tick 10, `gy` 1 against 0: the follower's yield a tick late |
> | `r19_self` | Errata 7 | 20 | **0** | — |
> | `r19_self_e6` | Errata 6 | 20 | 11 | tick 10, `gy` 0 against 1: slot 1 entered after slot 0 suspended, its yield counted at 9, and `gy` one high from then on |
>
> The oracle's "tick 10" is the interpreter's tick 9, as before.
>
> **Costs, measured** (`python3 -B -I spikes/s2/r19_cost.py WORKDIR`; exit 0, "0 spans differ from their counts", 23 spans). On `rom/r19_freeze`, at tick 5 unless noted: the raise and mark after a yield **54** and after a `wait 2` **49**; the guard's skip path with three raises taken back **61** (Errata 6's search: 187); RAISE_UNMARK **8** empty (tick 4) and **79** at three links. On `rom/r19_owner`: the owner test for another slot **17** (tick 6); its skip path **26** with one raise taken back (tick 5) and **8** with the chain empty (tick 6); RAISE_UNMARK **62** at two links. On `rom/r19_self`: the owner test for the issuer **21** (tick 6). The owner test's own-bit-clear path (9) stays a count, since the shared kind walk gives no label that only that path reaches first. Errata 6's three list spans (50, 45, 187) are retired with the list. The spans were added after the code and were green on their first run, so they show agreement, not a caught mutation.
>
> **The platformer.** S7's phase-4 freeze test (Errata 6) is dropped. It could never fire, since no `on hit` in the scene reaches a site and the pass returns at its top while a bit is set. §10 lets the compiler leave it out. `python3 -B -I spikes/s2/plat_oracle.py WORKDIR` still gives **0 / 0 / 0**, and the four calibrations diverge exactly as before. `python3 -B -I spikes/s7/s7.py all WORKDIR` shows the 8 M gone from an overlapping pair. The figures are in the [S7 finding](2026-11-07-spike-s7-kernels.md)'s Update 2 correction.
>
> **For the fixtures.** The integrator should add r19-owner and r19-self (20 ticks each, scripts of the same name, ROMs `rom/r19_owner` and `rom/r19_self`) to `scripts/freeze_fixtures.py`. r19-freeze's trace is unchanged (the interpreter did not change), but its ROM's layout did.

## Errata 8 against the interpreter (2026-11-09)

> Agent `e8`, job leaf `QwUJY0`. gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798), RGBDS 1.0.4, Python 3.14.7, as above.
>
> **The gap.** The independent review of ad5cc02 found that Errata 7 states the raise marks per scene ("in a scene with a suspend site") while a kind's code is shared by every scene it lives in (patterns.md §9: one walk per kind, in ROM0). §9 put `wSuspend`, the activation counts and `wSuspOwner` "in the scene union", and §8 put `wRaisedH` "in the scene record". Kind code addresses all four absolutely, so nothing fixed where it found them in each scene. Every S2 ROM had one scene, so nothing had tested it. The review assumed that K8's dispatch is the emitting kind's code, so a kind living in scene A (with a site) and scene B (without one) would carry A's mark into B. There it would write `wRaisedH` over B's own data, and B runs no RAISE_UNMARK. The table had not placed the dispatch. It cannot be one copy, though: its entries name the scene's own handlers, and its owners at their addresses in the scene's arm of the union, which differ between scenes.
>
> **The rule** (patterns.md Errata 8). The four words are program-fixed, one address each outside the union. The scene change zeroes `wSuspend` and the counts with the union clear and leaves the other two alone: `wSuspOwner` is read only while its bit is set, and `wRaisedH` is $FFFF whenever phase 5 runs.
>
> > **Corrected (2026-11-09, Update 10).** Two statements here were wrong. "`wRaisedH` is $FFFF whenever phase 5 runs" did not hold under Errata 8: an `emit` in phase 4 went through the scene's one dispatch, which raised and marked after RAISE_UNMARK, so the chain stayed marked through phase 5. "With the union clear" disagreed with patterns.md §9, which put the words beside the `var`s, and with the ROM, which zeroes `wSuspend` by its own store. Both are fixed in patterns.md Errata 9 ([below](#errata-9-against-the-interpreter-2026-11-09)). K8's dispatch is per scene. A kind's code reaches the current scene's dispatch through a 3-byte WRAM vector per event (`jp e_dispatch_<scene>`), whose target the scene change writes. So each scene's dispatch carries its own scene's freeze tests and marks, and RAISE_UNMARK runs wherever a dispatch can mark, as Errata 7's §10 said. A kind's record that some scene can mark has its link in every scene the kind lives in, since a kind has one layout. The link stays 0 where nothing marks it. The options weighed, with their cycle and byte counts, are in Errata 8's note. In short: the review's own option (marks in shared kind code, RAISE_UNMARK in every scene that can mark) costs a scene like B 8 M a tick plus 23 per mark and 8 per freeze test, none of which it needs, and it still needs the per-scene dispatch. Specializing kind code per scene saves the vector's 4 M at a ROM0 copy of every handler and walk per class of scene.
>
> **The interpreter.** `programs.R19_SCENES` (script `r19-scenes`, 22 ticks): K's `on press a { emit go }` enters J's `on go { yield; gy += 1 }`, which lies ahead. L, in scene A only, has `on press a { suspend others { yield } }`. A has `on press select { goto B }`. B has fields `x = 6` and `y = 0`, `every frame { by = y }` and `on press start { goto A }`. A at 3, in A: J is entered and raised, L then freezes it at its turn, and its yield resumes at 4. Select at 6, so B from 7, with its actors live from 8. A at 10, in B: J's yield resumes at 11. Start at 13, so A from 14, with its actors live from 15. A at 17, as at 3: 18. `by` stays 0. `interp.py` gives exactly these ticks, unchanged. `test_interp_r19.py` gains a test that encodes them (17 tests now). Like Errata 7's, it is a **guard test, not red/green**: it was green on its first run, because the interpreter has no scene-dependent placement to get wrong.
>
> **The ROMs.** `include/r19_scenes.inc` lowers r19-scenes as PROG 1 (`rom/r19_scenes`, Errata 8) and PROG 2 (`rom/r19_scenes_e7`, the review's reading of Errata 7: K's code calls one dispatch carrying A's freeze test and mark, `wSuspend` and `wRaisedH` sit in A's scene record at +1 and +2, where B keeps `x` and `y`, and RAISE_UNMARK runs in A only). Each owner sits at the same address in both scenes' arms. That way one layout file serves, and PROG 2's shared dispatch enters the right slot, so the two ROMs differ only in the rule. The runtime is r19.inc's, copied, plus a reduced scene change (§10: kills, spawns, then the union cleared, the new scene's records and vector set, and its main's first block run, as the interpreter's `start_scene` does). `layout/r19-scenes.json` compares the vars, the scene and the three actors. B's fields are excluded, since the trace has them only in B's ticks; `by` carries `y` instead.
>
> > **Corrected (2026-11-09, Update 11).** "Its main's first block run, as the interpreter's `start_scene` does" was untrue. `start_scene` only makes the main's generator, and the main's first turn, in the new scene's first tick, runs the block (04 §3 ▸ Lifecycle: the new scene starts next tick); `r19.inc` does the same. The scene change here ran it in phase 5 (and start-up before tick 0). No case until r19-start had a first block whose timing showed in the trace. Since patterns.md Errata 10 the include starts each main at its first turn ([below](#errata-10-against-the-interpreter-2026-11-09)).
>
> **Figures** (`python3 -B -I spikes/s2/run_all.py WORKDIR`, exit 0, "run_all: 0 unexpected results"; every earlier row is unchanged):
>
> | ROM | lowered from | ticks | divergences (field-ticks) | first |
> |---|---|---|---|---|
> | `r19_scenes` | Errata 8 | 22 | **0** | — |
> | `r19_scenes_e7` | Errata 7, as the review read it | 22 | 11 | tick 12, `by` 0 against 49,214 ($C03E, J's link): in B the mark wrote B's `y` as the chain's head |
>
> The oracle's "tick 12" is the interpreter's tick 11, as before. The divergence holds to the end, since nothing in A rewrites `by`.
>
> **Costs, measured** (`python3 -B -I spikes/s2/r19_cost.py WORKDIR`; exit 0, "0 spans differ from their counts", 24 spans, every earlier span unchanged). The one new span, on `rom/r19_scenes` at tick 3: K8 reached from K's code through the vector, `KPressA.v..EmitGoA`, **10** (`call wEmitGo` 6, `jp EmitGoA` 4; a direct call is 6). It was added after the code and was green on its first run, so it shows agreement, not a caught mutation.
>
> **For the fixtures.** The integrator should add r19-scenes (22 ticks, script `r19-scenes`, ROM `rom/r19_scenes`) to `scripts/freeze_fixtures.py`. It is the first two-scene program. Its trace carries `scene_fields` only in B's ticks, and the layout excludes them.

## Errata 9 against the interpreter (2026-11-09)

> Agent `e9`, job leaf `10ykSB`. gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798), RGBDS 1.0.4, Python 3.14.7, as above.
>
> **The defect.** The independent review of ad74542 (rev-e8, probes kept outside the tree) found that K8 raise decides "whether the record is ahead" when the dispatch is compiled, from the emitter's kind, while Errata 8 made the dispatch one per scene and event, which every emitter of the event in the scene shares through the vector. Kinds on opposite sides of the entered record then share one choice. Its probe, r19-m, adds kind M, declared after J and living in scene B, with `on press b { emit go }`: J lies behind M, so the entry needs no raise, but B's dispatch raises for K's sake. Two more emitters break the same static rule. (1) An `emit` in an event handler's entry block runs inside the emit that entered it, at the enterer's turn, not where its own code would put it (found here). The rule as written made an `emit` from scene code "always" ahead of an actor, and the predecessors of Errata 8 had the same flaw, since this needs no vector. (2) An `emit` in an `on hit` entry block runs in phase 4, which the rule called "never" ahead, but it calls the scene's one dispatch, which raises and marks (the review's suspicion, confirmed). The mark comes after RAISE_UNMARK, so `wRaisedH` stays set through phase 5.
>
> **The interpreter.** Each case is `programs.R19_SCENES` with one thing added (built by `_r19_scenes_with`). r19-m (18 ticks): Select at 3, so B from 4, its actors live from 5; B at 7, and J's yield resumes at 8; A at 11 (K, ahead), at 12. r19-nest (18): M emits `ping` instead, and scene B's `on ping { emit go }` makes the entry, at the same ticks as r19-m. r19-hit (20): scene A's `on press b { arm = 1 }` and kind H's `on hit J when arm == 1 { arm = 0; emit go }`; every actor is 8×8 at (0, 0), so H overlaps J in every phase 4. B at 3: J's yield resumes at 4. B and Select at 8: H enters J in phase 4 of the tick whose phase 5 goes to B. Start at 11: A from 12. A at 15: K enters J, L freezes it, and the yield resumes at 16. r19-vec (22, r19-scenes' keys): scene B's `on go { y += 1 }`, so `by` is 1 from 11. r19-sw (22, on r19-scenes itself): A and Select at 3, so the `goto` lands while L's bit is set; Start at 8; A at 12, and the yield resumes at 13. `interp.py` gives these ticks, unchanged. `test_interp_r19.py` gains five tests that encode them (22 tests now). Like Errata 7's and 8's, they are **guard tests, not red/green**. They were green on their first run, because the interpreter counts an entered wait from the entering tick wherever the `emit` runs; the table was the side in error.
>
> **The rule** (patterns.md Errata 9). A record is ahead when its turn is still to come in this tick's walk at the entry, measured from the trail whose turn is running, or from phase 4, after every turn. That place is one program-fixed byte, `wEmitPos`: trails are numbered in walk order, and phase 4 is $FF. A block that runs at its own turn, and an `on hit` entry block, stores its number before its first `emit` (6 M); an event handler's entry block stores nothing and inherits. A raise whose emitters (directly, by the vector, by nesting, or from phase 4) all lie on one side of the record stays static. Any other compares `wEmitPos` with the record's number after the entry (8 M when it raises, 9 when not), and the store is left out where no compare reads it.
>
> **Why the position, and not a vector per emitter class.** The review offered both. A vector per (event, emitter class), each class's dispatch with fixed raises, costs no cycles per emit, 3 bytes of WRAM per extra vector, and a dispatch per (scene, event, class) in ROM. But it needs the class where the `emit`'s code is, and an event handler's entry block, or a proc, runs for emitters of several classes. It would need a copy of that code per class. Without the copies it lowers r19-nest exactly as `rom/r19_nest_e8` does, which diverges. The position is right for nesting and phase 4 by construction, costs 1 byte of WRAM, and costs cycles only where emitters disagree: about 14 M an emit at one compared raise. A program whose emitters agree pays nothing. `rom/r19_scenes` and `rom/r19_scenes_e7`, built from the new include, are byte-identical to Errata 8's (SHA-256 prefixes `6574b4c0e8ff37bd` and `025b8868ee0063e4`, each built from both includes).
>
> **The ROMs.** `include/r19_scenes.inc` now lowers eleven ROMs, one per PROG (its header lists them): the two of Errata 8; `r19_scenes_noclr` (no clear of `wSuspend` at the scene change); `r19_vec` and `r19_vec_stale` (B's vector never written, so B runs A's dispatch); and `r19_m`, `r19_nest` and `r19_hit` from Errata 9, each with an Errata 8 twin (`_e8`). An Errata 8 twin differs from its Errata 9 ROM only in the position store and compare. For r19-sw and r19-vec, Errata 8's lowering is Errata 9's: every emitter of `go` lies ahead of J, so there is no compare. Their failure classes are shown on the ROM without the piece each case tests instead. r19-hit's phase 4 is the runtime's (§10), reduced to the one pair with an `on hit`. It keeps F1's slot tests before each side and leaves out the AABB test, since nothing moves and every pair overlaps; the positions are compared every tick, so any motion would show. Start-up writes the vector's `jp` opcode, and the include asserts at link time that `wRaisedH` does not cross a page. `layout/r19-vec.json`, `r19-m.json`, `r19-nest.json` and `r19-hit.json` are r19-scenes' with M or H (and `vars.arm`) added.
>
> **Figures** (`python3 -B -I spikes/s2/run_all.py WORKDIR`, exit 0, "run_all: 0 unexpected results"; every earlier row is unchanged):
>
> | ROM | program, script | lowered from | ticks | divergences (field-ticks) | first |
> |---|---|---|---|---|---|
> | `r19_scenes` | r19-scenes, r19-sw | Errata 9 (= Errata 8) | 22 | **0** | — |
> | `r19_scenes_noclr` | r19-scenes, r19-sw | Errata 9 without the clear | 22 | 9 | tick 14, `gy` 1 against 0: L's bit, carried into A, froze K at 12, so K never emitted |
> | `r19_vec` | r19-vec | Errata 9 (= Errata 8) | 22 | **0** | — |
> | `r19_vec_stale` | r19-vec | B's vector never written | 22 | 11 | tick 12, `by` 0 against 1: B ran A's dispatch, which has no `on go` of B's |
> | `r19_m` | r19-m | Errata 9 | 18 | **0** | — |
> | `r19_m_e8` | r19-m | Errata 8 | 18 | 1 | tick 9, `gy` 0 against 1: M's entry raised, the yield a tick late |
> | `r19_nest` | r19-nest | Errata 9 | 18 | **0** | — |
> | `r19_nest_e8` | r19-nest | Errata 8 | 18 | 1 | tick 9, `gy` 0 against 1: the scene's inner emit raised J |
> | `r19_hit` | r19-hit | Errata 9 | 20 | **0** | — |
> | `r19_hit_e8` | r19-hit | Errata 8 | 20 | 1 | tick 5, `gy` 0 against 1: phase 4's entry raised |
>
> > **Corrected (2026-11-09, Update 11).** These ROMs ran a scene's main's first block inside the scene change, against 04, until patterns.md Errata 10. Re-lowered to start each main at its first turn, every case here still agrees with 0 divergences and every calibration still diverges; `r19_scenes_noclr` now diverges by 48 field-ticks, not 9 (first at tick 10, K not live: L's bit, carried into A, now also freezes A's main, which no longer spawns K, L and J before the walk). `r19_scenes` and `r19_scenes_e7` are no longer byte-identical to Errata 8's builds, which ran the block early too.
>
> The oracle's "tick N" is the interpreter's tick N − 1, as before. r19-scenes on `r19_scenes` (0) and `r19_scenes_e7` (11) are unchanged. The scene change in `r19_hit_e8` does not diverge in the trace, so it was read directly (gbcli `batch` reads of `wRaisedH`, `wScene` and `wGy` at each tick boundary of r19-hit, as `oracle.py` drives it). On `r19_hit_e8`, `wRaisedH` is $C03E, J's link, after ticks 3 and 8, so phase 5 ran with the chain marked. After tick 8, whose phase 5 went to B, it stayed $C03E through B (ticks 9–11) and into A. At tick 12, A's RAISE_UNMARK set it back to $FFFF. By RaiseUnmark's code, that walk read J's link, which the union clear had zeroed, went on to $0000, wrote 0 to $0000 and $0001, and stopped because the ROM's padding there reads $FF $FF (read the same way). On a cartridge with a mapper, those two writes reach its RAM-enable register [I]. On `r19_hit`, `wRaisedH`'s high byte is $FF at every tick boundary.
>
> **Costs, measured** (`python3 -B -I spikes/s2/r19_cost.py WORKDIR`; exit 0, "0 spans differ from their counts", 28 spans, every earlier span unchanged). r19_cost.py's fourth tuple field, unused until now, is a span's own head of key presses. On `rom/r19_m`, in B: K's store of its position, `KPressA..KPressA.v`, **6** (tick 11); the compare raising, `EmitGoB.c..ce`, **8** (tick 11, K); the compare not raising, `..s`, **9** (tick 7, M). On `rom/r19_hit` at tick 3: the compare not raising in phase 4, **9**. The spans were added after the code and were green on their first run, so they show agreement, not a caught mutation. The calibrations above are the mutations: each `_e8` ROM drops the store and the compare, `r19_scenes_noclr` the clear, and `r19_vec_stale` the vector's write.
>
> **Fixtures.** `scripts/freeze_fixtures.py` freezes r19-sw (on r19-scenes, ROM `rom/r19_scenes`), r19-vec, r19-m, r19-nest and r19-hit (ROMs `rom/r19_vec`, `r19_m`, `r19_nest`, `r19_hit`). The diff of `fixtures/` only adds: five trace directories, and their entries and the new byte total in `MANIFEST.json`.

## Errata 10 against the interpreter (2026-11-09)

> Agent `e9`, job leaf `10ykSB`. gbcli, RGBDS and Python as in Errata 9's section.
>
> **The defect.** The independent review of 2d6cf0d (rev-e8, probes kept outside the tree) built rv-start: r19-scenes with scene B's `on press b { emit go }` and `on go { yield; gy += 1 }`, and B's main `spawn K; spawn J; emit go; loop { yield }`. With K emitting in A at 1 and Select at 3, the ROM, which ran B's main's first block inside the scene change, found `wEmitPos` still holding K's place, judged the scene's `on go` behind, left its entry unraised, and resumed its yield a tick early (ROM `gy` 2 at oracle tick 5, interpreter 1). The review proposed storing 0, "before every turn", at the scene change and at start-up. That patch agrees, but the block's place was the ROM's error. 04 §3 ▸ Lifecycle starts the new scene's scripts in its first tick; the interpreter's `start_scene` only makes the main's generator, which the main's first turn steps; and `r19.inc` sets the main's resume to its entry at start-up. `include/r19_scenes.inc` alone ran the block early, from Errata 8, under a comment that misstated the interpreter. Run at its turn, the block stores the main's own place like any other block, which lies behind the scene's `on go`, so no raise is needed and the yield resumes in the tick after B's first.
>
> **The rule** (patterns.md Errata 10). The scene change, and start-up for the first scene, sets the main's R record's resume to its entry and runs nothing of it. `wEmitPos` then needs no reset, as Errata 9 said, since a `finally` may not `emit` (D-FINALLY-EFFECT) and every other block runs at a turn, in phase 4, or nested in an emit. Storing 0 instead would keep the early run's other effects a tick ahead of the interpreter, for example a `var` written in a main's first block [I: no S2 case writes one]. The review's second finding, the pooled compare's order where phase 4 reaches an entry of a pooled kind, is a text fix, not probed, since no S2 ROM has a pooled kind with an `on hit` [I].
>
> **The interpreter.** `programs.R19_START` is the review's rv-start, renamed. Scripts r19-start (Select at 3; B at 8; A at 12) and r19-start2 (A at 1; Select at 3; B at 8), 18 ticks each. B's main's first block runs at 4, its `emit go` enters the scene's `on go`, and the yield resumes at 5. `test_interp_r19.py` gains one guard test (23 tests now), green on its first run, like Errata 9's.
>
> **The ROMs.** Every ROM of `include/r19_scenes.inc` now starts a scene's main at its first turn. PROG 12 (`rom/r19_start`) lowers r19-start so. PROG 13 (`rom/r19_start_e9`) keeps the early run with nothing stored, the calibration, and PROG 14 (`rom/r19_start_zero`) the early run with the review's 0. Scene B's `on go` is a T record at +6 of its arm. Its raise sits behind the position compare (the scene's `on press b` is ahead of it, K behind, the main behind), while J's raise stays static. The positions were renumbered so that the kinds' numbers lie above every scene's: K 8, J 10, M 11. `layout/r19-start.json` is r19-scenes'.
>
> **Figures** (`python3 -B -I spikes/s2/run_all.py WORKDIR`, exit 0, "run_all: 0 unexpected results"; every earlier row agrees or diverges as before, `r19_scenes_noclr` now by 48, corrected above):
>
> | ROM | script | lowered from | ticks | divergences (field-ticks) | first |
> |---|---|---|---|---|---|
> | `r19_start` | r19-start | Errata 10 | 18 | **0** | — |
> | `r19_start` | r19-start2 | Errata 10 | 18 | **0** | — |
> | `r19_start_e9` | r19-start2 | the early run, nothing stored | 18 | 1 | tick 5, `gy` 2 against 1: K's stale place, the entry unraised |
> | `r19_start_zero` | r19-start2 | the early run, 0 stored (the review's patch) | 18 | 0 | — |
>
> `r19_start_e9` agrees on r19-start (0), where no emit comes before the scene change and Start's clear left `wEmitPos` 0.
>
> **Costs.** `python3 -B -I spikes/s2/r19_cost.py WORKDIR`: exit 0, 28 spans, all unchanged. Moving the first block costs no cycles: the scene change writes the main's 2-byte resume in place of jumping to it.
>
> **Fixtures.** `scripts/freeze_fixtures.py` freezes r19-start and r19-start2 (ROM `rom/r19_start`). The diff of `fixtures/` only adds. The earlier traces are unchanged, since the interpreter did not change.
