# Pass design: provocations from the IR Workbench

Ben asked, after the note-start work (leaf `nWdjSb`) ran out of easy wins, whether the compiler optimizes yet, and wanted the design of the passes thought through before more of that work is done. He pointed at a friend's research on compiler design as a concrete source of ideas: the repo [wesen/2026-11-24--compiler-workbench](https://github.com/wesen/2026-11-24--compiler-workbench) and its [project report](https://parc.yolo.scapegoat.dev/note/projects/2026/11/24/project-report-ir-workbench-a-compiler-defined-on-its-own-ir-framework-typed-to-rv32-on-v6-with-the-prototype-s-numbers-reproduced-a-technical-deep-dive). Two Opus readers took one each (repo at its 2026-11-25 head, read and not run; the report read in full). This note records what they found and what LoadHigh might take. Nothing here is a ruling. The design of the passes is still Ben's call.

## Where LoadHigh's optimization lives today

1. **In lowering** (`ldh-lower`): choices made while translating, such as a constant `*` as shifts and adds (`arith.rs ▸ scale`), a scaled index (`indexed.rs ▸ scaled`), a record argument by address (`calls.rs ▸ argument_parts`) and `px * 32.0` as a shift (`fixed_mul.rs`).
2. **LIR passes** (`crates/ldh-opt`, design 06 ▸ Optimization passes over LIR): absolute, inline (16 ops or fewer), specialize, fold and forward. They are target-neutral, run in a fixed order and can each be switched off (`--passes`). `live.rs` already runs liveness backward across a routine's blocks to a fixpoint. Forward's carrying of copies works within one block.
3. **Text rewrites over the emitted asm** (`ldh-gb`): `peep.rs` (a store then a reload, a jump to the next line) and `track.rs` (value numbering of registers along a straight line, forgetting everything at each label, call, restart and unmodeled instruction; rewrites matched by exact strings; `track/ind.rs`, added by nWdjSb, is one more pattern).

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
