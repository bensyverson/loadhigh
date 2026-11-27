# A typed SM83 instruction list for the backend

**Ruling (Ben, 2026-11-27):** register-level optimization lives in the backend, on a typed instruction list with a block graph, not in LIR. LIR stays target-neutral with its passes as they are. The end state is designed whole, in this note, and landed in steps, the first of which leave every ROM byte-identical. (Ben weighed doing it all at once and chose steps, because a byte-identical refactor is the strongest test we have, `ldh-gb` keeps moving under a long branch, and measurement should steer the later steps.)

## Why

The evidence, in order:

1. The note-start work (leaf `nWdjSb`; project/2026-11-26-music-tick-cost.md ▸ Leaf nWdjSb) cut the music app's worst note-start tick from 25,695 to 22,571 M-cycles. It found what remains spread over 20 to 40 pointer-field accesses a routine, with no single hot spot left in std.sequencer.
2. The label-meet experiment (leaf `Im7MIu`; project/2026-11-27-pass-design-provocations.md ▸ its dated section) carried register facts across branches. The pointer in `HL` survived at 351 joins (164 before), and prologues fell from 2,315 to 2,268, but the worst note-start tick fell only to 21,973 against the 17,556 frame. What remains is copies between two pointers, computed indexes, and calls with many parameters. That is choosing instructions and registers, not carrying facts.
3. LIR cannot name a register without stopping being target-neutral (06 ▸ The target seam). The SM83's and the 6502's registers differ so much that a register hint in LIR would mean little on both.
4. Everything after emission today works on text. `peep.rs`, `track.rs`, `track/ind.rs` and `track/meet.rs` match exact strings such as `"\tld a, [hl+]"`, so a change to what a row emits can quietly turn a rewrite off. Each new pattern adds to that.

## Where things stand

- **The emitter** (`crates/ldh-gb`, about 15,000 lines of Rust) writes text through `Asm::op` (asm.rs) at about 2,200 call sites, by patterns.md's rows. Sections are named `file:line:owner` (06 ▸ Stages 5).
- **The parse** is `flow.rs`: a line is a `Label`, a `Quiet` line or an `Insn(op, (Option<&str>, Option<&str>))` with operands as written. It knows the uses of `A` and the flags, and whether a line branches.
- **The rewrites** run over the scripts' and routines' bank-1 sections: `peep::run`, then `track::run_in`, after all text is emitted (lib.rs ▸ `emit_from`), so that `meet` sees every place a label is named.
- **The hand-written runtime** is 44 `.asm` files, about 15,600 lines, embedded as text. No rewrite touches it.
- **The figures.** `ldh measure`'s cycle figures come from the emulator (gbcli), and `ldh budget`'s byte figures from rgblink's `.map`. Neither reads the emitted text for its costs, so neither moves with this work. (An earlier message in this session said budget estimates cycles from the emitted code. That was wrong.)

## The end state

```
LIR ──▶ select ──▶ Code (typed, per section) ──▶ passes ──▶ print ──▶ RGBDS text
         (rows)    blocks, edges, instructions    (peep, track/meet,
                                                   then allocation and
                                                   selection rewrites)
```

- **`Insn`**: an SM83 instruction as data. It holds a mnemonic enum and typed operands (8-bit and 16-bit registers, condition codes, an immediate or a symbol expression, `[hl]`, `[hl+]`, `[c]`, an absolute or HRAM address), plus a source tag naming the LIR op it came from. Its reads and writes (registers, flags, memory class) and its cost (bytes, M-cycles taken and not taken) come from one table over the mnemonic and its operand forms. That table is the SM83's instruction set written once, and it replaces `flow.rs`'s hand-written `a_use`, `f_use` and `branches`.
- **`Code`**: a section's instructions in blocks, each with its label, the edges out (fallthrough, jump, conditional), and whether something outside the section may enter it. Something may enter when the label is named in a table, a `LOW`/`HIGH` resume address, a call, another section or the runtime; meet.rs's scan, made structural. A relative `@+n` jump becomes a real edge to a generated label, so "lands without a label" stops being a case.
- **A generic dataflow solver** over `Code`, forward and backward: a fact type with a meet, a transfer per instruction, an optional transfer per edge, run to a fixpoint in reverse postorder. Liveness of registers and flags, the tracker's value numbers, and constants are instances. `live.rs` in ldh-opt is the same shape over LIR, and could share the solver if the solver lives in a target-neutral crate.
- **Passes as declared rewrites** over `Code`. Each declares what it reads and what it may change, in the spirit of the IR Workbench's `needs`/`writes` (the provocations note). The backend's version of the effect check (ldh-opt effects.rs) holds each pass to it: memory effects, calls and I/O stay in order.
- **Printing** is the only place text is made. Comments and `ASSERT`s ride along as `Quiet` items.
- **Hand-written runtime asm stays text.** It is parsed only to find the labels it names, as `run_in` does today.

### What a second target shares

A 6502 backend (06 ▸ The target seam: a sibling crate, LIR to ca65 asm) would write its own `Insn` and instruction table and its own selection and allocation. It would share the block graph, the solver, the pass declarations and their check, and printing's shape. So `Code`, the solver and the pass framework are generic over an instruction trait (its reads, writes, cost, edges), and the SM83 types implement it. Where that generic code lives (a new crate, or `ldh-target`) is decided at step 3, when it has a second user (live.rs) to prove the interface.

## The steps

Each step has a gate. The first two change no byte of any ROM, so their gate is "every example's and the oracle corpus's emitted asm is identical to main's", checked by a test, plus the usual suite.

1. **Typed instructions behind the parse.** Add `Insn` and the SM83 instruction table, and parse every emitted line into it. A round-trip test parses and prints every example's and the oracle corpus's emitted asm and asserts it unchanged; a second test checks the table's reads, writes and costs against the hand-written `flow.rs` predicates on every instruction the corpus emits. No rewrite changes yet. Gate: byte-identical; the round trip holds on every program.
2. **The rewrites on `Code`.** Build blocks and edges from the parsed lines (meet.rs's scan, made structural) and move `peep`, `track`, `ind` and `meet` onto typed operands, retiring the string matches. Gate: byte-identical output, every existing track/peep/meet test green unchanged.
3. **The solver.** A generic forward/backward solver, with liveness of registers and flags and the tracker's facts as instances. The meet becomes the forward solver's meet, which takes in the two follow-ups the experiment named: back-edge labels that are only block layout (302 of 501 on the music app) and following `HL` through `inc hl`. Gate: the oracle is green, and each change in output is measured (`scripts/rom_ticks.py` on the composed songs, `scripts/r7_figures.py` for coin8).
4. **Selection and keeping values in registers**, aimed by measurement at what the music app's note-start tick pays: a copy between two pointers as one loop or a pointer pair held in `HL`/`DE`, a computed index kept in a register across its uses, and calls with many parameters passing some in registers (06 ▸ pass 4, register argument passing, unbuilt). Each change lands behind a switch, measured on and off. Gate: the oracle is green, and the change pays on a measured tick.
5. **Emit `Code` directly.** Have the rows build `Insn`s instead of text, retiring the parse for compiled code, wherever step 4 shows the text form getting in the way. It is not needed before then; the parse is cheap and keeps steps 1 and 2 byte-identical.

Steps 1 and 2 are refactors a builder can take with a strong gate. Steps 3 and 4 carry design choices and get Opus builders and review at each landing. A step stops being worth doing when its measurements say so: music app tempo is a means, not the goal.

## 2026-11-27 — Step 3: the solver (leaf g1BPEM)

**What landed.** `crates/ldh-gb/src/sm83/dataflow.rs` is the solver: nodes `0..n`, an `Analysis` with a `join` (a node's input from the facts sent to it, a boundary included) and a `transfer` per node that sends a fact to each node it reaches, visited in reverse postorder (forward) or postorder (backward) in sweeps to a fixpoint, giving up after 64 sweeps. The transfer is per node, not per instruction as the end state above has it: the tracker's rewrites read several instructions at once (a prologue is seven) and send at every jump inside a run of instructions, so sends name their target. It lives in ldh-gb (the integrator's call); ldh-opt's `live.rs` has not moved onto it. Two instances:

- **Liveness** (`sm83/live.rs ▸ Liveness`), backward over `Code`'s blocks, at the table's exact uses (`FLOW_DIVERGENCES` no longer applies to it: `cp a`, `sbc a`, `xor a, a`, `halt`, `add sp`, `ld hl, sp + e`), reading on through a jump to any label of the section and round loops. A call, restart, return, `jp hl`, jump out of the section, the end and anything unparsed read both; an LIR block's label reads neither, as before. The old look-ahead `live` stays for the switch's off side.
- **The tracker** (`track/walk.rs`), forward over regions (a label to the next), each region walked as the straight line track.rs describes. A label entered from anywhere unseen still forgets (named elsewhere, local, exported, an Opaque column-0 line, in an `@`-jump's reach).

> **Correction (2026-11-27, leaf RzIs6l):** the tracker's regions were not visited in reverse postorder. Its region graph gave every region an edge to the next, even one ending in `jp` or `ret`, so depth-first search could reach a region before its one real predecessor. With that, and a region nothing had yet sent to running from nothing, the platformer's `move_y` never settled and was solved with loops off, silently, in every build measured below. See the review fixes after **Soundness**.

**Value numbers across a fixpoint.** A region numbers from its first item's index times 2^32, so walking it again from the same input mints the same numbers and the sweeps can settle; a boundary's and the plain meet's numbers are slots (one per register and the base). Why a loop-minted number cannot survive to its head: the meet keeps a fact only when every way in holds it; a number minted in region X can be in a fact at a region's input only if every way in sends it, and the shortest path from an entry to that region does not pass X's minting point (a path that first reaches a region has not run it), so at the fixpoint no region's input holds a number its own walk mints. Two mutants of the rule were run, each red on the tests and the fuzzer: the meet taking only the first way in (6 of ldh's `track_loops` tests red; 274 hard mismatches in 2,000 fuzzed programs; 3 oracle smokes diverge), and every region numbering from 0, so a loop-minted number can equal one from the way in (4 tests red, among them `a_number_minted_inside_the_loop_does_not_survive_to_its_head`; 557 hard mismatches in 2,000).

**A fifth switch, `relations`.** With loops on and only identical numbers kept, a loop head whose body loads a byte again never agrees with its way in (each loads under its own number), so the first sweep's stale back edge left nested loops knowing nothing. The meet now groups the places (registers, the base, bytes every way knows) by the values each way holds; places every way holds equal, or a constant apart, share a new number. On each way the relation holds of that way's values, so it holds at the join. It helps forward joins too (a byte each branch loaded alike).

**`HL` through `inc hl`** (`track/ind.rs`): a bare `inc hl`/`dec hl` moves the pointer prologue's offset by one and marks it moved; the next prologue for the same pointer steps from there by up to three whole `inc hl`/`dec hl`, never `inc l` (the offset may lie past the record whose flat form promised no page crossing).

**Fixed on the way, unconditionally, each with a red-first test** (`crates/ldh/tests/it/track_loops.rs`): a relative jump's landing inside a region now forgets (`jr z, @+3` / `ld b, a` left `B = A` known on the jump's way, so a reload became `ld a, b`); no rewrite that changes size lies across a relative jump's reach (`jr z, @+8` over two loads of one byte dropped the second and moved the landing 3 bytes; a section with an unplaced landing changes no size). Neither shape is in today's emitted code, which only skips one byte (`jr nc, @+3` / `inc h`, `jr z, @+3` / `inc a`, `jr c, @+3` / `xor a`). The review of 673c4916 (reviewer-typed): F1, an Opaque column-0 line (`Ex:: ` with a trailing space) now counts as odd, so it forgets; F3, a section holding an Opaque line with `@` (a relative jump in an odd spelling, whose landing cannot be placed) is left as written; both probes in `crates/ldh/tests/it/rv_typed_probes.rs`.

**Measured** (each configuration a build of `ldh` with `Switches::DEFAULT` set to it, everything else equal; composed songs by `python3 -I scripts/music_song.py DIR 4 8 4 2` and `… 1 1 1 1`, `ldh build DIR --out OUT/music.gb`, `python3 -I scripts/rom_ticks.py ticks OUT/music.gb` and `steps OUT/music.gb vars.clock.at --count 100`, drawing on; coin8 and the other scenarios by `LDH_GBCLI=… python3 -I -B scripts/r7_figures.py WORKDIR`; prologues and code lines counted in the 4/8/4/2 song's `cargo run -q -p ldh --example emit_asm -- DIR`):

| switches | 4/8/4/2 mean, worst (M) | over a frame | frames a step | 1/1/1/1 mean, worst | over | frames a step | coin8 worst (mean) | prologues | code lines |
|---|---|---|---|---|---|---|---|---|---|
| off (no meet; ticks not run, see the meet's note) | | | | | | | | 2,337 | 52,572 |
| meet (before this step) | 13,691, 21,973 | 10 of 290 | 8.000 | 14,660, 21,999 | 35 of 265 | 8.760 | 10,438 (6,433) | 2,290 | 52,074 |
| meet, loops | 13,649, 21,873 | 10 | 8.000 | 14,614, 21,899 | 35 | 8.760 | 10,429 (6,430) | 2,280 | 51,995 |
| meet, relations | 13,626, 21,776 | 10 | 8.000 | 14,580, 21,802 | 35 | 8.760 | 10,430 (6,430) | 2,289 | 51,935 |
| meet, loops, relations | 13,583, 21,676 | 10 | 8.000 | 14,532, 21,702 | 35 | 8.760 | 10,421 (6,427) | 2,279 | 51,845 |
| meet, hl | 13,691, 21,973 | 10 | 8.000 | 14,660, 21,999 | 35 | 8.760 | 10,438 (6,433) | 2,288 | 52,063 |
| meet, live | 13,691, 21,973 | 10 | 8.000 | 14,660, 21,999 | 35 | 8.760 | 10,438 (6,433) | 2,284 | 52,039 |
| all five (the default now) | 13,583, 21,676 | 10 | 8.000 | 14,532, 21,702 | 35 | 8.760 | 10,421 (6,427) | 2,271 | 51,799 |

Run-jump, stand, ceiling and goto fell by 6 to 17 M each (9,040 to 9,023, 7,506 to 7,498, 9,122 to 9,105, 8,432 to 8,426). `hl` and `live` change code (11 and 35 lines fewer) but none on a measured tick; they are on because they are sound and cost nothing. The platformer's display-off tick fell from 17,363 to 17,358 and tick 1 from 12,940 to 12,927 (`measure_display_off.rs`'s pins); 14 of the 71 frozen emitted-asm hashes changed and were re-frozen (with the default set to the meet alone, all 71 were main's).

**What it says.** The worst note-start tick fell 297 M (21,973 to 21,676), still 4.1k over the frame, and no tick left the over-a-frame count. Facts carried round loops are not where the note-start tick goes, as the meet experiment predicted: step 4's selection and allocation are the remaining lever.

**Soundness.** The ldh-oracle warm suite and every `gb_track` pre-release test pass with every step on, as do the pre-release tests of the oracle's loop and branch modules (`copy_loops`, `for_snapshots`, `for_tables`, `lang_for_break`, `lang_pool_chains`, `pool_args`, `pool_spawns`, the `race_*`, `races`, `task_*`, `every_waits`, `shared_waits`, `wait_walks`, `text_waits`, `proc_races_rom`, `sok_tasks`, `cut_tasks`, `raise_awaits`: 120 tests). The new oracle smoke is `gb_track_loops.rs` (for over arrays of records, nested, with branches, calls and a wait inside). The differential fuzzer, ported to `scripts/track_fuzz.py` with `crates/ldh/examples/track_probe.rs` and given nested and counted loops, layout-only back jumps and one-byte skips over register copies, found no hard mismatch over 20,000 programs each with every step on (seed 7: 11,683 changed, 78 soft), off (seed 8: 7,603 changed, 52 soft) and the meet alone (seed 9: 10,008 changed, 65 soft); a soft mismatch is the generator reading A or the flags where the lowering promises them dead.

**2026-11-27 — The review's fixes (leaves RzIs6l, iS0sSj, olzTEn).** An independent review of 7458834c found three defects (probes in `crates/ldh/tests/it/rv_solver_probes.rs`). *F1:* `<std>:0:platformer.move_y` (37 regions) hit the 64-sweep cap and fell back to loops off, in plat.ldh and examples/platformer alike. Two faults made it: `successors` gave a region ending in `jp` or `ret` an edge to the next, so the order was not reverse postorder; and a region only the section's own regions reach, visited before any of them had sent, ran from nothing. That weaker fact went round the loop to its head as a second fixpoint, and with the bad order the two alternated sweep by sweep. The review read them as two numberings of the same facts; traced on its probe, they are different facts (one knows `B = 1` and `[$C020] = 1`, the other neither). The meet already numbers a class by the order of its places, so the same facts get the same numbers, and no renumbering was needed. Now an edge to the next region exists only where the region may fall into it; such a region waits until something sends (`join` answers None; one nothing reaches is dead and emitted from nothing); and depth-first search starts from every region something unseen may enter, since the `SECTION` line has no successor of its own. With the old edges forced back for the order alone, every loop test still settles, so convergence no longer rests on the order. `track_loops::no_fixture_program_or_example_game_falls_back_to_loops_off` (warm, using `ldh_gb::track_fallbacks` around the shared corpus builds) fails on the old code with those three `move_y` sections and passes now: no fixture program or example game falls back. *F2:* the fallback's `expect("an acyclic graph settles")` panicked on an acyclic chain past the cap. With loops off the tracker now visits regions in text order, where every way in a meet sees is an earlier line, so the first sweep settles, as the single pass before the solver did. If even that did not settle, every label would forget. *F3:* `blocks.rs` resolved a local label (`.next`) to the section's last of that name, so liveness read a jump to `Fa.next` at `Fb.next`. Labels and jump targets now resolve in their RGBDS scope (`Code::target`), and the tracker uses the same resolution. No emitted section has a local label. **Measured** (as above): coin8's worst tick 10,421 → 10,418 M (mean 6,427 unchanged), run-jump 9,023 → 9,020, ceiling 9,105 → 9,102, stand 7,498 and goto 8,426 unchanged. The only emitted change is in `move_y`, where two `ld a, [hl]` become `ld a, c` (S11_B15 and S11_B24: C holds `[$C191]` from the loop head on every way in), which re-froze three hashes (plat.ldh plain and marked, examples/platformer); `measure_display_off.rs`'s pins did not move. The music app (in neither corpus) drops one store, `ld [$CABF], a` in screens.ldh's `advance` (S80_B9, reached only from S80_B16, every way to which stored `[$CAA9]` there at S80_B7): no section of it fell back before or after. Its old fixpoint was the weaker one a region run from nothing seeded. The composed songs were not re-measured for that one store. `scripts/track_fuzz.py` found no hard mismatch in 3,000 programs under each of default, all, off, meet, meet+loops, meet+relations, meet+loops+relations, meet+loops+hl, meet+loops+live, meet+loops+relations+hl, hl and live (seeds 7001 to 7012). The ldh-oracle `gb_track` warm tests and their 25 pre-release tests pass with `LDH_GBCLI` set.

## 2026-11-27 — Step 4: where the tick goes (leaf a4wpra)

**Headline.** The worst note-start tick (21,676 M, 4,120 over the frame) has no single hot spot. Three findings change step 4's order. First, **34 calls on that tick go through a far-call trampoline into the bank they are already running in**, at 36 M each: 1,224 M, the largest single item. That is a call-site rule, and needs no register work. Second, **178 stores to the expression temporaries are overwritten before anything reads them** (534 M). Third, of the 2,350 M of pointer prologues, only 127 M follow a call: the rest is lost inside call-free stretches of a routine. Rules alone (no allocation) account for about 3,200 M. Holding values in registers across a call-free region, across its jumps, accounts for about 1,500 to 2,000 M more. Whole-routine allocation across calls has almost nothing left to win.

**Method, calibrated.** `scripts/tick_shapes.py` steps every instruction of one tick through `gbcli serve`. It charges each instruction the M-cycles until the next step, and decodes what ran from the ROM's bytes with `scripts/sm83_disasm.py`. The ROM is read because emit_asm prints the *unplaced* text: a banked game's table reads and trampolines differ in the placed build `ldh build` links, and the first attempt to map emit_asm's lines onto the `.map` failed on exactly that. The disassembler agrees with `gbcli opcode` on all 500 opcodes, in text, length and taken and not-taken cycles. The scratch check is frozen as cases in `scripts/test_tick_shapes.py`. It also agrees with the cost table in `crates/ldh-gb/src/sm83/table.rs` on every form cited below. On the traced tick, the measured cost differs from the decoded one at 5 of 9,034 instructions, each an interrupt entry. The steps sum to the tick: 21,676 M, against `--frame-budget`'s 21,676. Per routine, they match gbcli's `--profile` exactly (for example begin 2,117 own, 10,028 with callees; strike 2,098 and 7,767). Shapes are matched on the run's instruction stream (`tick_shapes.classify`; the shape list is `SHAPES` in that file). The candidate counts come from `scripts/tick_candidates.py`, and static site counts from `scripts/rom_shapes.py`.

Reproduce (in a worktree, `gbcli` on PATH):

```
python3 -I scripts/music_song.py S 4 8 4 2          # and S1 1 1 1 1
target/debug/ldh build S --out O/music.gb
python3 -I scripts/rom_ticks.py ticks O/music.gb --worst 5      # 21,676 M from frame 189, 2 frames
python3 -I scripts/rom_ticks.py profile O/music.gb 1 --from 189 --frames 2
python3 -I scripts/tick_shapes.py O/music.gb --from 189
LDH_GBCLI=$(command -v gbcli) python3 -I -B scripts/r7_figures.py W     # coin8 10,421 (tick 8)
python3 -I scripts/tick_shapes.py W/plat.gb --tick 8 --input W/coin8.input.json
target/debug/ldh build examples/G --out G/G.gb; python3 -I scripts/rom_shapes.py G/G.gb …
```

The 1/1/1/1 song's worst tick (21,702 M, frame 312) starts the same four notes, and every figure below is within 45 M of the 4/8/4/2 one's, so only the 4/8/4/2 tick is shown. coin8's tick 8 is driven as `ldh measure` drives it: pokes as tick 8 begins, from the counter's stop to the next. It reads 10,417 M by the steps and 10,418 by `--frame-budget`. r7_figures says 10,421; the trace leaves out the tick's first instruction, at most 4 M.

### (a) By routine, with callees (4/8/4/2, frame 189)

| routine | own M | with callees |
|---|---|---|
| sprites.asm phase 6 (`ObjActor`, `ObjAxis`: the hand-written sprite pass) | 2,753 | 2,753 |
| std.sequencer.begin ×4 | 2,117 | 10,028 |
| std.sequencer.strike ×4 | 2,098 | 7,767 |
| std.sequencer.sing ×4 | 1,917 | 4,601 |
| music.ldh `high` ×4 (the actors' bob) | 1,825 | 1,874 |
| the `Far<r>` trampolines, 44 entries | 1,584 | — |
| music.ldh `singing` ×4 | 1,212 | 1,212 |
| std.sound.pulse ×2 | 1,106 | 1,662 |
| std.sequencer.tone ×3 | 696 | 816 |
| music.ldh `run` | 609 | 12,439 |
| std.sound.period_at ×3 | 579 | 726 |
| std.sequencer.perform ×4 | 568 | 11,259 |
| std.sound.noise, settle ×4, `watch`, `FarRead` ×8, step | 384, 375, 357, 356, 342 | |
| everything else | 3,155 | |

The older profile (project/2026-11-26-music-tick-cost.md ▸ "Where the spike tick is") had begin with callees at 10.8k of 23k. That profile is now stale: today begin with callees is 10,028 of 21,676.

### (b) By code shape

| shape | M | share | where most |
|---|---|---|---|
| hand-written runtime (sprites 2,753, `FarRead` 356, sound glue 235, `hDMA` 170, queue, vblank) | 4,406 | 20.3% | irreducible for step 4 |
| frame load/store: `ld a, [nn]` / `ld [nn], a` (4 M) on a routine's static frame or a global | 3,096 | 14.3% | sing 480, high 368, begin 340 |
| pointer prologue: `ld hl, P / ld a, [hl+] / ld h, [hl] / (add n) / ld l, a / (jr nc / inc h)`, 8 or 13 M; 215 of them | 2,350 | 10.8% | strike 1,073, begin 448, sing 342 |
| jumps (jp, jr) | 1,881 | 8.7% | sing 317, high 272, begin 259 |
| other ALU | 1,760 | 8.1% | high 480, pulse 244 |
| trampolines (36 M an entry) | 1,584 | 7.3% | |
| expression temporaries: `ldh` to and from hT0..hWide (3 M) | 1,569 | 7.2% | high 276, singing 276, pulse 228 |
| field load/store through HL | 790 | 3.6% | |
| register moves | 724 | 3.3% | |
| constants (`ld r, n`) | 661 | 3.0% | |
| call/return | 635 | 2.9% | |
| arguments: values into the callee's frame (558), pointers `ld a, l / ld [F], a / ld a, h / ld [F+1], a` at 10 M (470) | 1,028 | 4.7% | perform 264, run 160, strike 150 |
| compare/test | 458 | 2.1% | |
| HL stepped between fields | 380 | 1.8% | |
| a constant through a register: `ld a, n / ld c, a / … / ld [hl], c` | 216 | 1.0% | begin 132, strike 72 |
| I/O, index ×2 in memory | 138 | 0.6% | |

Shape by shape, from the trace, what can go and what it needs:

- **Trampolines into their own bank.** Of 44 trampoline entries, 34 come from a section in the bank the trampoline switches to: run→perform, perform→settle and →begin, begin→strike, strike→sing and →tone, sing→pulse, pulse→period_at, all in bank 1, plus three in bank 2. The trampolines are 1,224 M on the tick. `banks.rs ▸ routine_target` decides far-or-not per callee (`plan.far(ri)`), not per call site. A direct `call` is 3 bytes, the same as `call Far<r>`, so the bank plan's measured sizes do not move. Static sites: music 71 of 335 trampoline calls, rogue 15 of 18, rpg 1 of 2; the other examples have no banks.
- **Prologues: why each was needed** (on the tick). The reasons:

  | why | count | M |
  |---|---|---|
  | first use in the routine's run | 85 | 853 |
  | HL already held P at another offset (23 in straight code, 12 across a taken jump) | 35 | 435 |
  | HL was taken by another pointer since (40 straight, 33 across a jump) | 73 | 849 |
  | HL was taken by other code since | 8 | 86 |
  | a call since P was loaded | 14 | 127 |

  "HL already held it" is the tracker's three-`inc hl` reach (`track/ind.rs`) and the joins it forgets at. A prologue reads A without using it (`ld a, [hl+]`), so A is dead there. `ld a, l / add n / ld l, a` (4 M) can always replace it, when the record lies in one page. "Taken by another pointer" is `t.env = inst.env`-style code. strike copies five `inst` fields into `t` with a 13 M prologue on each side: 20 such copies on the tick, 600 M, 30 M a byte. With `inst` in DE and `t` in HL, a byte costs about 13.
- **Temporaries.** 346 stores and 177 loads. By what next touches the same byte, anywhere in the tick, the runtime included: 178 stores (534 M) are overwritten before any read, 165 (495 M) are read by the same run before it calls anything, and 3 are read after a call. Examples: `ldh [hWide], a / add 1 / ldh [hWide], a` (settle); a 16-bit result stored to hT0/hT1 and replaced before anything reads it (step). coin8: 41 dead (123 M), 119 read in the same run (357 M).
- **Frame bytes reloaded.** 215 loads (860 M) reload a byte this run loaded or stored since its last call. 136 of them do so across a taken jump, so a basic block is too small a region. 218 loads (872 M) are the first since a call. coin8: 220 reloads (880 M; 144 across a jump), 75 firsts. By owner, on the tick: 218 loads from the routine's own frame, 82 from another routine's, 133 from globals.
- **Stores' fates** (frame bytes; a read through a pointer is missed, so "dead" is an upper bound): of 151 stores to the routine's own frame, 90 are read before a call by the same run, 33 later, 28 never or overwritten first.
- **Jumps.** 319 executed `jp`s land within `jr`'s reach (1 M less taken or not; 319 M; coin8 139). 74 `jp B` follow a not-taken `jp cc, A`. Laid out with A next, the pair becomes one taken `jp !cc, B`: 7 M to 4, or 3 as a `jr` (about 220 M; coin8 19 sites, about 57). 12 `jp`s land on a `jp` (48 M).
- **Selection misses.** 34 compares through B and C (`ld b, a / ld a, X / ld c, a / ld a, b / cp c`, 263 M; with a constant on the left, `ld a, X / cp n` and the condition swapped saves about 4 M each, 136 M). 72 constants go through a register to `ld [hl], r` (`ld [hl], n` saves 2 M each, 144 M). 63 `cp $00` (`and a`, 1 M less, 63 M). 106 `inc|dec hl` step within a record (`inc|dec l`, 1 M less when the record lies in one page, 106 M). 41 `ld a, n` reload a constant A already holds (82 M).

  > **Corrected at step 4.2 (leaf mvgVEu):** none of the 106 `inc|dec hl` can be `inc|dec l`. Each steps a pointer the lowering marks as possibly pointing across a page (its prologues elsewhere have the wide form), so the record is not known to lie in one page; see ▸ Step 4.2 ▸ Why `inc l` has no site. Leaf 4's estimate is about 424 M, not 530.
- **Shifts in memory.** 122 `sla|sra|srl|rl|rr [hl]` at 4 M (2 on a register): 244 M on the tick, 228 on coin8 (`platformer.touch`'s `>> 3` on a 16-bit sum, done as `sra [hl] / dec l / rr [hl]` three times).
- **Calls and arguments.** perform→begin→strike→sing re-pass the same `t`, `inst` and `part` pointers at every level. Each pointer is a prologue in the caller and 10 M of stores, then a prologue in the callee: 47 pointer arguments on the tick. coin8 passes no pointers (80 M of value arguments).

### The open question: whole-routine allocation, or region holding plus selection?

The evidence says region holding plus selection. Holding across a call would help only the 14 prologues (127 M) and the 218 first-loads-after-a-call (872 M). With every register clobbered by a call, keeping a value across one means the callee saves it (`push` 4 M plus `pop` 3 M). That costs more than the 4 M reload it replaces, so on these ticks whole-routine allocation saves at most a few tens of M. Everything else that holding can win lies between two calls of one run. That covers 1,370 M of prologues, the 860 M of frame reloads, the 495 M of temporaries read in the same run, and the shifts in memory. 63% of the reloads and 43% of the re-prologues cross a taken jump, so the region must be a call-free stretch of the routine, carried across its branches as the meet already carries facts, not a basic block. The SM83's spare registers in such a stretch are B, C, D and E, with HL and A busy addressing. That is room for one more pointer or two bytes, which suits region holding and gives graph coloring little to choose between.

### Proposed step 4 leaves, ranked

Savings are on the 4/8/4/2 worst tick (21,676 M; the frame is 17,556) and coin8's tick 8 (10,421 M). The items are not fully additive: jr versus layout share jumps, and a temp that dies needs no register.

1. **Same-bank calls are direct.** At emission, a call whose caller's section the bank plan places in the callee's bank names the entry, not `Far<r>`. Same bytes, so the plan is unchanged. Saves 1,224 M (tick) and 0 (coin8). Risk: low, as long as the measuring build keeps `Far` everywhere and the placed build alone chooses. Needs nothing; it is in `banks.rs`, not the typed list. First.
2. **Dead stores to the temporaries.** Extend the step-3 solver's liveness with the twelve temp bytes, hT0..hWide, and delete a store no path reads. Saves 534 M (tick) and 123 (coin8). Risk: medium. Every runtime reader of a temp must be in the table (hT6 for `on hit`, hWide for wide compares), and a call or exit reads all of them. Needs: the solver (step 3, landed).
3. **Re-offset HL instead of a prologue.** When HL holds P at another offset, emit `ld a, l / add n / ld l, a` (A is dead at every prologue), or `inc l`, for any offset, including across the meet's joins. Saves about 295 M (tick: 435 less 4 M a site) and 0 (coin8). Risk: low; needs the record-in-one-page fact the flat form already promises. Needs: track/ind.rs on `Code`.

   > **Correction (2026-11-27, leaf AqY3Dd):** it saved 120 M, not about 295. The 12 "across a taken jump" are at joins where some way in does not hold the pointer at that offset. The trace counted the path that ran, not every way in, so no sound meet can recover them. See **Step 4.4** below.
4. **Selection rules, each behind a switch:** constant stores `ld [hl], n` (144), compares with the constant on the left (about 136), `cp 0` as `and a` where only Z or C is read (63), `inc l` within a record (106), and a constant A already holds (82). About 530 M on the tick and 10 on coin8. (Corrected at step 4.2: `inc l` has no sound site, and the other four, under five switches, together saved 370 M on the tick and 11 on coin8.) Risk: low. Needs: nothing beyond the typed list. Independent of 1 to 3.
5. **jr and block layout.** A `jp` in reach becomes a `jr` (319 / 139). A not-taken `jp cc` followed by a `jp` is inverted onto the fall-through block (about 220 / 57). A jump to a jump is threaded (48 / 16). About 590 M on the tick and 210 on coin8. Risk: medium. It changes sizes, so the measuring build must make the same choices or the plan's placement moves. Needs: step 5's emitting `Code` helps; a print-time relaxation does without it. (Built at step 4.5: 526 M on the tick and 197 on coin8. Of the 418 pairs in the song's code, 405 had A elsewhere or a label on `jp B`, so it needed layout, not a peephole.)
6. **A second pointer in DE within a call-free region.** Copies between two pointers and alternating accesses. Up to about 550 M on the tick (849 of re-prologues, less about 4 M a site to step DE), and 0 on coin8. Risk: medium-high: DE's liveness, choosing which pointer, and spilling at calls. Needs: 3, and the solver.
7. **Region holding of bytes and temporaries in B to E.** Covers frame reloads (215 × 3 = 645 M on the tick; 220 × 3 = 660 on coin8), temps read in the same run (up to 165 × 4 = 660 / 476, likely half when registers are scarce), and 16-bit values shifted in registers rather than memory (244 / 228). About 1,000 to 1,500 M on the tick and 900 to 1,350 on coin8: the biggest lever for coin8 and the other games. Risk: high: real local allocation, with liveness of B to E across branches. Needs: 2, and the solver.
8. **The first pointer argument in HL** (06 ▸ pass 4). The caller skips its 10 M of stores and the callee its first prologue; the callee spills it (10 M) only if it needs it after a call or after HL is taken. About 300 to 450 M on the tick, 0 on coin8. Risk: medium-high: both sides of every call, and the trampolines' `ld a` clobbers A, not HL. Needs: 6 (a callee that holds the pointer gains most).
9. **Not proposed: whole-routine allocation across calls.** At most a few tens of M (see above).

Rules 1 to 5 together are about 3,200 M, which brings the tick to about 18,500, still about 900 over the frame. With 6 and 7 the tick falls to about 16,500 to 17,000. Outside step 4, the eight `FarRead` table reads (356 M; `TICKS` and the scales, read from another bank) would go if the bank plan placed small `let` tables with their readers, and the sprite pass's 2,753 M is hand-written runtime.

## 2026-11-27 — Step 4.1: a call into its caller's own bank is direct (leaf SiXL77)

**What landed.** `crates/ldh-gb/src/banks.rs ▸ routine_target` now decides per call site. In the placed build, a call from a section that the plan puts in the callee's bank names the callee's entry, not `Far<r>`. Code runs only with its own bank mapped, so the callee's bank is already mapped there. The caller's section is read from the last `SECTION` line written, looked up in `Asm::units`, so an embedded file's own sections never count as a unit. A stored address of a routine (`RasterFills`' `dw`, read and called from ROM0) goes through `routine_address`, which still decides per callee. Every banked routine keeps its trampoline. The switch is `banks.rs ▸ Switches::same_bank` (`ldh_gb::BankSwitches`, `ldh_gb::banks_with`), and it is on by default. Tests: `crates/ldh/tests/it/same_bank_calls.rs`.

**Where the choice reaches.**

| caller | call | why |
|---|---|---|
| a script or routine body (`code.rs ▸ Op::Call`), placed in bank b, calling a routine in bank b | direct | the one case that changes |
| the same body, calling a routine in another bank | `Far<r>` | |
| ROM0 code (a ROM0 script or routine, power-on, spawn and scene defaults, `SoundPublish`, the scene-start stops) | `Far<r>` | ROM0 code cannot know which bank is mapped |
| a stored address (`RasterFills`) | `Far<r>` | whoever calls through it may run anywhere |
| tasks, handlers and trails | — | the runtime enters them by label, not through a trampoline; unchanged. The calls in their bodies follow row 1 or 2 |
| `asm` | — | the language has no `asm` op, and no runtime `.asm` file names a program routine |
| inlined bodies | — | ldh-opt inlines before ldh-gb, so an inlined call is emitted in its caller's section and decided there |

What this makes newly reachable: a routine's entry label is now named from another code section (before, only its trampoline named it). The tracker's meet already treats a label named from outside its section as entered from somewhere unseen, and the maps below show no section changed size.

**How the measuring build and the placed build agree (settled).** The measuring build makes no call-site choice: `Mode::Measure` calls every routine through its trampoline, as before, and `plan_cost.rs` reads its `Far<r>` sites for the per-tick weights. Only the placed build chooses, and it chooses from the plan. Its two choices are two spellings of one 3-byte `call nn`, so every section the placed build links has the size the measuring build gave it. The plan's ROM0 count still holds `TRAMPOLINE_BYTES` for each banked routine, since each one keeps its trampoline. Checked three ways:

- `same_bank_calls::the_switch_changes_only_call_targets`: on and off, the placed assembly differs only in `call` lines, line for line.
- `same_bank_calls::no_placed_call_goes_through_a_trampoline_into_its_own_bank` checks the music app's, the rogue's and the rpg's real plans. No `call Far<r>` comes from a section in r's bank, some call is direct, and only call targets differ when the switch is off.
- The linked `.map`s on and off (both songs, the rogue and the rpg) list every ROM section at the same bank, start and size.

**The rule for leaf 4.5 (jr and block layout).** A choice may depend on the plan only if it moves no byte. A choice that changes size may read only its own section's text, which the measuring and placed builds emit identically except for 4.1's equal-size call targets. Then both builds make that choice the same way. So `jr` relaxes only a jump to a label in its own section, where the distance does not depend on placement. A jump to another section, whose distance only the linker knows, stays `jp`. A size choice that needs the plan would need a second measuring pass, and that is out of scope.

**Measured** (on: the default; off: `ldh` built with `Switches::DEFAULT` set to `same_bank: false`, which reproduces main's figures). Songs composed by `python3 -I scripts/music_song.py DIR 4 8 4 2` (and `1 1 1 1`), built by `target/debug/ldh build DIR --out OUT/music.gb`, measured by `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5` and `python3 -I scripts/rom_ticks.py steps OUT/music.gb vars.clock.at --count 100`. coin8 measured by `LDH_GBCLI=$(command -v gbcli) python3 -I -B scripts/r7_figures.py WORKDIR`. Static sites counted by `python3 -I scripts/rom_shapes.py` on the 4/8/4/2 ROM and on `ldh build examples/rogue` and `examples/rpg`. gbcli 0.2.0 (/opt/homebrew/bin).

| | off | on |
|---|---|---|
| 4/8/4/2 worst tick (M) | 21,676 (frame 312) | 20,452 (frame 310) |
| 4/8/4/2 mean, ticks over a frame | 13,583, 10 of 290 | 12,987, 10 of 290 |
| 4/8/4/2 frames a step (mean) | 8.000 | 7.990 |
| 1/1/1/1 worst tick | 21,702 | 20,478 |
| 1/1/1/1 mean, ticks over a frame | 14,532, 35 of 265 | 13,901, 36 of 264 |
| 1/1/1/1 frames a step (mean) | 8.760 | 8.720 |
| coin8 worst (mean) | 10,421 (6,427) | 10,421 (6,427) |
| music: trampoline calls, same bank / other | 71 / 264 | 0 / 264 |
| rogue | 15 / 3 | 0 / 3 |
| rpg | 1 / 1 | 0 / 1 |

Both worst ticks fall by exactly 1,224 M, the 34 same-bank entries at 36 M each that the step 4 trace found. The mean tick falls about 600 M. coin8 does not move, because the platformer is not banked. The worst tick is still 2,896 M over the frame, and no tick leaves the over-a-frame count. On 1/1/1/1 the count reads 36 of 264 against 35 of 265, because the faster ticks fit one more tick into the 300 frames.

**Soundness.** The ldh-oracle warm suite passes (337). So do the pre-release tests of the bank and call modules: `banked_symbols`, `banks_plan`, `banks_rom`, `calls`, `driver_banks`, `map_banks`, `music_rom`, `parts_banks`, `placed_procs`, `proc_races_rom`, `raster_hud`, `raster_rom`, `raster_s4`, `sound_plan` and `walk_banks`, 85 tests. One of them expected the old behavior and was changed: `banks_plan::prerelease_a_shared_script_past_rom0_joins_its_scenes_in_one_bank` expected `call Far0` from scripts in the routine's own bank; they now call its entry, and `Far0` when the switch is off. `ldh test --on both` (gbcli 0.2.0) agrees on every test of the music app (59 of 59, `--wall-guard 900`) and the rogue (14 of 14). On the rpg 3 of 11 agree; the other 8 call `new_game`, game code the ROM side skips. The music app's two red probes in `crates/ldh/tests/it/music_ticks_rom.rs` stay red. Frames in which the CPU never halted: 10 for 4/8/4/2 (`a_song_with_notes_plays_a_tick_every_frame`) and 36 for 1/1/1/1 (`a_note_on_every_step_plays_a_tick_every_frame`). The emitted-asm hashes do not move, because they hash the unbanked `emit`, which this change does not touch.

## 2026-11-27 — Step 4.2: selection rules (leaf mvgVEu)

**Headline.** Four of the five selection misses are fixed, behind five switches in ldh-gb's `Switches` (track.rs), all on by default. The worst note-start tick falls from 21,676 to 21,306 M (370 M; the estimate above was about 530), still 3,750 over the frame, and still 10 of 290 ticks over a frame. coin8 falls from 10,421 to 10,410. The fifth miss, `inc hl` as `inc l` within a record, has **no sound site**: all 106 on the tick step through pointers the lowering marks as possibly crossing a page (below), so it is not built.

**The rules, each where it is made.**

| switch | rule | where | the shape it replaces |
|---|---|---|---|
| `const_store` | a constant stored through `HL` is `ld [hl], n` after the place's prologue | code.rs ▸ `store_const` (the copy row, and a timed wait's count) | `ld a, n` / `ld c, a` / prologue / `ld [hl], c` |
| `compare_swap` | a byte compare with the constant on the left is swapped: `n < x` is `x > n`, `n <= x` is `x >= n`, `==` and `!=` unchanged | cond.rs ▸ `compare`, `swapped` | `ld a, n` / `ld b, a` / `ld a, X` / `ld c, a` / `ld a, b` / `cp c` |
| `compare_in_c` | a compare of two places loads the right one into `C` first, then the left into `A` | cond.rs ▸ `compare` (C7) | the same, through `B` |
| `cp_zero` | `cp 0` before a jump on Z or C is `and a` | cond.rs ▸ `compare` | `cp 0` |
| `a_holds` | `ld a, n` where the tracker knows `A` holds `n` is dropped, and `xor a` where it holds 0 and the flags are dead | track/holds.rs, offered every instruction from ind.rs ▸ `rewrite` | a reload |

The first four are rows, so they need no proof beyond the row's own: each leaves `A`, `HL` and the flags as before, except `C` (which a store row's contract already kills) and H and N (below). `a_holds` needs `A`'s value at that point, which only the tracker has: it runs inside the tracker's walk, at the facts the forward solver carried there, and asks the backward solver's liveness for the flags. walk.rs offers every instruction to `ind::rewrite` first, so `a_holds` is reached from there without a change to walk.rs; walk.rs calling it directly would be tidier (an integration note for whoever next owns walk.rs).

**Soundness.**

- `cp 0` and `and a` set Z and C alike (Z when A is 0; C never) and differ in H (0 against 1) and N (1 against 0). The row emits the jump on Z or C next; no row reads a flag it has not set (sm83/live.rs ▸ `lir_block`), and `daa`, the one instruction that reads H or N, appears in no row and in the runtime only in hUGEDriver.asm, twice, each straight after its own `add a`.
- A swapped compare keeps strictness: `n < x` is `x > n` (both false when equal), `n <= x` is `x >= n` (both true when equal), and the right-hand constant path then handles `<=` and `>` as before (`cp n + 1`, and the folds at 255). For `i8` both sides are biased by `$80` as before. A mutant swapping `<` to `>=` diverges in the module's smoke.
- Loading the right operand into `C` first reorders two loads with no store between; a load kills `A` and `HL` only (code.rs ▸ `load_byte`), so `C` holds.
- `a_holds`: dropping `ld a, n` changes no register or flag; dropping `xor a` changes the flags only, so it needs them dead after it (the solver's liveness); neither is dropped inside a relative jump's reach. A mutant that drops `xor a` whatever the flags is caught by `gb_select`'s test, not by `scripts/track_fuzz.py` (2,000 programs, seed 13, no hard mismatch): the generator rarely reads the flags of an `xor a` whose `A` was already 0.

**Measured** (each configuration a build of `ldh` with `Switches::DEFAULT` set to it; the song by `python3 -I scripts/music_song.py DIR 4 8 4 2`, `target/debug/ldh build DIR --out OUT/music.gb`, `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5`; coin8 by `LDH_GBCLI=$(command -v gbcli) python3 -I -B scripts/r7_figures.py WORKDIR`; the platformer's display-off tick by `crates/ldh/tests/it/measure_display_off.rs`):

| switches | 4/8/4/2 worst (M) | mean | over a frame | coin8 worst (mean) |
|---|---|---|---|---|
| none of the five (main) | 21,676 | 13,583 | 10 of 290 | 10,421 (6,427) |
| `const_store` alone | 21,532 | 13,576 | 10 | 10,421 (6,427) |
| `compare_swap` alone | 21,572 | 13,563 | 10 | 10,421 (6,427) |
| `compare_in_c` alone | 21,586 | 13,549 | 10 | 10,421 (6,427) |
| `cp_zero` alone | 21,613 | 13,543 | 10 | 10,420 (6,426) |
| `a_holds` alone | 21,594 | 13,562 | 10 | 10,411 (6,420) |
| all but `const_store` | 21,386 | 13,484 | 10 | 10,410 (6,419) |
| all but `compare_swap` | 21,361 | 13,484 | 10 | 10,410 (6,419) |
| all but `compare_in_c` | 21,347 | 13,504 | 10 | 10,410 (6,419) |
| all but `cp_zero` | 21,369 | 13,513 | 10 | 10,411 (6,420) |
| all but `a_holds` | 21,324 | 13,497 | 10 | 10,420 (6,426) |
| all five (the default now) | 21,306 | 13,479 | 10 | 10,410 (6,419) |

Alone, `const_store`, `cp_zero` and `a_holds` save what the trace predicted (144, 63 and 82 M). Together they save less than the sum (483 M alone, 370 together) because two pairs share sites. Most constants `A` already held were the second and later bytes of a constant stored through a stepped `HL` (`ld a, 0` / `ld c, a` / `inc l` / `ld [hl], c` / `ld a, 0` …), which `const_store` removes first. `compare_swap` and `compare_in_c` each handle the constant-on-the-left compares. On the traced tick (`python3 -I scripts/tick_shapes.py OUT/music.gb --from 188`, the worst tick's frame moved by one), the compares through B and C, the constants through a register, the `cp $00`s and the reloads of a held constant are all gone (34, 72, 63 and 41 before); the 106 `inc|dec hl` remain. The platformer's display-off tick fell from 17,358 to 17,333 and tick 1 from 12,927 to 12,910. With all five off, the emitted text is main's: every one of the 71 frozen hashes matched. With them on, 35 moved (`crates/ldh/tests/it/data/emitted-asm-hashes.txt`): every example game (fewer `cp 0`, more `ld [hl], n`, no `ld a, b` / `cp c`) and seven fixture programs in all three variants (plat, pong, r13-for, r13-walk, r19-kill, r19-owner, r19-self).

**Why `inc l` has no site.** Every one of the 106 `inc|dec hl` on the tick steps a pointer whose prologue elsewhere in the program has the wide form (`jr nc, @+3` / `inc h`): `$CD59` (56), `$CEA5` (27), `$CE2E` (11), `$CAA6` (6), `$CF2E` (6). The lowering (ldh-lower crossing.rs) marks a pointer wide when it may point into any value that crosses a page, here the sequencer's arrays of track and instrument records past 256 bytes, so one record may straddle a page and `inc l` could miss the carry. Statically, no `inc hl` in any example game or fixture program follows a flat prologue: ind.rs already steps a flat pointer by `inc l`. Turning these into `inc l` needs a finer fact from the lowering: that no *record* of the array crosses a page (a stride dividing 256 and a page-aligned base, or records padded to not straddle). That is ldh-lower's placement, not a selection rule, and it would also turn their wide prologues (13 M) flat (8 M).

**Tests.** `crates/ldh-oracle/tests/it/gb_select.rs`: one emitted-asm test per rule, each red before its rule and with its switch off, plus a test that a constant held on one way in only, or an `xor a` whose flags are read, stays; the smoke runs the three programs against the interpreter with every rule on, and `prerelease_every_selection_rule_off_agrees_with_the_interpreter` with every rule off. `scripts/track_fuzz.py` with the default switches found no hard mismatch in 5,000 programs (seed 11: 3,542 changed, 22 soft; with `a-holds` off, 2,968 changed), nor with `a-holds` alone (seed 12, 3,000: 1,525 changed, 3 soft). The ldh-oracle warm suite and 166 of its pre-release tests pass (`-- --ignored gb_ opt_peep compare lang_ min_max wide_compares ref_fields stored_values _built music_rom seq_settle`).

## 2026-11-27 — Step 4.4: re-offset HL instead of a fresh prologue (leaf AqY3Dd)

**What landed.** `Switches::reoffset` (on by default; `reoffset` in `track_probe` and `scripts/track_fuzz.py`). When a pointer prologue's pointer is already in `HL` at another offset, `track/ind.rs` now steps `HL` there by any distance. `L` alone moves (`inc l`/`dec l` up to three, else `ld a, l` / `add n` or `sub n` / `ld l, a`) only where the pointee is known to stay on one page from where `HL` is to the target. That holds when the pointer's form is flat and the current offset lies from 0 to the largest offset any prologue for that cell has named since the cell was loaded (`At::reach`). The form is the cell's: `code.rs ▸ ind_hl` picks it from the program-wide address set `Program::crossing`, so one flat prologue speaks for every value the cell holds. Everywhere else the step is exact in sixteen bits. That means up to three `inc hl`/`dec hl`, else `ld a, l` / `add n` / `ld l, a` / `jr nc, @+3` / `inc h` (`sub` and `dec h` going back): 7 M and 7 bytes, against 13 M and 11 bytes for a wide prologue or 10 M and 8 bytes for a flat one that adds. The step stands in only for a prologue that adds: the bare prologue for offset 0 is 8 M and 6 bytes, so the carry form would grow the code to save 1 M. A step past the flat promise, after `inc hl` moved `HL` beyond the record or before it, is the sixteen-bit form too. The offset the tracker keeps is exact, never modulo 256. The tracker steps the carry form without the `jr`'s landing reset: only `H` is unknown after it (`ind.rs ▸ follow`). The meet keeps the pointer where every way in holds it at the same offset with `HL` unchanged, taking the smaller reach and the form either way saw (`At::join`, called from `meet.rs ▸ meet_related`). With the switch off, the join and the steps are exactly as before. Flags must still be dead after the prologue, and `A` gets `ld a, l` only where it is read and the step does not already set `L` from `A`.

**Tests**, red first: `crates/ldh/tests/it/track_reoffset.rs`, eight tests. They cover a far wide step forward and back, the bare prologue staying, steps of `L` alone after a move within the record, sixteen-bit steps after a move past it or before it (the page-boundary case the flat form forbids), `A` and the flags, a join that keeps the pointer and three that do not, a join taking the smaller reach, and a back edge that keeps the pointer and one that writes it. Mutating the join back to strict turns two of them red, and dropping the reach check turns one red. `gb_track_ind.rs ▸ prerelease_a_pointee_that_may_cross_a_page_steps_by_inc_hl` now expects the carry form for offset 4 to 40 (before, the prologue stayed). `gb_track_pointer.rs ▸ prerelease_far_fields_through_a_pointer_agree_with_the_interpreter` is new: fields 30 and 50 bytes apart, across an `if`/`else` and a `for`, stepped both ways with the carry. **Fuzzer:** the generator gained far offsets (wide up to 255, flat `$CC02` up to `$BF`), a flat cell at its page's end (`$CC04`), and a walk off a record followed by a prologue for the same cell. Without the walk, the reach mutant passed 2,000 programs; with it, the mutant gives 23 hard mismatches in 2,000 (seed 4501). The fixed code finds no hard mismatch in 3,000 programs under each of default, all, off, meet+loops+relations+live, meet+loops+relations+reoffset+live, reoffset, hl+reoffset, meet+reoffset, meet+loops+reoffset and meet+loops+hl+reoffset (seeds 4601 to 4610; `python3 -I scripts/track_fuzz.py SEED 3000 SWITCHES`).

**Measured.** Each configuration is a build of `ldh` with `Switches::DEFAULT.reoffset` set, everything else equal. The song is `python3 -I scripts/music_song.py DIR 4 8 4 2`, built with `target/debug/ldh build DIR --out OUT/music.gb` and read with `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5`. Prologue counts come from `python3 -I scripts/tick_shapes.py OUT/music.gb --from 189`; coin8 comes from `LDH_GBCLI=$(command -v gbcli) python3 -I -B scripts/r7_figures.py WORKDIR`. Code lines are counted in `cargo run -q -p ldh --example emit_asm -- DIR`.

| reoffset | 4/8/4/2 worst (M) | mean | over a frame | prologues on the tick (M) | HL already held it: straight, across a jump | coin8 worst (mean) | code lines |
|---|---|---|---|---|---|---|---|
| off | 21,676 | 13,583 | 10 of 290 | 215 (2,350) | 23, 12 | 10,418 (6,427) | 57,270 |
| on | 21,556 | 13,579 | 10 of 290 | 195 (2,090) | 3, 12 | 10,418 (6,427) | 57,242 |

Run-jump, stand, ceiling and goto did not move. No example game's emitted asm changed: all 71 frozen hashes held with `LDH_GBCLI` set, and `measure_display_off.rs`'s pins did not move. The music app, which is in neither corpus, is the one program with far steps.

**What it says: 120 M, not the 295 M step 4 estimated.** Twenty of the 23 straight-line re-prologues went. The other three are strike's `S99_B1`, the bare prologue for offset 0 after offset 24, which the size rule keeps (1 M a site). None of the 12 across a taken jump went, and none can by a sound meet. Each is a block's first prologue, at a join where some way in does not hold the pointer at that offset. In `sequencer.begin` `S88_B16`, the back edge from `S88_B22` comes in at offset 1, not 33. In `sequencer.sing` `S109_B41`, the ways from `S109_B37` and `S109_B39` hold `HL` at `$CE82`, and `S109_B22` is entered from `S109_B19`, where `HL` is unknown. In `sequencer.strike` `S99_B2`, the way in from `S99_B4` holds nothing. The trace's "HL already held it" counts what `HL` held on the path that ran, not on every way in, so the estimate assumed facts no join has. Recovering them would take a per-way offset (`HL` = P + k with k in `L` relative to a number the join keeps), or duplicating the join's block. Neither is worth 151 M alone.

**Not done.** `ld de, n` / `add hl, de` (5 M) in place of the carry form: no liveness of DE exists (DE is the owner's base, patterns.md §1), and `sm83/live.rs`'s extension past A and the flags is another leaf's (temp43). Liveness reads the flags as one unit, so a `dec b` / `jr nz` after a prologue keeps the prologue's carry live and blocks the step. It did not bite on the measured tick.

## 2026-11-27 — Step 4.3: dead stores to the temporaries (leaf Ed4VPL)

**What landed.** `crates/ldh-gb/src/sm83/temps.rs` is a second backward instance of the step-3 solver, over the twelve temporary bytes: hT0's eight and hWide's four, which follow them in runtime.asm's HRAM section, so `hWide + n` is `hT0 + 8 + n`. Each byte is its own place, so a 16-bit temporary is two. It runs on each bank-1 section after the tracker's rewrites (track.rs ▸ `run_in`, after `walk::rewrite`), so a load the tracker dropped no longer keeps a store, and deletes every store no way on reads before it is overwritten. The switch is `Switches::dead_temps`, on by default (`temps` in `track_probe` and `scripts/track_fuzz.py`). The tracker's own liveness of A and the flags is unchanged, and track/walk.rs and meet.rs are untouched.

**What reads a temporary.** Only an `ld`/`ldh` of A named by a temporary's symbol (`hT0`, `hT0 + n`, `hWide`, `hWide + n`, as the emitter writes them) is a load or a store of one byte. Everything else that may reach one reads all twelve:

- an access through HL, BC, DE or `[c]`, read or write;
- an address in the high page written as a number;
- a symbol with an offset, since it may step past its own storage;
- any other spelling that names a temporary;
- a call, a restart, a return, `jp hl`, a jump out of the section, and the section's end;
- data, and any line the table does not know.

A bare symbol other than the two is a label of its own. `track_temps::the_runtime_lays_out_the_temporaries_and_aliases_none` checks the two facts this rests on in the runtime's text: the layout, and that no `EQU` names a temporary or a high-page address. No store inside a relative jump's reach is deleted, and nothing is deleted in a section where some relative jump's landing is not placed.

**The runtime's readers.** The brief listed hT6 for `on hit`, hWide for wide compares, and math32, div and mul as runtime readers. In the whole corpus (every example game, every fixture program, and the composed music song), the only code outside the bank-1 sections that touches a temporary is sprites.asm, and it stores to hT0..hT5 before it reads them. Wide compares and sums are emitted inline into bank-1 code (wide.rs). math32, div and mul use their own words (`hDivN`, `hMulA` and so on). So every reader outside a section is reached through a call or a jump out, and those read everything.

**Measured**, on top of steps 4.1, 4.2 and 4.4 (main at 30b88785): one `ldh` build with `Switches::DEFAULT.dead_temps` false, then one with it true; nothing else changed. The song comes from `python3 -I scripts/music_song.py DIR 4 8 4 2`, `target/debug/ldh build DIR --out OUT/music.gb` and `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5`. coin8 and the other scenarios come from `LDH_GBCLI=$(command -v gbcli) python3 -I -B scripts/r7_figures.py WORKDIR`. Store lines come from diffing `target/debug/examples/emit_asm DIR` with the switch off and on.

| dead_temps | 4/8/4/2 worst (M) | mean | over a frame | coin8 worst (mean) | run-jump | stand | ceiling | goto | display-off tick 0 |
|---|---|---|---|---|---|---|---|---|---|
| off | 19,962 (frame 310) | 12,873 | 10 of 290 | 10,407 (6,419) | 9,011 | 7,482 | 9,093 | 8,409 | 11,957 |
| on | 19,833 (frame 307) | 12,824 | 5 of 295 | 10,350 (6,389) | 8,962 | 7,446 | 9,028 | 8,347 | 11,921 |

The worst tick fell 129 M and coin8 57 M. Five ticks fewer ran over the frame, so the song fitted five more ticks into the same 300 frames, which moved the worst tick from frame 310 to 307. The switch deletes 271 store lines from the song's code. In the examples it deletes rogue 60, haiku-rogue 39, shmup 23, racer 21, haiku-platformer 19, platformer, scroller and plat.ldh 17 each, raycaster 16, paint and rpg 11, pong 9, haiku-shmup 6, sokoban 3, and adventure none. Every changed line is a deleted `ld`/`ldh [temp], a`, and nothing is added. The platformer's `measure_display_off.rs` pins (`ldh measure fixtures/programs/plat.ldh --passes none`) moved: tick 1 from 12,910 to 12,681, and the display-off tick from 17,333 to 17,096. 16 of the 71 frozen emitted-asm hashes moved and were re-frozen: plat.ldh's three forms and every example but adventure.

**Why not the 534 M step 4 estimated.** Step 4's trace counted a store as dead when the next touch of its byte anywhere in the tick was a store, the runtime and other routines included, and it could not see reads through a pointer. Two unsound builds, made for measurement only and not landed, bound what the conservative rules cost. They were measured before 4.1, 4.2 and 4.4, against an on build of 21,508 on the tick and 10,361 on coin8:

- pointer accesses read nothing: 21,469 and 10,349. The pointer rule costs at most 39 M and 12 M.
- calls read nothing: 21,490 and 10,361. The call rule costs at most 18 M and 0.

The rest is stores whose overwrite comes after a return or a jump into another section. Deleting those needs a lowering promise that a routine's temporaries are dead at its return, like the one that A and the flags are dead where an LIR block begins, or a summary of each callee's own text. Either needs a ruling, so neither was built.

**Soundness.** These pass with `LDH_GBCLI` set:

- `cargo test --workspace`, the ldh-oracle warm suite included;
- the `gb_track` pre-release tests, and those of `lang_arith`, `lang_const_mul`, `lang_pow2_div`, `lang_shifts`, `div_u8`, `probe_arith_review`, `lang_vector_ops`, `compare`, `wide_compares`, `wide_index`, and, for `on hit`, `lang_actors`, `recycle_refs`, `rv113_probes`, `rv117_probes` and `rv159_probes`.

`scripts/track_fuzz.py`'s generator now also emits the temporaries:

- stores and loads under every spelling the emitter writes, aliases (`hT0 + 8` is `hWide`) included;
- a value stored twice with an add, a call, or a read through HL or `[c]` between;
- HL or C set to a temporary's address, then an access through it;
- `call Peek`, which the model runs as reading all twelve bytes into `$C0FE`;
- high-page loads by number.

The model places hWide at hT0 + 8, as runtime.asm does. On the combined tree it found no hard mismatch in 3,000 programs under each of default, all, off, temps, meet+temps, meet+loops+temps, meet+loops+relations+live+temps, hl+temps, live+temps, reoffset+temps and a-holds+temps (seeds 4311 to 4321). Two mutants, run before 4.2 and 4.4 landed, show it can see the bugs that matter. With a call reading nothing it found 70 hard mismatches in 3,000 programs (seed 4301), and with an access through HL reading nothing it found 3.
## 2026-11-27 — Step 4.5: jumps (leaf Y0tol5)

**Headline.** All three jump rewrites are built, each behind its own switch in ldh-gb's `Switches` (track.rs: `thread`, `layout`, `relax`), all on by default, and run after the tracker and step 4.3's `dead_temps`. On main with steps 4.1 to 4.4, the worst note-start tick falls from 19,833 to 19,307 M (526 M; the trace's estimate was about 590), and the ticks over a frame from 5 of 295 to 4 of 296. coin8 falls from 10,262 to 10,065 (197; estimate about 210). The worst tick is still 1,751 M over the frame.

**What landed.** `crates/ldh-gb/src/jumps.rs` and `jumps/{thread,layout,relax}.rs`, run in that order over the scripts' and routines' bank-1 sections, after the tracker (lib.rs ▸ `emit_from`):

| switch | rule | what it replaces |
|---|---|---|
| `thread` | a jump (`jp` or `jr`, conditional or not) to a label whose first instruction is a plain `jp`/`jr` to a label goes where the last of that chain goes; a `jp` may end out of the section, a `jr` only at a label of its own within reach; a chain that comes back on itself is left | 4 M a link |
| `layout` | `jp cc, A` / `jp B` with A's code next is `jp !cc, B`; with A's code elsewhere, A's run (from the labels just before A to the first jump or return) moves to just after `jp cc, A` when nothing falls into it; a `jp B` with a label of its own stays, after A's run; a jump to the label just after it goes | a not-taken `jp cc` and a taken `jp` (7 M) by one jump (3 or 4 M), 3 bytes |
| `relax` | a `jp` to a label of its own section is a `jr` when the offset from the next instruction is −128..+127, swept until a sweep relaxes none | 1 M taken or not, 1 byte |

The static census of the 4/8/4/2 song's code (`cargo run -q -p ldh --example emit_asm -- DIR > ASM`, `python3 -I scripts/jump_pairs.py ASM`) showed why the pair needs layout and not a peephole: of 418 `jp cc, A` / `jp B` pairs, A was next at 13 and elsewhere at 400 (5 more had a label on `jp B`). Threading runs first so that layout sees where each jump really goes (a pair whose A is a jump to the label after `jp B` then inverts). By the same count, the `jp`s fell from 2,015 to 490 and the `jr`s to a label rose from 177 to 1,347; the built ROM uses 146,373 bytes against 148,592 (the `.map`'s SUMMARY, ROM0 and ROMX). All 111 pairs left have A elsewhere, most of them a join that the line before falls into.

**Why after the tracker.** The brief allowed either. After it, the tracker never meets a `jr` or a moved run of these rewrites, so `Code::reaches` and the landing rules in track/walk.rs need no change, and track/walk.rs is untouched. Each rewrite keeps every label's ways in and what runs on each: threading skips only jumps, a moved run takes its labels with it and nothing fell into or out of it, inversion reads the flag the pair read, and `jr` is `jp` with another encoding. So the facts the tracker used for its rewrites still hold where it used them. A label that something outside the section names keeps its code, so it needs no proof that A is reached only from the pair: the brief's condition is stronger than the rewrite needs.

**The bank plan (Step 4.1's rule).** Every choice reads only its own section's items: their sizes from the table, the section's labels and jumps, and its relative reaches. None reads how a label is used elsewhere. That is why a labeled `jp B` stays rather than going when nothing names its label: whether anything names it is the whole program's text, and a routine's entry could be named in one build and not the other (a ROM0 routine never called has no trampoline in the placed build). The measuring and placed builds emit a section's text alike except for equal-sized call targets, so they make the same choices. `relax` only relaxes a jump to its own section. Checked by `jumps::prerelease_every_placed_section_keeps_its_measured_size`: the music app's, the rogue's and the rpg's placed builds link, and every section the plan places has the size the measuring build's `.map` gave it. A mutant of `relax` that skips a section holding `call Far` (plan-dependent text) fails it on the music app (`music.ldh:100:shift`, 146 against 155). The trampolines' section is no unit the plan places and is not compared: it is 20 bytes smaller in the music app's placed build, which needs no trampoline for a routine in ROM0, and these rewrites do not reach it (they read only the compiled code's sections).

**Soundness.**

- `jr` range: relaxing starts from every `jp` as it is and relaxes, each sweep, every one whose offset fits at the sizes the last sweep left. Sizes only shrink (thread changes none, layout only deletes or swaps in a jump no bigger than the two it replaces, relax only shrinks), so a distance only shrinks and a `jr` once in reach stays in reach. A move is the exception, since it can lengthen a jump over the run's new place: layout checks every `jr` to a label of the section after a move and does not make a move that puts one out of reach. Every example game, every fixture program and the music app's songs assemble (rgbasm refuses an out-of-range `jr`).
- Relative jumps: a section with an `@` jump whose landing the sizes cannot place, or an Opaque line holding `@`, is left as written; no size within a relative jump's reach changes (`Code::reaches`); a move takes a relative jump and its landing together or neither, and inserts no run inside a reach. Today's `jr nc, @+3` / `inc h` pairs move inside a run.
- Not laid out: a section with a line whose size the table does not know (a `db`), or a local label (a move would change its RGBDS scope).
- Tests (red first): `crates/ldh/tests/it/jumps.rs`, 30 text cases (each refusal also asserts a rewrite beside it, so none passed before the code): the reach's edges (+127 and −128 relaxed, +128 and −129 not), the sweep to a fixpoint, other sections, reaches and unplaced landings, unknown sizes, each condition inverted, a `jr` pair inverted as `jp`, a run moved with the labels just before it, runs that something falls into, that hold the pair, that a relative jump lands in from outside, a relative jump inside a moved run, a move that would put a `jr` out of reach, local labels, a labeled `jp B`, chains of three, cycles and a self-loop, a `jp` threaded out of its section and a `jr` not, conditional links, and each switch off. `crates/ldh-oracle/tests/it/gb_jumps.rs`: the lowered `if`/`else` chains lose their pairs and take `jr` (warm), the module's smoke agrees with the interpreter with every rewrite on, and `prerelease_every_jump_rewrite_off_agrees_with_the_interpreter` with them off. The smoke and the oracle-side emitted-asm test passed on their first run, the code being in place; a mutant that inverts without negating the condition makes the smoke diverge.
- `scripts/track_fuzz.py` now runs the jump rewrites after the tracker (`crates/ldh/examples/track_probe.rs`, switches `layout`, `thread`, `relax`), and its generator writes `jp cc, A` / `jp B` pairs with A next or out of line and chains of jumps, a conditional link now and then; the model treats running off the end of the code as a hard mismatch. No hard mismatch in 3,000 programs under each of default (seed 4521: 2,972 changed, 52 soft), all (4522), off (4523), layout (4524), thread (4525), relax (4526), the tracker's steps with `reoffset` and `temps` but no jumps (4527), `temps` with the three (4528) and `reoffset` with the three (4529), on the generator that also writes steps 4.3's and 4.4's shapes. Three mutants were caught: inverting without negating (440 hard in 1,000), moving a run something falls into (38), and threading through a conditional link (57; none until the generator wrote conditional links, which is why it does).
- The ldh-oracle warm suite passes, as do its pre-release `gb_` tests and the bank modules (`-- --ignored gb_ banks_rom:: banks_plan:: walk_banks:: placed_procs:: map_banks:: jumps::`: 84 tests), as does ldh's `-- --ignored jumps::`, with `LDH_GBCLI` set.

**Measured** (each configuration a build of `ldh` with `Switches::DEFAULT` set to it; off is main at steps 4.1 to 4.4, whose emitted text it reproduces: every frozen hash matched with the three off. The song by `python3 -I scripts/music_song.py DIR 4 8 4 2`, `target/debug/ldh build DIR --out OUT/music.gb`, `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5`; coin8 by `LDH_GBCLI=$(command -v gbcli) python3 -I -B scripts/r7_figures.py WORKDIR`; gbcli 0.2.0):

| switches | 4/8/4/2 worst (M) | mean | over a frame | coin8 worst (mean) |
|---|---|---|---|---|
| none of the three (main) | 19,833 | 12,824 | 5 of 295 | 10,262 (6,327) |
| `thread` alone | 19,745 | 12,759 | 5 of 295 | 10,222 (6,297) |
| `layout` alone | 19,597 | 12,647 | 5 of 295 | 10,222 (6,288) |
| `relax` alone | 19,477 | 12,573 | 5 of 295 | 10,135 (6,248) |
| all but `thread` | 19,328 | 12,438 | 5 of 295 | 10,102 (6,222) |
| all but `layout` | 19,411 | 12,521 | 5 of 295 | 10,096 (6,234) |
| all but `relax` | 19,575 | 12,606 | 5 of 295 | 10,165 (6,261) |
| all three (the default now) | 19,307 | 12,341 | 4 of 296 | 10,065 (6,212) |

(Measured first on main before steps 4.3 and 4.4: 20,082 → 19,594 on the tick, 10,407 → 10,212 on coin8.)

On the traced tick (`python3 -I scripts/tick_shapes.py OUT/music.gb --from F`, F the worst tick's frame: 307 before, 301 after), jumps fell from 1,881 to 1,391 M, the 320 `jp`s in `jr`'s reach and the 12 `jp`s landing on a `jp` are gone, and of 74 `jp`s after a not-taken conditional jump 19 remain. Alone, threading saves 88 M on the tick but only 21 with the other two on: most of the chains it shortens end at a pair that layout then inverts, or at a jump relax would have shortened anyway. The other R7 scenarios: run-jump 8,874 → 8,678, stand 7,358 → 7,202, ceiling 8,940 → 8,742, goto 8,259 → 8,085, the display-off tick 11,833 → 11,674. The platformer's display-off tick (`measure_display_off.rs`) fell from 17,096 to 16,931 and tick 1 from 12,681 to 12,510; r19-scenes' scene changes (`cli_measure.rs`) by 2 and 1 M. All 71 frozen emitted-asm hashes moved.

## Open questions

> **Answered at step 3 (2026-11-27):** the solver lives in ldh-gb (`sm83/dataflow.rs`) for now; ldh-opt's `live.rs` has not moved onto it (the integrator's call: a crate of its own waits for a second user).

- **Allocation's shape.** With few registers in fixed roles, whole-routine graph-coloring allocation may not pay. Holding a value in a register within a region, plus better selection, may be most of the win. Step 4 measures before choosing.
- **Where the generic solver lives,** and whether ldh-opt's `live.rs` moves onto it (step 3).
- **Instruction selection by tiling**, rows as tree patterns over LIR, is the larger form of step 4. The IR Workbench left it open too. Not before step 4 shows the row-at-a-time emitter is the limit.
- **The interpreter.** Nothing here changes the interpreter or the oracle's contract: the ROM still agrees with the interpreter tick for tick, and a divergence is a bug.

## Not in this plan

- Changing LIR, or making ldh-opt's passes target-aware.
- The frame-counting step clock (decision `OsrmJI` ruled note starts first; still the fallback if composed songs must hold tempo before step 4 lands).
- Parallel passes (discussed 2026-11-27; held).

## Tasks

Imported into `job` on 2026-11-27 as `sdKXAx` under Stage 5 (`nTMObh`); the tracker is the plan from then on.

```yaml
tasks:
  - title: "The typed SM83 backend list (project/2026-11-27-typed-backend-design.md)"
    ref: tbl
    desc: |
      Ben ruled (2026-11-27, design 06 Revision 1933) that register-level optimization lives in the backend on a typed SM83 instruction list with a block graph, not in LIR, designed whole in project/2026-11-27-typed-backend-design.md and landed in steps whose first two leave every ROM byte-identical. Steps 1 and 2 are detailed; 3 and 4 are detailed when the step before lands. Step 5 (emit Code directly) is not filed: it waits on step 4 showing the text form in the way.
    children:
      - title: "Step 1: parse the emitted asm into typed SM83 instructions, with a round trip over every program"
        ref: s1
        desc: |
          Why: everything after emission (peep.rs, track.rs, track/ind.rs, track/meet.rs in crates/ldh-gb) matches exact strings of emitted text, so a change to a row can silently turn a rewrite off, and nothing can do real dataflow or allocation over text. This is the byte-identical first step of the typed backend list Ben ruled for (project/2026-11-27-typed-backend-design.md ▸ The end state, The steps; design 06 Revision 1933).

          What: an `Insn` type for an SM83 instruction as data (a mnemonic enum, typed operands: 8- and 16-bit registers, condition codes, immediates and symbol expressions, [hl]/[hl+]/[hl-]/[c], absolute and HRAM addresses; a source tag may come later), one table giving each mnemonic and operand form its reads, writes (registers, flags, memory class) and cost (bytes, M-cycles taken/not taken, from the SM83 reference), and a parse from emitted lines plus a print back to text. flow.rs's `Line` gains or becomes the typed form; existing callers keep working (they may keep using the string view this step).

          Already decided: the emitter keeps writing text through Asm::op this step (emitting typed instructions directly is step 5, not filed); hand-written runtime .asm is not parsed beyond what run_in already reads; no rewrite changes behavior.

          Seams: crates/ldh-gb/src/flow.rs, a new module beside it, lib.rs ▸ emit_from (where peep and track run). Tests in ldh-gb's or ldh-oracle's tests/it.

          Out of scope: moving peep/track/ind/meet onto the typed form (step 2), blocks and edges (step 2), the solver (step 3).

          Risks: RGBDS syntax variety in the emitted text (expressions like `LOW(x)`, `@+3`, `\@` labels, macros, `db`/`dw` inside code sections); the cost table's accuracy (check against gbcli's documented timings and a sample of profiled routines).
        criteria:
          - "A test parses and prints every example game's and the oracle corpus's emitted asm (bank-1 code sections) and asserts the text unchanged"
          - "A test checks the table's A and flag reads/writes and branch classification against flow.rs's a_use, f_use and branches on every instruction the corpus emits, with any disagreement explained in the table"
          - "Every ROM is byte-identical to main's (the emitted asm of every example and oracle program is unchanged), and the warm suite stays under its limit"
      - title: "Step 2: build blocks and edges, and move peep, track, ind and meet onto typed instructions"
        ref: s2
        blockedBy: [s1]
        desc: |
          Why: the rewrites are string matches today; on typed instructions in a block graph they become ordinary code and the base for the solver (step 3) and allocation (step 4). project/2026-11-27-typed-backend-design.md ▸ The steps, 2.

          What: a section's typed instructions grouped into blocks with labels, edges out (fallthrough, jump, conditional) and whether something outside the section may enter (meet.rs's scan made structural; an `@+n` relative jump becomes an edge to a generated label). peep.rs, track.rs, track/ind.rs and track/meet.rs rewritten to work on this, with their string matches retired.

          Already decided: byte-identical output is the gate; every existing track/peep/meet test stays green unchanged (if one must change, explain why).

          Seams: crates/ldh-gb/src/peep.rs, track.rs, track/, flow.rs, lib.rs ▸ emit_from; ldh-oracle's gb_track_* and opt_peep tests.

          Out of scope: any new optimization; the generic solver (step 3).
        criteria:
          - "peep, track, ind and meet match no instruction text; they read typed instructions in blocks"
          - "Every ROM is byte-identical to main's, and the gb_track_*, gb_track_meet and peep tests pass unchanged"
      - title: "Step 3: a generic dataflow solver over the block graph (detail when step 2 lands)"
        ref: s3
        blockedBy: [s2]
        desc: |
          Placeholder; detail it from what steps 1 and 2 learned. project/2026-11-27-typed-backend-design.md ▸ The steps, 3: a forward/backward solver to a fixpoint in reverse postorder with liveness of registers and flags and the tracker's facts as instances; the meet becomes its meet, taking in the experiment's two follow-ups (back-edge labels that are only layout, 302 of 501 on the music app; following HL through `inc hl`). Open: where the generic solver lives (a target-neutral crate, so ldh-opt's live.rs can share it) and its instruction trait for a later 6502 backend. Gate: oracle green, each output change measured (scripts/rom_ticks.py on the composed songs, scripts/r7_figures.py for coin8).
      - title: "Step 4: selection and keeping values in registers, aimed at measured costs (detail when step 3 lands)"
        ref: s4
        blockedBy: [s3]
        desc: |
          Placeholder; detail it from step 3's measurements. project/2026-11-27-typed-backend-design.md ▸ The steps, 4: what the music app's note-start tick pays after the meet (21,973 M worst against the 17,556 frame; leaf Im7MIu): copies between two pointers, computed indexes held in a register across uses, calls with many parameters passing some in registers (06 ▸ pass 4). Each change behind a switch, measured on and off; the nWdjSb criteria (no tick over a frame with notes every 4/8/4/2 steps; a note every step at 7.47 ± 0.2 frames a step) are the music app's yardstick. Open: whether whole-routine allocation pays on the SM83 or region-level holding plus selection is most of the win.
```
