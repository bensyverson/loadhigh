# Pass design: provocations from the IR Workbench

Ben asked, after the note-start work (leaf `nWdjSb`) ran out of easy wins, whether the compiler optimizes yet, and wanted the design of the passes thought through before more of that work is done. He pointed at a friend's research on compiler design as a concrete source of ideas: the repo [wesen/2026-11-24--compiler-workbench](https://github.com/wesen/2026-11-24--compiler-workbench) and its [project report](https://parc.yolo.scapegoat.dev/note/projects/2026/11/24/project-report-ir-workbench-a-compiler-defined-on-its-own-ir-framework-typed-to-rv32-on-v6-with-the-prototype-s-numbers-reproduced-a-technical-deep-dive). Two Opus readers took one each (repo at its 2026-11-25 head, read and not run; the report read in full). This note records what they found and what LoadHigh might take. Nothing here is a ruling. The design of the passes is still Ben's call.

## Where LoadHigh's optimization lives today

1. **In lowering** (`ldh-lower`): choices made while translating, such as a constant `*` as shifts and adds (`arith.rs ▸ scale`), a scaled index (`indexed.rs ▸ scaled`), a record argument by address (`calls.rs ▸ argument_parts`) and `px * 32.0` as a shift (`fixed_mul.rs`).
2. **LIR passes** (`crates/ldh-opt`, design 06 ▸ Optimization passes over LIR): absolute, inline (16 ops or fewer), specialize, fold and forward. They are target-neutral, run in a fixed order and can each be switched off (`--passes`). `live.rs` already runs liveness backward across a routine's blocks to a fixpoint. Forward's carrying of copies works within one block.
3. **Text rewrites over the emitted asm** (`ldh-gb`): `peep.rs` (a store then a reload, a jump to the next line) and `track.rs` (value numbering of registers along a straight line, forgetting everything at each label, call, restart and unmodeled instruction; rewrites matched by exact strings; `track/ind.rs`, added by nWdjSb, is one more pattern).

   > 2026-11-27 (leaf Im7MIu): track.rs now starts a label whose every way in is visible from what those ways agree on, and still forgets at the others (▸ the experiment's result, below).

The wins left on the music app's note-start tick (project/2026-11-26-music-tick-cost.md ▸ Leaf nWdjSb) are spread over 20 to 40 pointer-field accesses a routine. The pointer is reloaded after every `if` because nothing carries what a register holds across a join. Leaf `0NnAAF` (a button condition forwarded across blocks in std.platformer) is the same gap in LIR.

## What the workbench is

It is a TypeScript compiler from "Typed" (a typed subset of JavaScript for the PicoCalc handheld) to RV32, built on a generic framework, IR Workbench v6. In the framework every IR, pass, check and pipeline is data the framework can inspect. It is about 35k lines with 95 commits over 2026-11-24 and 25, mostly written by agents. Its milestone is fidelity: it reproduces the earlier prototype's published numbers exactly. It is not code quality. Blend under O2 is 451 instructions against the reference compiler's 383. It has no cost model, and its RV32 backend has no optimization passes, only hand-written selection, linear-scan allocation and encoding. Treat its measurements as a prototype's.

## Ideas, and what they would be here

| Idea in the workbench | LoadHigh form | When |
|---|---|---|
| A pass declares `needs`, `writes` and `preserves`, and `applyPass` diffs before and after, refusing an undeclared write and checking each preservation claim. This caught three passes in the prototype falsely claiming to keep loop facts, hidden by a fixed order. | In tests, after each ldh-opt pass, each routine's effectful ops (calls, emits, queue writes, spawns, random draws, stores to state) are unchanged and in order, allowing for inlining's expansion. ldh-opt's head comment states this invariant only in prose. | Now: the guardrail before any cross-block forwarding |
| A generic dataflow solver: a lattice, a direction, a transfer, a per-edge transfer (branch refinement) and widening, over any IR that exposes control edges. Facts are kept per block and replayed within it. | Combine `track.rs`'s facts where branches meet instead of forgetting them. At a label whose every predecessor is a visible forward `jr`/`jp` in the section, or a fallthrough, start from what every predecessor agrees on. A label reached by a back edge, a call, a table or `jp hl` still forgets, so no fixpoint is needed yet. A flat lattice needs no widening. | Now: the experiment |
| Machine code is a typed `MInsn[]` with fields and use/def sets. | Give `flow.rs`'s `Line::Insn` typed operands (8- and 16-bit registers, memory), so `peep` and `track` stop matching exact strings. Add a test that parses and re-prints every example's emitted asm unchanged. This is step zero of a typed SM83 instruction list, and it rewrites no emission. | Soon, mechanical |
| One solver for every analysis. | Generalize `live.rs` into a solver taking the lattice and direction. It runs over LIR now and over a typed backend list later, which defers the question of whether register facts live in LIR or the backend. | Medium |
| Strategies (`attempt`, `chooseBest`, `repeatUntilStable`) and a search over orderings. Their largest gain was one extra `subst` at the end (11 of 12 winning projects: "O2+"). | Let `--passes` take a sequence with repeats (Forward and Fold again at the end), and measure the worst ticks. As a pre-release test, run passes in other orders through the oracle to expose assumptions that depend on order. | Cheap; later as a test |
| `covers` on each machine instruction composes back to source lines. | Tag each emitted SM83 instruction with its LIR op, so `ldh budget` prices each source line. It comes almost free with typed operands. | Later |
| Exact checking and a window superoptimizer (their open items), hard at 32 bits. | With 8-bit operands, a 2- or 3-instruction SM83 window can be checked over every register and flag state, so peephole rules could be proved once and kept as data. | Later |
| No cost model; unrolling proposed only as a candidate under a byte budget. | SM83 cycles are fixed per instruction, so a static model (cycles, bytes) per block is close to the truth. It would replace inline's 16-op threshold and decide unrolling of small constant loops, now hand-done in music.ldh's `run`, under a bank's byte budget. | Later |
| The evaluator checked against the image (two contracts tell you which half is wrong). | A LIR interpreter as a second oracle between ldh-interp and the ROM. It is expensive, since LIR includes waits and the queue. | Later, big |

## What does not transfer

- **Content-hashed frozen revisions and the entity projection.** A pass that changed nothing cost them 18 s, and the full corpus check 84 s, against our 30 s warm-suite rule.
- **Sampled differential checks per function with generated inputs.** Our meaning is whole-program traces tick by tick, driven by buttons. Our tests are the cases. Their own record shows random inputs missed NaN until edge values were added.
- **Linear-scan allocation over uniform registers.** It suits RV32's 31 registers. The SM83's few registers have fixed roles (A, HL, the flags), so selection matters more than allocation.
- **Instruction count as the metric.** Ours is M-cycles.
- **The 13-node strategy IR and the async replay.**

## The experiment

Measure before building. In `track.rs`, for each label in the music app's routines, count whether every predecessor is visible (a forward jump in the section or a fallthrough), and how many register and byte facts survive the intersection. If the pointer pair survives at the hot joins, put the meet behind a switch and compare the note-start tick (`scripts/music_song.py`, `scripts/rom_ticks.py`) and coin8 (`scripts/r7_figures.py`) with it on and off, with every ROM still agreeing. If the branch bodies overwrite HL anyway, that is evidence the need is allocation in a typed backend list, not facts held across blocks in LIR. The effects-order check lands first or with it.

Leaves (under Stage 5, `nTMObh`): `xW7pC2`, the effects-order check, and `Im7MIu`, the label-meet experiment, blocked by it. `nWdjSb` (note starts) and `0NnAAF` (a button condition across blocks) are the measured cases it would serve.

## 2026-11-27: the experiment's result (leaf Im7MIu)

The pointer fact survives at the hot joins, so the meet was built (`crates/ldh-gb/src/track/meet.rs`). It is on by default (`track.rs ▸ MEET`). It is a small win and changes no lag: about 1.5% off the note-start tick's mean and 600 M off its worst. What is left is the two-pointer copies and the wide pointees, not forgetting at labels.

**What the meet does.** A label starts from what all its predecessors agree on when every way in is visible. A way in is visible if it is the line before (an instruction that may fall through) or a `jr`/`jp`, conditional or not, from an earlier line of the same section. Otherwise the label forgets, as before. That covers a label named anywhere else in the program's text (a call, a `dw`, a `LOW`/`HIGH` resume address, another section's jump, the runtime, a trampoline: the tracker now runs after all the text is emitted, `lib.rs ▸ emit_from`, so it sees every name). It also covers a label a later line jumps to, a local (`.x`) or exported (`x::`) label, and a label an `@`-relative jump may land on (`@+n` within the next n instructions, `@-n` within the n before). A register, byte or `HL` pointer fact is kept only if every predecessor holds it with the same value number. Facts relate registers, bytes and the pointer to constants or to each other within one state, so this is sound whatever a number stood for on each path. New numbers are minted past every number the section has used. The cost is precision: a byte each path loaded alike after the branch has a different number on each path, so it is lost. In practice the meet keeps constants, D and E, and what was known before the branch, as the brief foresaw.

**Counts**, from `cargo run -q -p ldh --example track_census -- DIR off|on [SECTION...]` on `python3 -I scripts/music_song.py DIR 4 8 4 2` (the census is a thread-local mode of the tracker, `ldh_gb::track_census`, not shipped behavior). Of the 2,512 labels in the music app's script and routine sections:

| | labels |
|---|---|
| named elsewhere (entries, call targets, resume addresses) | 340 |
| reached by a later jump, not named | 501: 199 on a loop, 302 only from the block order |
| within an `@`-jump's reach | 14 |
| dead (no way in) | 464 |
| every way in visible | 1,664: 1,199 with one predecessor, 465 with two or more |

At the 465 joins of two or more, with the meet off (each predecessor starting from nothing at its own label), 431 of 3,255 register slots agree (7 constants) and 117 bytes. With the meet on (what a label starts from carries into the next), 1,818 agree (116 constants) and 1,285 bytes. The pointer prologue's `HL` (track/ind.rs `At`) is held by every predecessor at 168 visible labels with the meet off and survives at 164. With it on, 356 and 351.

`rarg` prologues left in the code (`ld hl, PTR` / `ld a, [hl+]` / `ld h, [hl]`), off then on: 2,315 then 2,268 in the whole program. By routine: std.sequencer's `begin` 31 then 24, `settle` 19 then 12, `sing` 30 then 22, `tone` 4 then 2, `strike` 30 then 29, `perform` 8 then 8, the app's `run` 0 then 0. `perform`'s joins have no pointer fact to carry. `run` is unrolled to constants. `strike` is mostly copies through two pointers and pointees that may cross a page with steps over three. The tracker drops `HL` there at `inc hl` outside a prologue, and the meet cannot help.

**Measured** (meet off is the same tree with `MEET = false`, a binary built from each). The composed songs used `ldh build DIR --out OUT/music.gb`, then `python3 -I scripts/rom_ticks.py ticks OUT/music.gb` and `... steps OUT/music.gb vars.clock.at --count 100`, with drawing on. The meet-off figures are main's exactly, so moving the tracker after the data changed nothing by itself.

| | notes every 4/8/4/2, off | on | a note every step, off | on |
|---|---|---|---|---|
| mean, median, p90, worst (M) | 13,891, 13,723, 14,467, 22,571 | 13,691, 13,451, 14,263, 21,973 | 14,901, 13,941, 21,724, 22,604 | 14,660, 13,761, 21,126, 21,999 |
| over a frame | 10 of 290 | 10 of 290 | 35 of 265 | 35 of 265 |
| frames a step (mean of 100) | 8.000 | 8.000 | 8.760 | 8.760 |

R7 (`LDH_GBCLI=… python3 -I -B scripts/r7_figures.py WORKDIR`), gameplay worst then mean, off then on: coin8 10,471 then 10,438 (mean 6,453 then 6,433), run-jump 9,085 then 9,040, stand 7,535 then 7,506, ceiling 9,167 then 9,122, goto 8,459 then 8,432. The platformer's `ldh measure --passes none` display-off tick fell from 17,425 to 17,363 and tick 1 from 12,978 to 12,940 (`measure_display_off.rs`'s pinned figures moved with it).

**What it says.** Forgetting at labels was worth about 200 to 250 M a tick on the note-start tick, and 30 to 60 M on the platformer. Two cheaper extensions inside the same frame remain, each its own leaf if wanted:

- The 302 labels lost only to the block order. The lowering places a join before a block that jumps to it, so the jump is backward in the text but closes no cycle. A walk in reverse postorder, or a lowering that orders blocks that way, would reach them without a fixpoint.
- `HL` moved by `inc hl`/`dec hl` between prologues. track/ind.rs follows `HL` only from one prologue to the next.

The note-start tick's remaining 4.4k M to the frame (21,973 to 17,556) is not here. It is the two-pointer copies, the computed indexes, and calls with five or six parameters (2026-11-26-music-tick-cost.md ▸ What remains). That is allocation and selection in a typed backend list, as the table above has it, not more facts carried across blocks.

Tests: `crates/ldh-oracle/tests/it/gb_track_meet.rs`. Hand-written code covers each way in: a fall-through, conditional and unconditional `jr`/`jp`, `ret`/`reti`/`jp hl` ending the line, a back edge, a label named by a table, a call, a resume address, another section or the rest of the program, local and exported labels, and `@+n` and `@-n` landings, the hidden-predecessor probe, kept warm. A ROM probe with `if`s and a loop on a record parameter runs against the interpreter with the meet on. Each was seen red under a mutant of the rule it guards. gb_track_rules.rs's and gb_track_ind.rs's "a label forgets" cases now use a label a table names, since a label reached only from the line before no longer forgets.
