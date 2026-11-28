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

> **Corrected at step 4.6's design (leaf UUXfDd):** holding is about 800 to 1,180 M on the tick and 425 to 560 on coin8, not 1,500 to 2,000. The rows write B and C between most reuses, and D and E cost a save and a restore each time a region runs. See ▸ Step 4.6 ▸ Leaves.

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

   > **Corrected at step 4.6's design (leaf UUXfDd):** these figures assumed a free register at every reuse. Replayed on the traces with the rows' own use of B and C, holding in B and C saves about 205 to 437 M on the tick and 281 to 354 on coin8. D and E add about 109 to 244 and 144 to 203. Shifts in registers are cost-neutral on their own at three bits, since the register form must load and store the value. Leaf 6's 550 holds at about 500. So with 6 and 7 the tick falls to about 18,100 to 18,500, not 16,500 to 17,000. See ▸ Step 4.6 ▸ Leaves.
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

> **Corrected 2026-11-27 (leaf hcT1Nr):** the rest is not mostly stores overwritten after a return or a section jump. With the ruling built (decision fPnNpj (a)) the tick fell 78 M and coin8 12 M, and with calls read as reading nothing too (unsound, measurement only) the tick was 99 M below off. Most of the trace's count is stores one run overwrites but another path reads, which whole-text liveness must keep ([Applying fPnNpj](#2026-11-27--applying-fpnnpj-no-temporary-is-live-at-a-return-leaf-hct1nr)).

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

> **Corrected 2026-11-27 (leaf VTEF3Z):** the rewrites got nothing wrong. `rv187_probes::prerelease_rv187_a_band_reading_loading_agrees_at_each_tick` failed from this step on, and the bisect blamed it, but the ROM draws the same frames with `thread`, `layout` and `relax` on or off (gbcli's raster timeline frame by frame). `layout` and `relax` each shorten the goto's long tick, so tick 4's stop moves from line 0's drawing (STAT mode 3) to its object scan (mode 2). `raster_rom::lines_differ` read a stop at line 0 as "the next whole frame". That frame is the one the take at line 144 queued before the stop, so the probe compared the frame before. It now counts line 0's mode 2 as past the take, as it already counted VBlank.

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

## 2026-11-27 — Step 4.6: holding values in registers within a call-free region (leaf UUXfDd)

A design pass. Nothing here is built. The main thread reviews it before any build.

**Headline.** Holding values in registers splits into four leaves. Their estimated savings are on today's worst note-start tick (19,307 M, 1,751 over the 17,556 frame) and on coin8's tick 8 (10,065 M):

1. A second pointer held in DE: about 500 M on the tick, 0 on coin8.
2. Bytes and temporaries held in B and C, with liveness of B to E: about 200 to 440 M on the tick, 280 to 350 on coin8.
3. Bytes held in D and E where no pointer holds DE: about 110 to 245 M on the tick, 145 to 205 on coin8.
4. Two-byte shifts of up to three bits done in B and C: up to about 50 M on the tick and 100 to 150 on coin8. This estimate is uncertain.

> **Measured (2026-11-27):** leaf 2 (4.6b, below) saved 179 M on the tick and 240 on coin8.

Step 4's estimate for bytes and temporaries (leaf 7: 1,000 to 1,500 M on the tick, 900 to 1,350 on coin8) assumed a free register at every reuse. The rows write B and C between most reuses. On the run that ran, a greedy assignment can hold B or C from a frame byte's access to its reload at only 91 of 216 reloads on the tick and 47 of 216 on coin8. D and E are untouched in every routine on both ticks, but they belong to the caller (patterns.md §1: callee-saved), so using them costs `push de` / `pop de` (7 M) each time a region runs. With everything in this section and leaf 4.7, the tick lands at about 17,700 to 18,500 M, so it may still be over the frame.

**Measured again**, on main at 67ca7be8 (steps 4.1 to 4.5 in). The song is `python3 -I scripts/music_song.py DIR 4 8 4 2`, built with `target/debug/ldh build DIR --out OUT/music.gb`; `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5` gives 19,307 M from frame 301, and `python3 -I scripts/tick_shapes.py OUT/music.gb --from 301 --json T.json` traces it. coin8 comes from `LDH_GBCLI=… python3 -I -B scripts/r7_figures.py W` (10,065 M), traced with `python3 -I scripts/tick_shapes.py W/plat.gb --tick 8 --input W/coin8.input.json --json C.json`. gbcli is 0.2.0. The counts step 4.6 aims at are unchanged by 4.1 to 4.5:

| on the trace | tick | coin8 |
|---|---|---|
| prologues after another pointer took `HL` (straight, across a taken jump) | 55 + 18 = 73 (849 M) | 0 |
| copies of a byte from one pointer to another | 20 (600 M) | 0 |
| frame-byte loads of a byte the run loaded or stored since its last call (of them across a taken jump) | 216 (119) | 216 (123) |
| temporaries read back by the same run before a call | 166 (498 M) | 119 (357 M) |
| shifts on `[hl]` | 122 | 114 |

The register figures below come from three models over those traces (`scripts/README.md`; tested by `scripts/test_hold_models.py`). Each one replays the run that ran:

- `python3 -I scripts/hold_de_model.py T.json`: a pointer in DE.
- `python3 -I scripts/hold_pairs_model.py T.json --regs bc|bcde [--strict] [--straight]`: bytes, pair by pair, assigned greedily. `--strict` refuses B or C where no write follows before the stretch's end; `--straight` refuses pairs across a taken jump.
- `python3 -I scripts/shift_model.py T.json`: shifts.

Being replays, they are upper bounds wherever a join is crossed. Step 4.4 found that a trace counts the path that ran, not every way in, and lost every across-a-jump case to that. So each range below runs from straight-line cases only to all cases.

### What B, C, D and E hold today

These were checked in `crates/ldh-gb` and in the song's and every example game's emitted code, the compiled bank-1 sections only: `target/debug/examples/emit_asm DIR > G.asm`, then `python3 -I scripts/reg_census.py G.asm…` for the shape counts and the routines that touch D or E.

- **B and C are row scratch.** patterns.md §1 has "A, BC, HL are scratch and die at every op boundary unless a row says it leaves a result there". Within one op, the rows use them heavily. The song's compiled code holds the following:
  - **C keeps a stored value across the address prologue** (S2/S4, code.rs ▸ `store_byte`): `ld c, a` / prologue / `ld [hl], c`. There are 2,014 `ld c, a` and 1,047 `ld [hl], c`.
  - **C holds bin's general row's operand** (arith.rs: 351 `add c`, 202 `adc c`; 06 Revision 180 (2)).
  - **B and C in compares** (cond.rs: `compare_in_c` loads the right side into C; C8 to C11 bias the high byte into B).
  - **BC in index arithmetic**: 557 `add hl, bc`, as `ld bc, Table` / `add hl, bc` and as stride multiplies `ld h, b` / `ld l, c` / `add hl, hl` / `add hl, bc`.
  - **B and C in other rows**: wide.rs's two-byte operations, the shift rows (`sra b` / `rr c`, arith.rs ▸ `shift` for more than 3 bits), and `ld b, a` around scene clears.
  - **A spawn keeps the new slot in BC** while it loads the arguments (calls.rs ▸ `spawn`; Revision 180 (4)). This holds across a fresh label, which is not an LIR block's.
  - **An `emit` saves the live temporaries through BC** onto the stack (calls.rs ▸ `save_temps`).
- **D and E are the base of the current owner's record**, callee-saved (patterns.md §1).
  - Scripts read them in A1 (`ld h, d` / `ld a, e`), in `kill`'s `[de]`, in `EmitPlace`'s `ld a, e` / `ld a, d`, and in K2 of a Base operand (calls.rs ▸ `addr`).
  - F1's `for` walk pushes DE and walks the item in it: `ld de, first`, `inc de`, `pop de` (for_pool.rs; Revision 180 (5)). `Op::LeaveFor` pops it.
  - Spawn defaults and dispatch push DE around loading another slot.
  - In routines, the only users are F1 walks. Across every example game, the routines that touch DE are the ones with a `for` over a pool (racer 3, rogue 3, scroller 2, shmup 3, sokoban 4). Each saves DE with `push de`. No routine on either traced tick touches DE.
- **The runtime is entered by a call.** For 4.6 a call is a region's edge, so its register use only has to be modeled at the call, conservatively. For example, `DivU16` keeps DE and clobbers BC, `SavFind` returns a stride in BC, and `Rand0` takes its bounds in B and C.

**What that leaves free.**

- **B and C:** free between rows, and free inside any row that does not use them. Rows written as they are leave them free for little of a stretch, and B is freer than C.
- **D and E:** free in any stretch of a routine that holds no F1 walk, and in a script between reads of the owner's base. Either way the caller's or owner's value must come back, so using them always costs a save and a restore.

### The region

There are two kinds, and only the second is a new structure.

**For B and C there is no region object.** The tracker's forward solver (track/walk.rs) already is the region. It carries what each register holds across the branches of a section, keeps at a join only what every way in holds (the meet, with `relations`), and forgets at every call, unseen label, relative jump's landing and unmodeled line. A value can be served from B only where the tracker proves that B holds it, so the region of a held byte is exactly the stretch over which the tracker's facts hold. That stretch is call-free by construction.

**For DE the region is explicit.** It needs a single place to save the caller's DE and a restore on every way out, so it is a set of instruction positions in one section with the following shape:

- **One entry point.** This is a position `p` where a stretch begins: the section's start, the instruction after a call, or a label the tracker treats as open. The region is every position reachable from `p` without crossing a barrier.
- **No way in from outside.** No position in the region is reachable from outside it except through `p`, so no back edge returns to `p`'s block above `p`.
- **Barriers.** A barrier is any of these:
  - a call, a restart, a return, `jp hl`, a jump out of the section, or the end of the section;
  - any line the table does not know, or an Opaque line;
  - any stack access: `push`, `pop`, `add sp`, `ld sp`, `ld hl, sp + e`. This matters most for the `pop hl` / `push hl` of `saved_hl` (code.rs), which reads the stack's top and would read the pushed DE instead;
  - any instruction that reads or writes D or E, other than the region's own.
- **The save and the restore.** `push de` goes at `p`, and `pop de` goes just before each barrier the region reaches.
- **Joins.** A join reached from outside the region ends it. The way into such a join must be a fall-through or an unconditional jump, with `pop de` placed before it. Otherwise the region drops the block that holds the conditional jump.
- **Relative jumps.** Nothing is inserted inside a relative jump's reach (`Code::reaches`). Today's `jr nc, @+3` / `inc h` pairs therefore never get a `pop` between them.

The whole of this region's text lies between two calls. That keeps the decision that no allocation spans a call (step 4 ▸ The open question).

### Plant, let the tracker prove, sweep

Every rewrite of a read is the tracker's, which is already fuzzed and reviewed. 4.6 adds only instructions whose effect liveness can check, and deletes what turns out unused:

1. **Plant**, before the tracker's walk. For bytes, insert `ld r, a` right after a frame-byte or temporary access (`ld a, [nn]`, `ld [nn], a`, `ldh a, [n]`, `ldh [n], a`), where r is dead there and a reuse of the byte follows in the stretch. For a pointer, insert the DE region's `push de`, DE's load from the pointer's cell, and each `pop de`. The rewrite of that cell's prologues (below) happens in the tracker, from a new fact.
2. **The tracker's walk**, unchanged in what it proves.
   - Its `drops` already turns `ld a, [x]` into `ld a, r` when any register holds `[x]`'s value number (walk.rs ▸ `drops`).
   - Its meet keeps `B = [x]` at a join where every way in planted or held it.
   - For DE, it gains one fact beside `ind`: DE holds the pointer in cell X at offset j, with X's form, flat or wide, and reach, as in 4.4's `At`. It also gains the rewrites that use that fact (▸ HL and DE).
3. **Dead temporary stores**, as now (sm83/temps.rs). A temporary store whose every read is now `ld a, r` becomes dead and is deleted.
4. **Sweep.** Delete every planted copy whose register is dead after the walk, using the liveness of B to E (below). Remove a DE region, with its push, load and pops, when nothing between the push and the pops reads D or E except the region's own load.
5. The jump rewrites (jumps.rs), as now.

**Soundness.**

- A copy planted where its register is dead in the original code changes nothing that code reads. Every original read of r after the plant is still preceded by its original write.
- Each new read is one the tracker proves holds the value.
- A planted copy that a second plant overwrites only costs the reuse it would have served.
- A sweep deletes only writes of dead registers.
- For DE, the push and the pops balance on every way through the region, because it has one entry and no stack access inside. Every way out restores the caller's DE.

### Which values get which register

- **Bytes.** Plant at an access only where a reuse of the same byte is reachable before a call. Choose r among B and C as follows:
  - r must be dead at the plant.
  - The first choice is a register the straight-line text does not write before the nearest reuse.
  - Among those, prefer the one whose next write is farthest. Ties go to B, since C is the store rows' scratch.
  - Overlaps are settled in text order. A later plant over a live earlier one just loses the earlier reuse; the tracker decides.

  `hold_pairs_model.py`'s greedy, pair by pair, gets the figures in ▸ Leaves.
- **Temporaries** get the same treatment as bytes. A temporary pays more: the reload saves 2 M, and the store goes once every read is served (3 M), against the 1 M copy.
- **The pointer in DE.** In a candidate region, score each pointer cell X as follows:
  - plus, for each X prologue after the first: its cost (10 M flat, 13 wide) minus an A1 from DE (5 M, or 2 for offset 0, plus 2 to 3 for the carry);
  - plus, for each byte copied from X to another pointer: about 17 M;
  - minus about 15 M for the push, the load and the pop.

  Hold the best X if its score is positive, and only one pointer per region. Prefer the source of copies, since `[de]` serves only loads and stores of A. The HL pointer stays ind.rs's as now.
- **D and E for bytes** (leaf 3): the same plant and choice, in a region with no pointer in DE, when the region's estimated byte saving beats its push and pop.

### Liveness of B to E across branches

- **Where it comes from.** Extend `sm83/live.rs ▸ Liveness` from (A, flags) to a register set: A, the flags, B, C, D and E. It is the same backward solver, at the table's exact reads and writes (`Effects::reads`/`writes`), and it already reads on through jumps to the section's labels and round loops. With 4.6's switches off, its answers for A and the flags must be exactly today's.
- **LIR block labels.** At an LIR block's label (`S<n>_B<m>`), B and C are dead, as A and the flags are now. That is patterns.md §1's existing contract that BC dies at every op boundary, not a new one. D and E pass through the label unchanged. A corpus test checks the contract: from every LIR block label in every example game and fixture program, on every path, the first instruction that touches B or C, before any call, return or jump out, writes it. Fresh labels (`L_318`) are not LIR labels, and a spawn's BC lives across one.

  > **Built otherwise (2026-11-27, step 4.6b, below):** at an LIR label `B` and `C` are dead to what a call, a return or a jump out reads, not to an instruction that reads them: the tracker serves a reload from `B` across a join, and the sweep must see that read.
- **Calls, returns and jumps out.** These read all four registers, conservatively. A call or restart kills B and C. A call also passes D and E unchanged, since the callee saves DE, though 4.6 never holds DE across one. A return reads D and E (callee-saved) and B and C (no contract). A jump out of the section, `jp hl` and the end read all.
- **Both spellings of a call alike.** The measuring build writes `call Far<r>` where the placed build writes `call r` (step 4.1). Any rule that told a call into compiled code from a call into the runtime would have to classify both spellings alike, or the two builds would plant differently and the plan's sizes would move. `jumps::prerelease_every_placed_section_keeps_its_measured_size` checks the result.

### Spills at region edges and calls

- **Bytes:** no spill at all. The byte stays in memory, which remains the truth: a frame store is never deleted, and a temporary store is deleted only by 4.3's liveness. A call simply ends what the tracker knows. The cost is the planted copies, 1 M and 1 byte each. Each served reload saves 3 M and 2 bytes (`ld a, [nn]` is 3 bytes, `ld a, r` one), so code shrinks where holding pays.
- **DE:** restore with `pop de` before every barrier. Inside a region the pointer's cell can change: a store to its bytes forgets the DE fact, just as `ind_stored` forgets `ind`. This rests on the same premise rv94-track recorded for `ind`, that pointer cells are frame slots that no pointer addresses.

### HL and DE: step, not swap

The SM83 has no `ex de, hl`. A swap costs 9 M (`push hl` / `ld h, d` / `ld l, e` / `pop de`), so 4.6 never swaps. The pointer in DE is reached in two ways.

- **Through HL, as an A1 from DE.** This is `ld h, d` / `ld a, e` / `add k` / `ld l, a`, 5 M, or `ld h, d` / `ld l, e` for offset 0, 2 M. Where X's form is wide or the offset is past the flat reach, add `jr nc, @+3` / `inc h`. This is the owner-base addressing every script already uses. The tracker's `a1_shortcut` already steps L when H = D and L = E + j, so once DE holds X, X's prologues become A1s and the existing shortcut covers consecutive accesses. A1 with the carry is new to the tracker: today the `jr nc` landing resets it. It needs the same `handled` landing treatment `ind::rewrite` gives a wide prologue. Use this form for any access that needs `[hl]`: a store of a register other than A, ALU on memory, `ld [hl], n`, or a read-modify-write.
- **Directly through `[de]`, leaving HL on the other pointer.** For `ld a, [hl]` or a store of A through X's prologue, step DE to X + k and use `ld a, [de]` or `ld [de], a`. The steps are:
  - `inc e` or `dec e`, 1 M, for up to three, only within the flat reach (4.4's `At::reach` rule);
  - `inc de` or `dec de`, 2 M, for a wide form or past the reach;
  - `ld a, e` / `add n` / `ld e, a`, 4 M, flat, with the carry pair added for wide. This clobbers A, so a store of A first keeps it in C, as S2 does.

  HL keeps its pointer fact, so the other pointer's next prologue becomes 4.4's re-offset step. That makes the copy `t.f = inst.f` about 6 to 9 M a byte (`ld a, [de]`, `ld [hl], a` or `ld [hl+], a`, and a step on each side) against the 30 M it costs now.
- **Loading DE at the region's entry.** If HL is not holding a pointer the tracker would keep, use `ld hl, X` / `ld a, [hl+]` / `ld d, [hl]` / `ld e, a` (8 M). Otherwise use `ld a, [X]` / `ld e, a` / `ld a, [X + 1]` / `ld d, a` (10 M), which leaves HL alone. With leaf 4.7, a callee whose first pointer argument arrives in HL can fill DE by `ld d, h` / `ld e, l` (2 M).

  > **Built otherwise (2026-11-27, step 4.6a, below):** the region begins right after X's first prologue in it, where `HL` already holds X's pointee plus k, so `DE` is loaded by `ld d, h` / `ld e, l` (2 M) and holds X at offset k.

### How it composes

- **The tracker** (track.rs, track/walk.rs, track/ind.rs, track/meet.rs).
  - Planting changes the tracker's input, not its rules, except for two new pieces: the DE fact and the rewrites that use it, and the A1-with-carry landing.
  - The DE fact joins at a meet as `At::join` does for `ind`.
  - The tracker's comment "DE is always the base of an owner's record in work RAM" becomes "DE is a record base". That is still sound for `Place::Rec`, which compares H to D's value number at the last label. A held pointer points into work RAM or ROM, never the temporaries: K2 (calls.rs ▸ `addr`) refuses a Tmp, so `Rec` still need not alias `Hram`. A test should pin that.
  - `drops` picks the first register holding the value, B first, so a held byte is served from B or C ahead of H or L.
- **The selection rules** (4.2) are rows, so they shape what planting sees.
  - `compare_in_c` and the store rows write C, which liveness sees.
  - `const_store` writes `ld [hl], n`. Through a DE-held pointer that is `ld a, n` / `ld [de], a` (4 M) when HL should stay, or an A1 then `ld [hl], n`.
  - `a_holds` is unaffected.
  - A later selection step could let rows take a held register as an operand (`add b` for `ld c, a` / … / `add c`). That is the tiling question in ▸ Open questions, not 4.6.
- **sm83/temps.rs** runs after the walk as now and deletes the stores that held temporaries leave dead. Its rule that an access through BC, DE or HL reads all twelve bytes also covers the new `[de]` accesses. That is sound; it costs at most what 4.3 measured for the pointer rule (39 M on the tick).
  - The tracker's `Place::Hram` compares temporaries by name. 4.3 found that `hT0 + 8` is `hWide`, so leaf 2 relies more on that spelling being unique per byte. Check that no emitted section writes one byte under two names (no `Tmp` index reaches 8 today), or make `Place::Hram` resolve `temp_byte`.
- **The jump rewrites** (jumps.rs, thread, layout, relax) run after the sweep and keep every label's ways in, so a region's balance survives them:
  - A conditional exit's `pop de` sits at the start of a block whose every way in is in the region. That block's first instruction is then no jump, so threading never jumps past the `pop`.
  - Layout moves a run with its `pop de` inside it.
  - Relax only shrinks.
- **The bank plan** (step 4.1's rule). Planting and the DE region change sizes, so they read only their own section's text. Calls are barriers whatever they name, so `call Far<r>` and `call r` give the same choices (above).
- **Leaf 4.7** (`waj8Ce`, the first pointer argument in HL) is not designed here.
  - It makes HL live at a call. B to E are not affected, and the region's `pop de` before the call does not touch HL.
  - A callee that receives its pointer in HL and alternates it with another can hold it in DE from entry at 2 M.
  - Its savings and leaf 1's overlap on the same pointers (`t`, `inst`, `part` down perform → begin → strike → sing). Measure 4.7 after leaf 1.

### The return-and-jump question (decision fPnNpj)

4.6's liveness meets the same question as fPnNpj. fPnNpj asks whether the temporaries may be assumed dead at a return or a jump into another section. 4.6 asks whether B and C may be assumed dead at a return from a compiled routine, at a call into one, and at a jump out of the section. Without that contract, a copy can be planted only where the original code writes the register again before the stretch's end. With it, more spans qualify. `hold_pairs_model.py` puts the difference (`--strict` against without it) at about 170 M on the tick (B and C: 267 against 437) and 44 M on coin8 (310 against 354). A second share rides on fPnNpj itself: a temporary served from B is deleted only if no call or return follows its last read before an overwrite. That share is up to 150 M of leaf 2's tick figure and 159 of coin8's.

This design changes fPnNpj's options, not its answer:

- **Under (a), a ruling.** The same sentence could name B and C beside the temporaries. Compiled routines return through memory (`Term::Return` is a bare `ret`), and their parameters live in frames, so it is plausible. But pass 4 would break it at calls: register arguments are 4.7's HL now and maybe BC later. So a ruling would have to say "except a callee's argument registers".
- **Under (b), callee summaries.** One summary over the section's text can carry, per routine, which temporaries and which of B to E it reads before writing, and later whether it reads HL (4.7). That makes (b) cheaper than it looked for temporaries alone.

Leaf 2 does not wait on the decision. It builds with §1's contract at LIR block labels and conservative calls, returns and exits, and records the contract's figure on fPnNpj.

> **Measured (2026-11-27, step 4.6b, below):** taking `B` and `C` dead at returns and jumps out changes neither the tick nor coin8 (the display-off tick by 6 M), against the replay's 170 and 44. The figure is on leaf waj8Ce, not fPnNpj, whose ruling does not cover `B` and `C`.

### Switches

These go in track.rs ▸ `Switches`, each on in `DEFAULT` only once measured, off in `OFF`, and named in `crates/ldh/examples/track_probe.rs` and `scripts/track_fuzz.py`:

- `hold_de` (`hold-de`, leaf 1): the DE region and its rewrites.
- `hold_bytes` (`hold-bytes`, leaf 2): planting in B and C, and the sweep.
- `hold_de_bytes` (`hold-de-bytes`, leaf 3).
- `shift_regs` (leaf 4): a row (arith.rs ▸ `shift`), like 4.2's selection switches, so the fuzzer does not reach it.

With all four off, every frozen emitted-asm hash must match main's. The extended liveness must change no answer for A and the flags.

### How to test it

- **Red-first text cases** in `crates/ldh/tests/it/` (a new `track_hold.rs`, a module of `tests/it/main.rs`). Each refusal also asserts a rewrite beside it, as `jumps.rs` does.
  - DE: a five-field copy between two pointers becomes `ld a, [de]` / `ld [hl], a` with one push and one pop. A call in the middle puts the `pop` before the call. A `saved_hl` (`pop hl` / `push hl`) inside forms no region. So does a way into a later block from outside, and a back edge to the entry. A read of D or E (`ld h, d` of the owner) ends the region before it. A wide pointer steps DE by `inc de`, and a flat one by `inc e` only within its reach. A store to the cell forgets DE. A region whose DE nothing reads is swept away.
  - Bytes: a reload after both branches loaded the byte becomes `ld a, b`, and one where a branch did not stays. No copy where B is live, meaning read later before any write. An unused copy is swept. A temporary stored, held and read becomes `ld b, a` / `ld a, b` with the store deleted. No plant inside a `jr nc, @+3` reach.
  - Liveness: B and C dead at an LIR label and not at a fresh one. A call kills B and C. A return reads D and E.
- **Corpus tests** (warm, around the shared builds):
  - the B and C contract at LIR labels (above);
  - no routine reads D or E before writing them except through `push de`;
  - with the switches off, every frozen hash is main's.
- **The fuzzer** (`scripts/track_fuzz.py` with `track_probe`). The generator gains reads and writes of B, C, D and E, `[de]` loads and stores, DE-loaded pointers, `push`/`pop` pairs including `pop hl` / `push hl`, and LIR labels that clobber B and C. Generated code must respect the label contract, or a read there counts as soft. The model must check the stack's balance and that the caller's DE comes back. Run 3,000 programs under each switch alone and with the others. The mutants it must catch, each run before the fix:
  - planting where the register is live;
  - a region with a second way in;
  - one exit without its `pop`;
  - `inc e` past a page;
  - the DE fact surviving a store to its cell.
- **Oracle smokes** in `crates/ldh-oracle/tests/it/gb_hold.rs`. The warm smoke covers pointer copies between two records through `inout` parameters, two pointers alternating in a loop and across `if`/`else`, frame bytes reloaded across branches, and temporaries read back, all agreeing with the interpreter with every switch on. Every other test in the module is born `prerelease_`, including `prerelease_every_hold_off_agrees_with_the_interpreter`. Each leaf also runs the pre-release tests of the oracle modules it touches (`gb_track*`, `gb_select`, `gb_jumps`, `copy_loops`, `pool_args`, the `for_*` modules, `lang_pool_chains`) and the bank modules (`jumps::prerelease_every_placed_section_keeps_its_measured_size`, `banks_plan`, `walk_banks`).
- **Measured** as steps 4.1 to 4.5 were: both songs by `rom_ticks.py ticks` and `steps`, coin8 and the other scenarios by `r7_figures.py`, the display-off pins, and the trace's candidate counts before and after.

### Leaves and estimated savings

| leaf | tick (19,307) | coin8 (10,065) | from |
|---|---|---|---|
| 1. a second pointer in DE | about 500 (strike 324, begin 88, sing 81, pulse and noise 15) | 0 | `python3 -I scripts/hold_de_model.py T.json` (`C.json` for coin8): 849 M of re-prologues and 600 M of copies, less A1s, steps and 15 M a region |
| 2. liveness of B to E; bytes and temporaries in B and C | 205 to 437 | 281 to 354 | `python3 -I scripts/hold_pairs_model.py T.json --regs bc`, with `--strict --straight`, `--straight`, `--strict` and neither (`C.json` for coin8): 205 counts straight-line spans without a contract at exits, 315 straight with one, 267 every span without, and 437 every span with (coin8 281, 307, 310, 354). Each includes the temporary stores that go: song 72 of the 205 and 150 of the 437, coin8 135 of the 281 and 159 of the 354. Those stores go only if 4.3's liveness finds them dead. A call or return after the last read keeps a store live unless the byte is overwritten first, so that part also rides on fPnNpj. Without it, coin8's figure is about 145 to 195 |
| 3. bytes in D and E where no pointer holds DE | 109 to 244 more | 144 to 203 more | the same with `--regs bcde`, less `--regs bc`, after 7 M a region. On the tick it overlaps leaf 1 in strike, begin and sing |
| 4. two-byte shifts of up to three bits in B and C | 0 to 50 | 100 to 150 (uncertain) | `python3 -I scripts/shift_model.py C.json` (`T.json` for the tick): on coin8, 19 runs of `>> 3` on a two-byte place (platformer.touch, move_x, move_y, solid_at, Walker) cost 32 M in memory and 32 in B and C alone, since `shift`'s register form loads and stores the value (arith.rs, Errata 71: already used past 3 bits). It gains only where the tracker serves those loads and the next op's reload, about 7 M a run. Step 4's 228 M left out the load and the store |

Step 4's leaf 6, about 550 M, holds at about 500. Its leaf 7, 1,000 to 1,500 on the tick and 900 to 1,350 on coin8, comes to about 300 to 700 on the tick and 425 to 560 on coin8 with leaves 2 and 3, plus leaf 4. Leaves 1 to 3 together come to about 800 to 1,180 M on the tick and 425 to 560 on coin8. Leaf 4.7's 300 to 450 overlaps leaf 1. The tick would land at about 17,700 to 18,500. Whether it fits the frame depends on the across-a-jump share that survives the meet, which only the build can measure.

**The order.**

- Leaf 1 first. It builds the explicit region, which leaf 3 reuses, and needs no new liveness: it saves and restores DE.
- Leaf 2 builds the liveness of B to E, planting and the sweep. It comes after leaf 1, because both change track/ind.rs and track/walk.rs.
- Leaf 3 waits on both, and is worth building only if leaf 2's measurement shows the bytes still left after B and C.
- Leaf 4 is a row in arith.rs, independent. Measure it after leaf 2 as well as alone, since what it gains comes through the tracker.

Leaves 1 and 2 span the tracker's rules, so they get Opus builders and review at each landing. Leaf 4 can go to a Sonnet builder.

Not yet imported. The main thread imports this block under `IdDPyd` (`job import --parent IdDPyd`) after its review; from then on the tracker is the plan.

```yaml
tasks:
  - title: "Step 4.6a: hold a second pointer in DE within a call-free region"
    ref: hold-de
    desc: |
      Why: on the music app's worst note-start tick (19,307 M against the 17,556 M frame, main at 67ca7be8), 73 pointer prologues (849 M) reload a pointer another pointer took HL from, and 20 byte copies between two pointers (`t.env = inst.env` in std.sequencer.strike) cost 30 M a byte. Holding the second pointer in DE saves about 500 M on that tick (strike 324, begin 88, sing 81), nothing on coin8. Design: project/2026-11-27-typed-backend-design.md ▸ Step 4.6 (▸ The region, ▸ HL and DE, ▸ Plant, let the tracker prove, sweep).

      What: behind `Switches::hold_de`, a pass before the tracker's walk picks, per call-free region of a bank-1 section, at most one pointer cell X worth holding (its re-prologues and copies against about 15 M for push, load and pop). It plants `push de`, DE's load from X, and `pop de` before every barrier. The tracker gains a fact that DE holds X at offset j, with X's form and reach as 4.4's `At`, joined at a meet like `ind`. It also gains two rewrites: X's prologues as A1 from DE (with the carry form for a wide pointer, and its `jr nc, @+3` landing handled as `ind::rewrite` handles a wide prologue), and loads or stores of A through X as `ld a, [de]` / `ld [de], a` after stepping DE, leaving HL on the other pointer so 4.4's re-offset steps it. A region whose DE nothing reads is swept away after the walk.

      Already decided: no allocation across a call; a call ends every region (design note ▸ Step 4 ▸ The open question). DE is the caller's or owner's base and callee-saved (patterns.md §1), so it is always saved and restored; it is never held across a call even though callees preserve it. Size choices read only the section's own text (Step 4.1's rule).

      The region (the design's definition): one entry point (the section's start, after a call, or an open label), everything reachable from it without crossing a barrier, and no way in from outside except through the entry. Barriers are calls, restarts, returns, `jp hl`, jumps out, unknown or Opaque lines, any stack access (`push`, `pop`, `add sp`, `ld sp`, `ld hl, sp + e`; above all `saved_hl`'s `pop hl` / `push hl`, which reads the stack's top), and any read or write of D or E other than the region's own. A join reached from outside ends the region by a fall-through or unconditional jump with `pop de` before it. Nothing goes inside a relative jump's reach.

      Seams: crates/ldh-gb/src/track.rs (`Switches`, `State`), track/ind.rs (`At`, `rewrite`), track/walk.rs, track/meet.rs, sm83/blocks.rs (`Code`, `reaches`), crates/ldh/examples/track_probe.rs, scripts/track_fuzz.py. Five reviews of steps 4.2 to 4.5 landed fixes in these files; build against the interfaces.

      Out of scope: bytes and temporaries (4.6b), D and E for bytes (4.6c), the first pointer argument in HL (waj8Ce).

      Risks: stack balance on every way through a region; DE's fact surviving a store to X's cell (forget it, as `ind_stored` does); the tracker's "DE is the owner's base" premise, now "a record base" (a held pointer never points at the temporaries: K2 refuses a Tmp; pin it with a test); the bank plan's measured sizes (`jumps::prerelease_every_placed_section_keeps_its_measured_size`).
    criteria:
      - "Red-first text cases in crates/ldh/tests/it/track_hold.rs cover the copy, a call mid-region, saved_hl, a second way in, a back edge to the entry, a read of D or E, wide and flat steps of DE, a store to the cell and the sweep, each failing before the code and with the switch off"
      - "scripts/track_fuzz.py, with DE pointers, [de] accesses and push/pop pairs in its generator and a model that checks the stack and the caller's DE, finds no hard mismatch in 3,000 programs under hold-de alone and with the default switches, and catches the second-way-in, missing-pop and step-past-a-page mutants"
      - "crates/ldh-oracle/tests/it/gb_hold.rs's smoke agrees with the interpreter with hold_de on, and the touched oracle modules' and bank modules' pre-release tests pass with LDH_GBCLI set"
      - "The worst note-start tick (both songs) and coin8 are measured with hold_de off and on and recorded in the design note; with it off every frozen emitted-asm hash is main's"
  - title: "Step 4.6b: liveness of B to E, and bytes and temporaries held in B and C"
    ref: hold-bytes
    blockedBy: [hold-de]
    desc: |
      Why: on the worst note-start tick 216 frame-byte loads reload a byte the same run loaded or stored since its last call (864 M; 119 across a taken jump) and 166 temporaries are read back before a call; coin8 has 216 and 119. Holding them in B or C saves about 205 to 437 M on the tick and 281 to 354 on coin8 by a replay of the traces. That is far below step 4's 900 to 1,350 for coin8, because the rows write C in nearly every store and B and C in compares and arithmetic. Design: project/2026-11-27-typed-backend-design.md ▸ Step 4.6 (▸ Liveness of B to E, ▸ Which values get which register, ▸ Plant, let the tracker prove, sweep).

      What: (1) sm83/live.rs's `Liveness` extended from A and the flags to a register set (A, flags, B, C, D, E), at the table's exact reads and writes, with A's and the flags' answers unchanged. B and C are dead at an LIR block's label (patterns.md §1's existing contract, as A and the flags are now), D and E pass, and calls, returns and jumps out read all. (2) Behind `Switches::hold_bytes`, a plant before the walk: `ld r, a` after a frame-byte or temporary access with a reuse ahead in the stretch, r in B or C dead there, preferring one the straight-line text does not write before the reuse, then the farthest next write, then B. (3) The tracker serves the reuses as it already does (walk.rs ▸ `drops`). (4) Step 4.3's dead-temporary pass deletes the stores left dead. (5) A sweep deletes every planted copy whose register is dead after the walk.

      Already decided: a call ends what is held; memory stays the truth, and no frame store is deleted. With the switch off, output is byte-identical to main's.

      Seams: crates/ldh-gb/src/sm83/live.rs, track.rs, track/walk.rs, sm83/temps.rs (its position in `run_in`), track_probe and track_fuzz.py. Calls must be classified alike whether written `call Far<r>` (the measuring build) or `call r` (the placed build).

      Open question, not this leaf's to decide: whether B and C may be assumed dead at a return, a call into compiled code and a jump out (about 170 M on the tick and 44 on coin8). It is decision fPnNpj's question in another form; build without it, and record the figure on fPnNpj.

      Risks: the label contract must hold in every program (a corpus test); the tracker's `Place::Hram` compares temporaries by name (`hT0 + 8` is `hWide`), so check that no section spells one byte two ways, or resolve it; across a join the meet keeps a held byte only when every way in holds it, so the across-a-jump share is an upper bound (step 4.4 lost all of its own to this); and up to 150 M of the tick's figure (159 of coin8's) is temporary stores that go only if 4.3's liveness finds them dead, which a call or return after the last read prevents unless the byte is overwritten first.
    criteria:
      - "Red-first text cases cover a reload after both branches, a reload where one branch did not load, a live B, the sweep, a held temporary whose store goes, and no plant inside a relative jump's reach; liveness unit cases cover an LIR label, a fresh label, a call and a return"
      - "A warm corpus test shows that, from every LIR block label of every example game and fixture program, the first instruction touching B or C before a call, return or jump out writes it"
      - "scripts/track_fuzz.py, with B to E reads and writes and LIR labels in its generator, finds no hard mismatch in 3,000 programs under hold-bytes alone and with the default switches, and catches the plant-where-live mutant"
      - "gb_hold's smoke still agrees with hold_bytes on; the tick, both songs and coin8 are measured off and on and recorded, with the contract's would-be figure noted on fPnNpj"
  - title: "Step 4.6c: bytes held in D and E where no pointer holds DE (build only if 4.6b's measurement shows the bytes are still there)"
    ref: hold-de-bytes
    blockedBy: [hold-de, hold-bytes]
    desc: |
      Why: D and E are untouched by every routine on both traced ticks, so they can hold two more bytes in a region where 4.6a holds no pointer, at push de / pop de (7 M) a region run. The replay puts it at about 109 to 244 M more on the note-start tick (overlapping 4.6a in std.sequencer's strike, begin and sing) and 144 to 203 more on coin8, which holds no pointers. Design: project/2026-11-27-typed-backend-design.md ▸ Step 4.6.

      What: behind `Switches::hold_de_bytes`, 4.6b's plant extended to D and E inside 4.6a's region, chosen when the region's estimated byte saving beats its 7 M. Measure first: if 4.6b's build shows the bytes left after B and C are fewer than the replay says, close this leaf to project/backlog.md with the figure.

      Seams: 4.6a's region and 4.6b's plant and sweep; no new liveness.

      Risks: as 4.6a's (stack balance, the caller's DE), and choosing between a pointer and two bytes in one region.
    criteria:
      - "Red-first text cases and the fuzzer (hold-de-bytes alone and with the defaults, 3,000 programs) pass, and gb_hold's smoke agrees with the interpreter with the switch on"
      - "The tick, both songs and coin8 are measured off and on and recorded in the design note, or the leaf is parked in project/backlog.md with the measurement that parked it"
  - title: "Step 4.6d: shift a two-byte place by up to three bits in B and C"
    ref: shift-regs
    desc: |
      Why: coin8's tick runs 19 two-byte `>> 3` shifts in memory (`sra [hl]` / `dec l` / `rr [hl]` / `inc l`, 4 M a shift) in platformer.touch, move_x, move_y, solid_at and Walker; the note-start tick runs 122 shifts on `[hl]`, mostly one-byte ones and music.ldh `high`'s three-byte shifts. arith.rs ▸ `shift` already shifts in B and C past three bits (Errata 71). At three bits the register form costs the same as memory on its own (32 M), and it gains only where the tracker serves the loads and the next op's reload of the result, about 7 M a run: perhaps 100 to 150 M on coin8 and up to 50 on the tick. Step 4's 228 M figure left out the load and the store. Design: project/2026-11-27-typed-backend-design.md ▸ Step 4.6 ▸ Leaves.

      What: behind `Switches::shift_regs`, `shift`'s register form for a two-byte place of one to three bits, measured alone and with 4.6b on. Keep the switch on only if it pays on a measured tick.

      Seams: crates/ldh-gb/src/arith.rs ▸ `shift`; a row, so the oracle and emitted-asm tests cover it and the fuzzer does not reach it.

      Out of scope: fusing the shift with the op that computed its operand (selection by tiling, design note ▸ Open questions).
    criteria:
      - "Red-first emitted-asm tests show the register form for one to three bits with the switch on and the memory form with it off, and an oracle smoke for signed and unsigned shifts of two-byte places agrees with the interpreter"
      - "coin8 and the note-start tick are measured off and on (alone and with hold_bytes) and recorded in the design note, with the switch's default set by the measurement"
```

## 2026-11-27 — Step 4.6a: a second pointer held in DE (leaf apJsSU)

**Headline.** Built behind `Switches::hold_de`, on in `DEFAULT`. On the worst note-start tick of the 4/8/4/2 song it saves 290 M (19,307 → 19,017), and 290 M on the 1/1/1/1 song (19,330 → 19,040). coin8 and every other R7 scenario are unchanged. The held code saves about 360 M on that tick. 72 M of that goes back to trampolines, because the music ROM's bank plan placed three routines differently once the code shrank. The same repacking costs every ordinary tick of the 4/8/4/2 song about 117 M, so its mean rises from 12,341 to 12,467. The main thread should weigh that cost before keeping the default (▸ What it says).

**What landed** (crates/ldh-gb/src/track/region.rs, sweep.rs and hold.rs; the `DE` fact in track.rs ▸ `State`, its join in meet.rs). It follows ▸ Step 4.6 above, with these differences:

- **The entry.** A region begins right after the first prologue for the cell X it holds, where `HL` is already X's pointee plus k. So the load is `push de` / `ld d, h` / `ld e, l` (6 M with the pop's 3, so 9 M a region), not the 8 to 10 M load before it. `ld e, l` while `ind` holds `HL` gives the tracker the `DE` fact: the same pointer, offset, form and reach (track.rs ▸ `ld`, hold.rs ▸ `de_from_hl`).
- **The region.** It is the design's region, with block-level rules:
  - A block belongs to it when every way in comes from the region's own blocks and its label is not open.
  - A jump back to the block the region begins in forms no region.
  - A conditional jump with one way in the region and one out takes both out, with `pop de` before the jump (`pop` leaves the flags).
  - `pop de` goes before each barrier, before a jump that leaves, and at a fall into a block outside.
  - Positions inside a relative jump's span are refused. Its landing is allowed, since both ways then run what is inserted there.
- **The rewrites** (hold.rs). They apply where `DE` holds X and `HL` does not:
  - X's prologue and a following `ld a, [hl]` become a step of `DE` and `ld a, [de]`.
  - X's prologue and a following `ld [hl], b` or `ld [hl], c` become a step, `ld a, c` and `ld [de], a`. The `ld a, c` is dropped where `A` already holds the value and the step leaves `A` alone.
  - Each needs `HL`, the flags (and for a store, `A`) dead after the access. Where the step moves `DE`, `D` and `E` must also be dead in the planted text, by a forward search to the region's `pop de` (region.rs ▸ `dead`).
  - Any other prologue of X becomes an A1 from `DE`. Where `DE` is at X's first byte, that A1 is the prologue's own arithmetic, flags and `A` included. Where `DE` has moved, it is `ld h, d` / `ld l, e` and ind.rs's step from there, and only where that saves at least 4 M by the table's costs.
  - Steps of `DE` follow ind.rs's rules: `inc e` / `dec e` where the flat form promises the pointee's page, else `inc de` / `dec de` up to three, else `ld a, e` / `add n` / `ld e, a` with `jr nc, @+3` / `inc d` where the pointee may cross a page.
- **Scoring by what the tracker did** (track.rs ▸ `held`, sweep.rs ▸ `paying`). The plant's score is a static guess, and on the song it was wrong: begin's region scored about 100 M because the guess counts a join as losing `HL`, which the meet keeps, and it saved 10. So every planted region gets a first walk. A region is kept only where its reads through `DE`, in blocks that every way through the region passes, pay for its 9 M. Those reads are counted at 17 M a byte through `[de]` and 5 M an A1. Then the plant and walk run again with the regions that paid. The sweep after it deletes any region whose `DE` nothing read.
- **A finding on the tracker.** It forgot everything at every wide prologue it kept, because stepping `jr nc, @+3` resets the state (track.rs ▸ `step`), and only the step 4.4 rewrite follows that jump as `ind::follow` does. With `hold_de` on, a kept prologue is followed too, so only `H` is forgotten. With it off, the behavior is main's. Without this, the `DE` fact died at the first wide prologue after the entry.
- **A finding on the blocks.** A label within three instructions of a `jr nc, @+3` counts as tainted (blocks.rs ▸ `build`'s reach by instruction count, not the placed landing), so it is open: the tracker forgets there and no region crosses it.
- **The premise.** "DE is the owner's base" is now "DE is a record's base" (track.rs's doc). `gb_hold::k2_refuses_the_address_of_a_temporary` pins the reason that still holds: K2 (calls.rs ▸ `addr`) refuses to take a temporary's address.

**Tests.**

- **Text cases, red first** (`crates/ldh/tests/it/track_hold.rs`, 11 cases). All ten written before the code failed. They cover:
  - the copy;
  - a call mid-region;
  - `saved_hl`;
  - a second way in;
  - a back edge to the entry;
  - a read of D and of E;
  - wide and flat steps of `DE`, near and far;
  - a store to the cell;
  - the sweep (the meet off, and a store right after the entry);
  - the A1 from `DE`.

  The eleventh case, a region whose one A1 does not pay while two do, was written after the paying step. A mutant that skips the second plant turns it red.
- **The fuzzer** (`scripts/track_fuzz.py`, `crates/ldh/examples/track_probe.rs` switch `hold-de`, and `default,hold-de` for the default plus one).
  - The generator now writes byte copies between two pointers (with calls, reads of D or E, stores to the source's cell, `inc [hl]`, `push hl` / `pop hl` and `@+3` skips between), F1's walk (`push de` … `pop de`), F1's `pop hl` / `push hl`, and reads and writes of D, E and `[de]`.
  - The model keeps a stack. A return with the stack pointer anywhere but where it began is a hard mismatch, and the stack's page is left out of the memory comparison.
  - On the final code, 3,000 programs gave no hard mismatch under each of hold-de (seed 4631), default (4632; the default has the switch on), all (4633), meet+loops+relations+reoffset+live+hold-de (4634), hold-de+temps+layout+thread+relax (4635) and off (4636). About two thirds of the outputs read through `[de]`.
  - Four mutants were caught, 2,000 programs each under default plus hold-de, before the paying step: a second way in, 602 hard (seed 4611); a jump exit without its pop, 665 (4612); `inc e` past a page, 198 (4613); `DE` surviving a store to its cell, 96 (4614).
- **The oracle** (`crates/ldh-oracle/tests/it/gb_hold.rs`). Seven `Voice`s and seven `Inst`s of 41 bytes, so each array crosses a page inside some 40-byte envelope, are copied and alternated through `inout` parameters across `if`/`else` and a loop, beside two small records.
  - The warm smoke agrees with the interpreter with the switch on. The `inc e`-past-a-page mutant makes it diverge; with records that did not cross a page, a first version did not.
  - Also warm: the copy goes through `[de]` with the switch on and not off, and the K2 pin.
  - `prerelease_every_hold_off_agrees_with_the_interpreter` covers the switch off.
- **Pre-release, with `LDH_GBCLI` set.** These pass:
  - ldh-oracle's `-- --ignored gb_ banks_rom:: banks_plan:: walk_banks:: placed_procs:: map_banks:: copy_loops:: pool_args:: for_snapshots:: for_tables:: lang_pool_chains::` (121 tests);
  - ldh's `-- --ignored jumps:: track_ banks:: driver_banks::` and the music modules' pre-release tests.

  `music_ticks_rom`'s two red probes, which assert no lagging frame, still fail as on main.

**Measured.** Each configuration is a build of `ldh` with `Switches::DEFAULT.hold_de` set; with it off, the emitted text is main's (all 71 frozen hashes matched main's file, frozen with `LDH_FREEZE_ASM_HASHES` to a scratch path). The songs are `python3 -I scripts/music_song.py DIR 4 8 4 2` and `… 1 1 1 1`, built by `target/debug/ldh build DIR --out OUT/music.gb` and read with `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5` (`--series` for the note ticks). The shipped app is `ldh build crates/ldh-interp/tests/it/music_app`. coin8 comes from `LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I -B scripts/r7_figures.py W`. The worst tick is traced by `python3 -I scripts/tick_shapes.py OUT/music.gb --from F --json T.json` (F 301 off, 303 on, the same note tick a tick later in the window), and modeled by `python3 -I scripts/hold_de_model.py T.json`. Routines' costs over the run come from `python3 -I scripts/rom_ticks.py profile OUT/music.gb TICKS`. gbcli is 0.2.0.

| hold_de | 4/8/4/2 worst (M) | its note ticks | mean | p90 | over a frame | 1/1/1/1 worst | mean | p90 | app worst | app mean | coin8 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| off (main) | 19,307 | 19,307 / 19,209 / 17,055 / 17,057 | 12,341 | 12,954 | 4 of 296 | 19,330 | 13,271 | 18,522 | 14,580 | 13,253 | 10,065 |
| on | 19,017 | 19,017 / 18,919 / 16,855 / 16,857 | 12,467 | 13,055 | 5 of 295 | 19,040 | 13,298 | 18,232 | 14,652 | 13,302 | 10,065 |

On the worst tick, by routine (own M), off → on:

| routine | off → on (M) |
|---|---|
| sequencer.strike | 1,908 → 1,588 (the model said 324) |
| sequencer.sing | 1,797 → 1,782 (model 81) |
| sound.pulse | 1,052 → 1,034 |
| sequencer.begin | 1,917 → 1,917 (model 88) |
| the trampolines | 360 → 432 |

Prologues there fell from 2,090 M to 1,432, and the model's 508 M is now 126 (begin 88, strike 33, sing 5). The fifth tick over a frame is the 300-frame window holding one more note tick, its phase a tick later; every note tick is cheaper.

The other R7 scenarios with it on are main's: run-jump 8,678, stand 7,202, ceiling 8,742, goto 8,085, the display-off tick 11,674. The platformer's display-off pin (`measure_display_off.rs`, `--passes none`) moved from 16,931 to 16,923, and tick 1 stayed at 12,510. Five of the 71 frozen emitted-asm hashes moved and were re-frozen, with their asm text's length changing as follows:

| example | asm text (characters) |
|---|---|
| rogue | −209 |
| rpg | −93 |
| shmup | −875 |
| sokoban | −668 |
| haiku-rogue | +19 |

The music ROM is two banks smaller (its last ROMX bank 9 → 7). 1,022 stores and 52 loads go through `[de]`, most of them in the record copies of `tap_in`, `play_in`, `take_out` and `sit_out` (4,165 → 1,377 bytes, 4,541 → 1,753, 4,068 → 1,280, 4,113 → 1,321).

**What it says.**

- **Short of the estimate.** About 360 M of code saving against the replay's 500. strike's copies are all served; begin's 88 is not. As with step 4.4, the replay counts the path that ran, and begin's re-prologues sit across joins where some way in does not hold the pointer.
- **The mean rises, all from the bank plan.** The 4/8/4/2 song's mean rose 126 M and the app's 49 M. Per call, no routine outside the note path changed beyond the profile's rounding. The whole difference is calls through Far trampolines (+79 M a tick on the song, +48 on the app).
  - The cause is bank_plan.rs's placement. Banked routines first-fit by size, before the scene buckets, with no thought for their callers.
  - With main's sizes, `watch` and `paint_columns` sat in bank 2 with `paint_some`, and Stage in bank 5. With the four copy routines 2.8 KB smaller each, Stage, `watch` and `paint_columns` share bank 3 and `paint_some` stays in 2.
  - So the calls that cross banks changed: Stage to `paint_some` and `paint_some` to `paint_columns`, where before it was Stage to `watch` and to `paint_some`. Any change to code size can flip this either way.
  - Placing a banked routine beside its hottest caller would make the figure stable. That is the plan's leaf to file, not this one's.
- **The default is on.** The worst tick, which step 4 aims at, falls 290 M on both songs, and nothing is worse per call. The 49 to 126 M a tick of placement is the cost; it is a one-line switch and a re-freeze of five hashes and one pin to undo.
- **Not done.** Liveness of B to E and the bytes in B and C (4.6b), D and E for bytes (4.6c), and the first pointer argument in `HL` (waj8Ce). The rest of begin's figure would need a per-way offset at its joins, as step 4.4 found.
## 2026-11-27 — Step 4.6d: two-byte shifts of three bits in B and C (leaf BzqakT)

`Switches::shift_regs` (on in DEFAULT, off in OFF) makes arith.rs ▸ `shift` use its register form (Errata 71: load both bytes into `B` and `C`, shift there, store) for a flat two-byte place shifted by exactly three bits. Only `Op::Shift` reaches it (code.rs); `shift_by`, one-byte and three-byte places and non-flat places are unchanged. gb_shifts.rs checks the emitted text on and off and runs signed and unsigned `i16`/`u16` shifts, left and right, one to three bits, across byte carries and negative values, against the interpreter (the memory-form run is `prerelease_`).

**The brief's one-to-three-bit range lost on the tick, so the switch covers three bits only.** Measured with `Switches::DEFAULT.shift_regs` set to each value and `cargo build --bin ldh` between runs, on main at 553c782a (the note-start tick: `python3 -I scripts/music_song.py DIR 4 8 4 2`, `target/debug/ldh build DIR --out OUT/music.gb`, `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5`; coin8: `LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I -B scripts/r7_figures.py W`; gbcli 0.2.0), in M-cycles:

| configuration | tick worst | tick mean | coin8 worst | display-off tick |
|---|---|---|---|---|
| off | 19,307 | 12,341 | 10,065 | 11,674 |
| on, one to three bits | 19,323 | 12,339 | 9,994 | 11,590 |
| on, three bits only (shipped) | 19,307 | 12,341 | 9,994 | 11,590 |

At one and two bits the register form's four loads and two stores outweigh its saving over the memory form's walk, and the tick's two-byte one- and two-bit shifts cost it 16 M (the cause is inferred from the three-bit variant's removing the loss, not traced); the three-bit form ties on its own and wins where the tracker serves the loads. Three bits only: coin8 -71 M (0.7%), the tick unchanged. That is below the design's 100 to 150 estimate on coin8 and 0 against up to 50 on the tick: the tick's 122 shifts are mostly one-byte and `high`'s three-byte shifts, which this does not touch. Measured alone: 4.6b's `hold_bytes` is not in this tree, so the pair is not measured; re-measure when it lands, since the register form's gain is the tracker serving the next reload from B and C.

Re-frozen emitted-asm hashes: plat.ldh (three variants), examples/platformer, examples/haiku-platform, examples/scroller moved (`LDH_GBCLI=/opt/homebrew/bin/gbcli LDH_FREEZE_ASM_HASHES=<absolute path of crates/ldh/tests/it/data/emitted-asm-hashes.txt> cargo test -p ldh --test it emitted_asm_hashes`); the other games' hashes held. measure_display_off's pins did not move.

## 2026-11-27 — Applying fPnNpj: no temporary is live at a return (leaf hcT1Nr)

**The ruling recovers 78 M of the note-start tick and 12 M of coin8, not the 360 M step 4.3 left at returns and section jumps.** That 360 M was the trace's overwritten-before-read count less what the pass deleted, and step 4.3 put all of it on returns and section jumps by elimination. Measured here, most of it is not there. With returns and calls both read as reading nothing (unsound, a measurement build only), the tick is 19,208 M, 99 M below off. So at most about 100 M sits behind returns and calls together. The rest of the trace's count is stores that one run's path overwrites but some other path reads. Whole-text liveness has to keep those, and no exit rule reaches them.

**What landed.**

- The ruling is 06 ▸ LIR, Revision 1938, at the end of Revision 180's paragraph. It sits there, not on a new line, so the frozen `06-compilation.L186` block does not move.
- A warm contract test, crates/ldh/tests/it/temps_contract/ (mod.rs, and check.rs for the checker). It reads the emitted text of every fixture program in its three forms, every example game and the music app, and checks that no path reads a temporary before writing it from:
  - the line after each call or restart that may run bank-1 code (1,882 such return sites);
  - each label a jump from another bank-1 section lands on (none: no program jumps between bank-1 sections today);
  - each stored bank-1 code label, which is a resume an indirect jump reaches (1,296).
- `Switches::temps_die_at_exits` (crates/ldh-gb/src/track.rs, on in DEFAULT, off in OFF). With it, sm83/temps.rs (`Exits::Die`) reads no temporary at a `ret` or `ret cc`, or at a jump to a global label of another bank-1 section. `reti`, `jp hl`, a jump to ROM0 or the runtime, calls, restarts and a fall off the section still read all twelve. A `ret cc`'s fall-through reads on.

**How the checker works.** It runs a backward liveness of the twelve bytes over every compiled section. It follows calls into compiled callees, follows `HL` within a section as the set of temporaries it may address (the `ld hl, hT0 + k` / `sla [hl]` shifts), and reads all twelve at a line it does not understand. A path stops at a return, at `jp hl` and at a jump into the runtime.

A return site counts as a start only if its callee may run bank-1 code before it returns. That is true of:

- a bank-1 label;
- a restart;
- a vector in work RAM;
- ROM0 code that calls or jumps there, or through `jp hl` with no dispatch table of its own.

Calls of runtime routines that run no compiled code are not starts. On the first, unrestricted version of the checker, the corpus keeps temporaries live across `TextLit`, `TextU16`, `DivS16`, `Mul32S`, `MapSetTile` and a kind's spawn routine when the kind computes no defaults. That is allowed: those returns are not compiled routines' returns. It does mean patterns.md §1's "an expression temporary, never live across a wait or a call" is not true as written. It holds only for calls that can run compiled code, and Revision 1938 says so.

The checker also asserts two things:

- every temporary spelling in compiled code is an `ld`/`ldh` of A or an `ld hl` of its address;
- the only runtime section that names one is sprites.asm's.

The checker's own red tests:

- a read after a return, on one branch, in a callee, through HL round a loop, after a restart, through a work-RAM vector and through a runtime `jp hl`;
- at a cross-section landing and at a stored resume;
- a temporary spelled `ld de, hT0`;
- beside each, its mended twin.

A mutant `restore_temps` that drops the odd bytes gives 18 breaches over the corpus.

**Measured**, on main at f1af3402 plus this leaf: two `ldh` builds with `Switches::DEFAULT.temps_die_at_exits` false, then true, and `cargo build --bin ldh` between them. The songs come from `python3 -I scripts/music_song.py DIR 4 8 4 2`, and from the same with `1 1 1 1`, then `target/debug/ldh build DIR --out OUT/music.gb` and `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5`. coin8 and the other scenarios come from `LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I -B scripts/r7_figures.py WORKDIR`. All figures are M-cycles, with gbcli 0.2.0.

| temps_die_at_exits | 4/8/4/2 worst | mean | over a frame | 1/1/1/1 worst | mean | over a frame | coin8 worst (mean) | run-jump | stand | ceiling | goto | display-off tick 0 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| off | 19,307 (frame 301) | 12,341 | 4 of 296 | 19,330 (frame 306) | 13,271 | 36 of 264 | 9,994 (6,136) | 8,607 | 7,110 | 8,655 | 7,995 | 11,590 |
| on | 19,229 (frame 301) | 12,279 | 4 of 296 | 19,252 (frame 306) | 13,207 | 36 of 264 | 9,982 (6,120) | 8,587 | 7,092 | 8,651 | 7,966 | 11,572 |

The worst tick fell by 78 M on both songs, the mean by 62 M and 64 M, and coin8 by 12 M. No tick moved across the frame.

**What changed in the text.** The store lines come from diffing `target/debug/examples/emit_asm` output with the switch off and on. The switch deletes:

- 64 stores from the 4/8/4/2 song's code;
- in the examples: platformer, scroller and rogue 13 each, haiku-platformer 12, shmup 11, raycaster 7, rpg 5, haiku-rogue and paint 4 each, racer 3, haiku-shmup and pong 2 each, sokoban 1, adventure none.

Every changed line is a deleted `ldh [temp], a`, except where a deletion moved a jump: paint's and rogue's `jp` became `jr`, and rogue drops a `jr` to the next line.

Instrumented counts on the song show that the pass deletes every store its liveness finds dead (331 of 331), so neither a relative jump's reach nor a declined section holds any back.

Re-frozen: 19 of the 71 emitted-asm hashes moved (plat.ldh's and pong.ldh's three forms, every example but adventure). With the switch off every hash and pin was main's. The platformer's `measure_display_off.rs` pins moved: tick 1 from 12,510 to 12,480, and the display-off tick from 16,931 to 16,901.

**The fuzzer.** `scripts/track_fuzz.py` now has a model of the contract (`contract()`), used when the switches hold `temps-exits` (`default` and `all` do). Under it the generator also emits `cp n` followed by:

- `ret cc`;
- `jp cc, U0`, where U0 is a label of a second bank-1 section;
- `jp cc, Out0`, where Out0 is a ROM0 label the model runs as `call Peek` and then stops.

Each is followed half the time by `call Peek`, so a store the fall-through reads is seen. The program ends in one of `ret`, `jp U0` and `jp Out0`. The model stops at a taken exit and leaves the temporaries out of the final comparison. Without the contract the generator is as it was, so old seeds give the same programs.

Two mutants of temps.rs show it can see the bugs that matter:

- `ret cc` read as killing every byte, which drops a store the fall-through reads: 15 hard mismatches in 3,000 programs (seed 4331);
- every jump read as dying, a ROM0 one included: 41 in 3,000 (seed 4332).

On the leaf's tree it found no hard mismatch in 3,000 programs under each of these switch sets (seeds 4341 to 4350):

- default, all, off, temps;
- temps,temps-exits;
- meet,loops,temps,temps-exits;
- meet,loops,relations,live,temps,temps-exits;
- hl,reoffset,temps,temps-exits;
- a-holds,temps,temps-exits;
- layout,thread,relax,temps,temps-exits.

The soft ones (A or the flags at the end, the generator's own break of the LIR-label promise) number 0 to 31 a set, 25 under default.

## 2026-11-27 — Banks placed by caller (leaf Q74h1X)

**What landed.** `crates/ldh-gb/src/bank_plan.rs` no longer first-fits banked routines before the scenes. The ROM0 pass is unchanged (the same prefix of the weight-per-byte order). The routines it leaves out wait until the scene families have their banks. Then each, hottest first (weight, then bytes, then index), goes to the open bank its calls weigh most with, where that bank has room, and otherwise to the first bank that fits. A routine's neighbors are the scripts and walks that call it (a site weighs one), the routines that call it, and the routines it calls (a site weighs the calling routine's own weight), counting only those already placed in a bank (`plan_cost.rs ▸ call_graph`, the same sites as the ROM0 weights). Calls from ROM0 code count for nothing: they go through a trampoline wherever the callee is.

**Why the plan decided by size.** Banked routines took bank room in the order of weight per byte, one first-fit after another, before any script had a bank. So which routines shared a bank was a result of every routine's bytes. 4.6a's four copy routines, 2.8 KB smaller each, moved Stage, `watch`, `paint_columns` and `paint_some` apart with no routine costing more.

**Where the choice reaches.**

| place | effect |
|---|---|
| bank_plan.rs ▸ `plan` | routines banked after the scene families, so a scene's bank number can no longer be taken by a routine first. Bank numbers move, the bank count may differ |
| 4.1's same-bank direct calls (`banks.rs ▸ routine_target`) | read the plan, so more calls become direct; two spellings of one `call nn`, no byte moves |
| measuring and placed builds | sizes still come only from the measuring build's `.map`; the placement reads no new size, so the placed-size check holds |
| walks | a call from a scene's walk (`Unit::Walk`) now pulls its callee toward the walk's bank (no change to the ROM0 weights) |
| routines past a bank, `RomOverflow` | unchanged: a routine takes a bank only where it fits, else the first that fits, else a new one. Scenes now first-fit before the routines rather than after, so a game on the edge of `MAX_BANK` could pack differently; the suites' programs, the music app and the oracle's banked modules all still build and pass |

**Tests** (`crates/ldh/tests/it/bank_callers.rs`, on a hand-written `.map` so each routine's bytes are the test's). Red first against main: `a_hot_routine_sits_beside_the_script_that_calls_it` (with a 5,000-byte filler main put `hot` and the filler in bank 1 and the script in bank 2, with 7,000 together) and `a_routine_follows_its_caller_routine` failed; `a_routine_that_does_not_fit_its_callers_bank_goes_elsewhere` failed too, but on a sizing mistake of mine (8,000 plus 9,000 does not fit a bank), so it was corrected to 6,000 and is a guard, not a red probe.

**Measured**, before: main at 2294a94e (4.6a in, `hold_de` on); after: this change. The 4/8/4/2 song is `python3 -I scripts/music_song.py DIR 4 8 4 2`, the app `crates/ldh-interp/tests/it/music_app`, both built by `ldh build X --out OUT/x.gb` and read by `python3 -I scripts/rom_ticks.py ticks OUT/x.gb --worst 3`; trampoline entries on the worst tick by `python3 -I scripts/tick_shapes.py OUT/x.gb --from F --frames N` (the song F 303 before, 301 after, 2 frames; the app F 407, 1 frame); coin8 by `LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I -B scripts/r7_figures.py W`. gbcli 0.2.0.

| | before | after |
|---|---|---|
| song mean (M) | 12,467 | 12,327 |
| song worst | 19,017 | 18,945 |
| song over a frame | 5 of 295 | 4 of 296 |
| song trampoline entries, worst tick | 12 (432 M) | 10 (360 M) |
| app mean | 13,302 | 13,254 |
| app worst | 14,652 | 14,580 |
| app trampoline entries, worst tick | 12 (432 M) | 10 (360 M) |
| coin8 worst (mean) | 9,994 (6,136) | 9,994 (6,136) |

The song's mean is now below its 12,341 from before 4.6a, and the app's worst and mean are back to the 14,580 and 13,253 it had before 4.6a (13,254). What the remaining ten entries on the worst tick are was not traced. coin8 does not move because the platformer is not banked.

**Soundness.** `cargo test --workspace` passes with every frozen emitted-asm hash and `measure_display_off.rs` pin unchanged, since both read the unbanked `emit`. Pre-release, with `LDH_GBCLI` set: ldh-oracle's `banks_rom::`, `banks_plan::`, `walk_banks::`, `placed_procs::`, `map_banks::` (52 tests) and `banked_symbols::`, `calls::`, `driver_banks::`, `music_rom::`, `parts_banks::`, `sound_plan::`, `proc_races_rom::` (19); ldh's `jumps::` (including `prerelease_every_placed_section_keeps_its_measured_size`), `banks::`, `driver_banks::`, `music_rom::` and `same_bank_calls`. All pass.

> **Measured with 4.6b (2026-11-27, below):** with `hold_bytes` on, `shift_regs` saves 180 M on coin8 (9,934 → 9,754) against 71 alone, and still nothing on the tick. It stays on.

## 2026-11-27 — Step 4.6b: bytes and temporaries held in B and C (leaf xtKc8F)

**Headline.** Built behind `Switches::hold_bytes`, on in `DEFAULT`.

> **On main with hcT1Nr and Q74h1X (2026-11-27, ▸ Measured again on the combined tree, below):** the code still saves about 190 M on the worst tick, but the bank plan by caller then moves `run` from bank 1 to bank 2, and its four calls a tick through a trampoline give back 144 M: the worst tick falls only 45 M (18,867 → 18,822), and the songs' and app's means rise (12,265 → 12,338, 12,866 → 13,098). coin8 falls 249 M (9,982 → 9,733). The figures from here to that section are the tree before those two leaves. (Its music figures are wrong; see the correction there.)

The worst note-start tick falls 179 M on the 4/8/4/2 song (19,017 → 18,838) and 180 M on the 1/1/1/1 song (19,040 → 18,860); coin8 falls 240 M (9,994 → 9,754). Every mean and every other R7 scenario falls too, and no trampoline moved. The tick is still 1,282 M over the 17,556 frame. Against the replay's estimate (205 to 437 on the tick, 268 to 333 on coin8 on this tree), the build reaches below the low end on the tick and within it on coin8. Holding B and C dead at returns and jumps out, the contract question, would add nothing measurable (▸ The contract's figure).

**What landed** (crates/ldh-gb/src/sm83/live.rs, track/bytes.rs, track/contract.rs; the plant and sweep's place in track.rs ▸ `run_in`). It follows ▸ Step 4.6 above, with these differences:

- **Liveness of B to E** (live.rs ▸ `Liveness::live_reg`). One backward solve carries `A`, the flags and `B` to `E`, at the table's exact reads and writes. A call, a restart, a return, `jp hl`, a jump out, the section's end and a line the table does not know read all four. `D` and `E` pass an LIR block's label. `A`'s and the flags' answers are unchanged: with the switch off, all 71 frozen emitted-asm hashes are main's (frozen to a scratch path and compared).
- **B and C at an LIR label: dead to calls, returns and exits, not to a read.** The design had them dead at the label as `A` is. Built so, the sweep would be wrong: the tracker serves a reload from `B` across a join (the meet keeps `B = [x]` where every way in holds it), and that new `ld a, b` past the label is a read the label's cut would hide, so the copy feeding it would look dead and be swept. So the solve carries a second bit for `B` and `C`: whether an instruction reads it before anything writes it, a call, a restart, a return or a jump out coming first. At an LIR label `B` and `C` are live only by that bit. In the rows' text the bit is never set at a label (the contract, ▸ Tests), so there the answer is the design's.
- **The plant** (bytes.rs ▸ `plant`), before the walk and before 4.6a's regions. After a load or store of `A` to a byte the tracker remembers (`ld`/`ldh` of work RAM at a constant address, a temporary, hWide), it writes `ld b, a` or `ld c, a` when the next access to that byte is a load and comes before a call, restart, return, `jp hl`, unknown line or open label, with `A` written or a label passed between (otherwise the tracker already serves it from `A`). The register must be dead after the access, not taken by an earlier copy whose reload has not come, and not written in the text before the reload; of the two, the one whose next write is farther, `B` on a tie. Where both are written before the reload, nothing is planted (the design allowed a fallback; such a copy is overwritten before it is read, so the sweep would only take it out again). Nothing goes inside a relative jump's reach or at its landing. The look-ahead is precomputed per section, so the plant is linear in the section's length.
- **The tracker** serves the reloads as before (walk.rs ▸ `drops`). One rewrite is added: with the switch on, `ld b, a` or `ld c, a` where that register already holds `A`'s value is dropped. That is a copy planted after a reload it served, for the next reload.
- **The sweep** (bytes.rs ▸ `sweep`), after 4.3's dead temporary stores and before 4.6a's region sweep, deletes every `ld b, a` and `ld c, a` whose register is dead after it, outside every relative jump's span. It does not tell planted copies from the rows': one of the rows' own, left dead by 4.6a's `ld [hl], c` rewrite, goes in pong.
- **`Place::Hram` resolves the byte** (track.rs): the tracker names a temporary by its index (sm83 ▸ `temp_byte`), so `hWide + 0` and `hT0 + 8` are one place and a store under one name forgets what the other held. No emitted section spelled one byte two ways: with the switch off no hash moved.
- **Calls are calls.** Neither the liveness nor the plant tells `call Far<r>` from `call r`, so the measuring and placed builds plant alike.

**Tests.**

- **Liveness, red first** (crates/ldh/tests/it/sm83_dataflow.rs, 5 cases): an LIR label (`B` and `C` dead to a call past it, `D` and `E` passing, a read past it and past a second label still live), a fresh label, a call (reads all four; a read after it is the call's), a return and the jumps out, and the labels whose code reads `B` or `C` first. All five failed before the code.
- **Text cases** (crates/ldh/tests/it/track_hold_bytes.rs): a reload after both branches loaded the byte comes from `B`; one where a branch did not stays, and its copy is swept; no copy to a live `B` (it goes to `C`), and none with both live; the register the text does not write before the reload is chosen; a copy the tracker could not use is swept; a held temporary loses its dead store; no copy inside a relative jump's reach (and one without the jump); a store to `hWide + 0` forgets what `hT0 + 8` held. Six failed before the code; the two that assert only a refusal and a sweep passed on their first run, and both fail under a mutant that skips the sweep.
- **The contract, a warm corpus test** (`every_lir_label_s_code_writes_b_and_c_before_reading_them`): run_in's input, the rows' text, is checked in every section of every fixture program (plain, marked, measuring) and every example game, through `ldh_gb::track_label_reads` from asm_corpus.rs's shared builds. It found no label from which an instruction reads `B` or `C` before writing it. A mutant reporting every label lists 1,069 in rogue alone, so the corpus is reached.
- **The music app** (`the_music_app_s_lir_labels_write_b_and_c_before_reading_them`, warm, built as a folder) breaks the contract in one shape, which the test allows by name: `Stage.on press b` (S11_B0, S11_B1) saves a live temporary as calls.rs ▸ `save_temps` does, `ld c, a` / `push bc` / `call` / `pop bc`, pushing a `B` nothing wrote. That is harmless: the liveness counts the push as a read, so `B` stays live back to the label and no copy feeding it is swept, and `pop bc` gives back the same `B`, which nothing reads. The check names each break's first reading instruction, and the test fails if the allowed shape disappears, so the allowance cannot go stale.
- **track_temps.rs** now pins `hold_bytes` off: two of its cases keep a store by a read the plant now serves from `B`, so with the switch on the store really is dead and goes.
- **The fuzzer** (scripts/track_fuzz.py; `hold-bytes` in track_probe and `all`). The generator writes reads and writes of `B` and `C` (`ld a, c`, `add b`, `inc c`, `ld [hl], c`, …) and bytes and temporaries accessed and loaded again, straight and across a join of plain labels, with writes of `B` or `C`, stores, calls and stores through `HL` between. It keeps §1's promise: after every LIR label `B` and `C` are written before anything reads them, right after the label or after its first line when that leaves them alone, so a reload served across the label reads `B` before the write. The output counts the programs where a reload came from `B` or `C` (`served`). On the final code, 3,000 programs gave no hard mismatch under each of hold-bytes (seed 4721; 1,212 served), default plus hold-bytes (4722), all (4723), meet+loops+relations+live+hold-bytes+temps (4724), default (4725; the default has the switch on, 1,818 served) and off (4726; 181 served, from the generator's own copies). Soft mismatches (`A` or the flags at the end) run at 64 to 75 a 3,000 under the defaults whether `hold-bytes` is on or not: the new generator's, not the switch's. The plant-where-live mutant (the liveness check skipped) gave 162 hard mismatches in 2,000 programs (seed 4711, default plus hold-bytes), and also turned `no_copy_goes_to_a_live_b` red and the oracle smoke divergent. A mutant planting inside a relative jump's reach turns `no_copy_goes_inside_a_relative_jump_s_reach` red.
- **The oracle** (crates/ldh-oracle/tests/it/gb_hold.rs). Its program gains `mix`, whose parameters and local are reloaded across `if`/`else` and read back through temporaries; `ON` turns `hold_bytes` on beside `hold_de`. The warm smoke agrees with the interpreter, and the plant-where-live mutant makes it diverge. Warm too: some reload comes from `B` or `C` with the switch on, and the code is shorter than off.
- **Pre-release, with `LDH_GBCLI` set.** These pass: ldh-oracle's `-- --ignored gb_ banks_rom:: banks_plan:: walk_banks:: placed_procs:: map_banks:: copy_loops:: pool_args:: for_snapshots:: for_tables:: lang_pool_chains::` (122 tests), and ldh's `-- --ignored jumps:: track_ banks:: driver_banks:: music_` (7, `jumps::prerelease_every_placed_section_keeps_its_measured_size`, the music modules' and `test_on_rom::prerelease_the_music_app_passes_on_both` among them). `music_ticks_rom`'s two red probes, which assert no lagging frame, still fail as on main.

**Measured.** Each configuration is a build of `ldh` with `Switches::DEFAULT`'s `hold_bytes` and `shift_regs` set (`cargo build -p ldh --bin ldh --example tick_costs`). The songs are `python3 -I scripts/music_song.py DIR 4 8 4 2` and `… 1 1 1 1`, built by `target/debug/ldh build DIR --out OUT/music.gb` and read with `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5`; the shipped app is `ldh build crates/ldh-interp/tests/it/music_app`; the R7 scenarios come from `LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I -B scripts/r7_figures.py W`. gbcli is 0.2.0. In M-cycles:

| hold_bytes, shift_regs | 4/8/4/2 worst | mean | p90 | over a frame | 1/1/1/1 worst | mean | app worst | app mean | coin8 | run-jump | stand | ceiling | goto | display-off tick |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| off, off | 19,017 | 12,467 | 13,055 | 5 of 295 | 19,040 | 13,298 | 14,652 | 13,302 | 10,065 | 8,678 | 7,202 | 8,742 | 8,085 | 11,674 |
| off, on (main) | 19,017 | 12,467 | 13,055 | 5 of 295 | 19,040 | 13,298 | 14,652 | 13,302 | 9,994 | 8,607 | 7,110 | 8,655 | 7,995 | 11,590 |
| on, off | 18,838 | 12,336 | 12,973 | 4 of 296 | 18,860 | 13,221 | 14,623 | 13,288 | 9,934 | 8,524 | 7,074 | 8,576 | 7,927 | 11,557 |
| on, on (shipped) | 18,838 | 12,336 | 12,973 | 4 of 296 | 18,860 | 13,221 | 14,623 | 13,288 | 9,754 | 8,344 | 6,902 | 8,388 | 7,739 | 11,385 |

On the worst tick (`python3 -I scripts/rom_ticks.py profile OUT/music.gb 1 --from F --frames 2`, F 303 off and 301 on), own M a tick, off → on: sequencer.strike 1,588 → 1,554, singing 1,156 → 1,124, sound.pulse 1,034 → 1,012, high 1,716 → 1,696, sequencer.step 301 → 283, sound.period_at 552 → 537, sound.wave 208 → 198, sequencer.sing 1,782 → 1,773, sequencer.begin 1,917 → 1,909, and under 5 M each elsewhere (watch +3). The trampolines did not move: the bank plan placed every routine as before.

The replay (`python3 -I scripts/tick_shapes.py ROM --from F --json T.json`, coin8 by `--tick 8 --input W/coin8.input.json`, then `python3 -I scripts/hold_pairs_model.py T.json --regs bc` with `--strict --straight`, `--straight`, `--strict` and neither), before and after:

| trace | straight, no contract | straight | every span, no contract | every span |
|---|---|---|---|---|
| tick, off | 205 | 315 | 267 | 437 |
| tick, on (what is left) | 103 | 181 | 149 | 253 |
| coin8, off | 268 | 286 | 297 | 333 |
| coin8, on (what is left) | 53 | 68 | 65 | 98 |

The platformer's display-off pin (`measure_display_off.rs`, `--passes none`) moved from 16,923 to 16,721, and its tick 1 from 12,510 to 12,300. Twenty of the 71 frozen emitted-asm hashes moved and were re-frozen: plat.ldh and pong.ldh (each three variants) and all fourteen example games. Every moved text is shorter (rogue by 1,353 characters, sokoban 1,329, scroller 1,042, platformer 934, haiku-platformer 910) but adventure's, whose length held: its one change is `ld b, a` / … / `ld a, b` for a reload of `hT0 + 0`, whose store stays for a later load.

**The contract's figure.** A scratch build that also took `B` and `C` dead at a return and at a jump out (not at a call) measured the same tick (18,838), the same coin8 (9,754) and a display-off tick 6 M lower (11,379). The replay's 170 M on the tick and 44 on coin8 (`--strict` against without) do not appear, because nearly every stretch the plant holds a byte across ends at an LIR label before it reaches a return, and §1 already makes `B` and `C` dead there. Recorded on leaf waj8Ce (4.7), whose argument registers are what a ruling on returns and calls would have to except.

**What it says.**

- **Short of the estimate on the tick, within it on coin8.** On the tick the build saves 179 M, below the replay's straight-line, no-contract 205, and the replay of the new trace still finds 103 to 253 M. The plant is greedy in text order and refuses a register the text writes before the reload, so where the rows write both `B` and `C` between, or an earlier copy holds the one that is free, the reload stays; and a copy can take a register the rows had left holding another byte the tracker was serving (pong's `[$C077]`). Which of these the 103 left are was not traced. On coin8 the build saves 240 of the replay's 268 to 333, and 53 to 98 are left.
- **Temporary stores.** Some go. One stays where a later load the tracker did not serve still reads it (adventure's `hT0 + 0`, read again at `S0_B11`), or a call or return after it reads every temporary (4.3's rule). With exits94's switch (leaf hcT1Nr), returns and cross-section jumps read no temporary, so more may go; re-measure when it lands.
- **The default is on.** The worst tick, every mean and every R7 scenario fall, the code is shorter everywhere, and nothing is worse. `shift_regs` stays on (▸ Step 4.6d's note).
- **Not done.** D and E for bytes (4.6c, i5RWO6): the replay's `--regs bcde` on the new trace is the figure to decide it by. The first pointer argument in `HL` (waj8Ce).


### Measured again on the combined tree (main at 3040732b with this leaf)

> **Corrected 2026-11-27 (main thread, session 94):** the music figures in this table are wrong: they do not reflect the bob change (3040732b), which main and the branch both carry. Re-measured with `python3 -I scripts/music_song.py DIR 4 8 4 2`, `target/debug/ldh build DIR --out OUT/music.gb` and `python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 3`, main at 3040732b gives worst 16,725 M, mean 12,121, 0 of 300 ticks over a frame; with this leaf, worst 16,700, mean 12,189, 0 of 300. So `hold_bytes` costs the song's mean 68 M (the trampoline to `run` the bank plan moved) and saves 25 M on its worst tick; coin8's and the R7 columns were not affected by the error and stand. The cause of the wrong figures was not traced.

Main gained hcT1Nr (`Switches::temps_die_at_exits`), Q74h1X (banks placed by caller) and the actors' bob change while this leaf was built; the leaf was applied on top, both switches on. Measured as above, `hold_bytes` off (main as it stands) and on:

| hold_bytes | 4/8/4/2 worst | mean | p90 | over a frame | 1/1/1/1 worst | mean | app worst | app mean | coin8 | run-jump | stand | ceiling | goto | display-off tick |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| off (main) | 18,867 | 12,265 | 12,894 | 4 of 296 | 18,890 | 13,158 | 14,428 | 12,866 | 9,982 | 8,587 | 7,092 | 8,651 | 7,966 | 11,572 |
| on | 18,822 | 12,338 | 12,956 | 4 of 296 | 18,844 | 13,221 | 14,643 | 13,098 | 9,733 | 8,331 | 6,883 | 8,367 | 7,701 | 11,358 |

- **The code saves what it did.** On the worst tick (`rom_ticks.py profile OUT/music.gb 1 --from 301 --frames 2`) the routines' own cost falls 189 M (singing 36, strike 34, pulse 22, step 21, high 20, period_at 15, wave 13, sing 9, begin 8, the rest under 5).
- **The bank plan gives 144 back.** With the code smaller, the plan by caller moves `run` (music.ldh:434) from bank 1 to bank 2 (the `.map`s: also `shift`, `sit_out`, `refresh_start`, `sign` and two tilesets move), and its four calls a tick go through a trampoline at 36 M each. On the app the same happens to `singing` and `run`: about 60 M a tick of code saved, 288 M a tick of new trampolines, so its worst and mean rise. Placement still turns on sizes; that is the bank plan's to make stable (bank_plan.rs, not this leaf's).
- **Temporary stores.** With the contract at exits, the platformer's display-off pin moves 226 M (16,893 → 16,667, tick 1 12,480 → 12,254), against 202 before it: a little more goes.
- **Re-frozen on the combined tree:** the same 20 hashes move, every text shorter but adventure's.
- **Fuzzed on the combined tree,** 3,000 programs each, no hard mismatch: default (seed 4731; it holds `hold_bytes` and `temps_die_at_exits`), hold-bytes (4732), all (4733), off (4735). Main's fuzzer had a `contract(switches)` of its own; the B and C pass is `bc_written`.
- **Whether to keep the default on** is the main thread's call: the worst tick and every R7 scenario fall, the means of the music ROMs rise by the trampolines only.

## 2026-11-27 — Step 4.7: a callee's first pointer argument in HL (leaf waj8Ce)

**Headline.** Built behind `Switches::hl_args`, on in `DEFAULT`. A `proc`/`fn`
whose first parameter arrives by address receives it in `HL`: the caller moves
that argument's address prologue to just before the `call` and drops its four
stores into the callee's frame slot; the callee spills `HL` to that slot at
entry and serves its first `rarg` prologue from `HL` where `HL` reaches it
intact. **It is correct but about neutral on the music note-start tick**
(16,700 → 16,702 M worst, 12,189 → 12,194 mean): the entry spill gives back
what the caller's stores saved for every callee that does not use the pointer
immediately at entry, which is the whole re-pass chain
(perform→begin→strike→sing). It saves where the pointer is used at entry: the
platformer's display-off tick falls 19 M (16,667 → 16,648) and its tick 1 27 M
(12,254 → 12,227). coin8 and every R7 scenario are unchanged (no pointer
arguments). The design's 300 to 450 M estimate needs the pointer held across
the routine, not spilled at entry — that is leaf 4.6's region holding (the
plan's "Needs: 6"), not this convention alone.

**What landed** (crates/ldh-gb/src/hlargs.rs; the frame fact
`ldh_ir::lir::Routine::first_ptr`, set by ldh-lower routines.rs ▸ finish). It
is a rewrite on the typed SM83 list, not on LIR (Ben's ruling, 06 Revision
1933); `first_ptr` is a frame-layout fact (parameters are laid out first, so
the first pointer slot is the frame's first two bytes), not a register choice.

- **The caller.** For each call of a qualifying routine, the first argument's
  store into the slot is found by scanning back over the straight-line argument
  preparation. Two forms: the `Ind`/`rarg` prologue (`ld hl, x / ld a, [hl+] /
  ld h, [hl]` plus the offset step) is moved whole to just before the `call`
  and its four stores dropped; the `Abs` constant-address stores
  (`ld a, LOW(x) / ld [slot], a / …`) are replaced by `ld hl, x` before the
  call. A `Far<r>` trampoline clobbers `A` only (banks.rs ▸ trampolines), so it
  forwards `HL` untouched; the convention holds through it.
- **The callee.** At the entry label it spills `HL` to the slot
  (`ld a, l / ld [slot], a / ld a, h / ld [slot+1], a`, 10 M), so every later
  read of the slot still finds the pointer; then its first `rarg` prologue for
  the slot is served from `HL` (the load dropped, the offset step built from
  `L`) where no instruction writes `H`/`L` and no control flow intervenes
  between the entry and it. The wide (page-crossing) form keeps its load.
- **Both sides agree or neither changes.** The convention applies to a routine
  only when every call of it in the scripts' bank is rewritable and nothing
  reaches its entry or trampoline indirectly (a jump to it, an address load, a
  data word). Otherwise the routine is left exactly as it was.
- **Safety.** No edit lands inside a relative jump's span (sm83 blocks.rs ▸
  reaches), and the moved `Ind` prologue's source slot is not written between
  its old and new positions. The interpreter is untouched.

**Tests.**

- **The oracle** (crates/ldh-oracle/tests/it/hl_args.rs): a pointer-first
  `proc` called directly from a scene's main, from an actor's `every frame`
  handler, from an awaited task, and re-passed through a chain
  (`touch`→`inner`), agrees with the interpreter with the switch on (the warm
  smoke) and off (`prerelease_`). The emitted text with the switch on has the
  prologue directly before the call and the entry spill, and is shorter; with
  it off, neither. A measuring-build test asserts the same through `call Far<r>`.
  The ON assertions fail against the off codegen (red first).
- **std callers** are covered by the music app's 31 tests on both executors
  (`ldh test crates/ldh-interp/tests/it/music_app --on both`, all pass; M31
  needs `--wall-guard` above the 60 s default under load, not a divergence).
- **The gates:** the oracle warm suite (357) and the call modules' pre-release
  tests (`gb_ banks_rom:: banks_plan:: walk_banks:: placed_procs:: map_banks::
  copy_loops:: pool_args:: for_snapshots:: for_tables:: lang_pool_chains::`,
  122) pass; the full workspace warm suite passes.

**Measured.** Each configuration is a build of `ldh` with
`Switches::DEFAULT.hl_args` set (`cargo build -p ldh --bin ldh` between runs).
The song is `python3 -I scripts/music_song.py DIR 4 8 4 2`, built by
`target/debug/ldh build DIR --out OUT/music.gb`, read with
`python3 -I scripts/rom_ticks.py ticks OUT/music.gb --worst 5`. coin8 and the
R7 scenarios come from `LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I -B
scripts/r7_figures.py W`. The platformer pin is `ldh measure
fixtures/programs/plat.ldh --passes none --logic-ticks 4`. gbcli is 0.2.0.
Measured 2026-11-27 on the combined tree (main with hold_bytes,
temps_die_at_exits, banks by caller and the actors' bob change). In M-cycles:

| hl_args | song 4/8/4/2 worst | mean | p90 | over a frame | coin8 | run-jump | stand | ceiling | goto | plat display-off (`--passes none`) | plat tick 1 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| off | 16,700 | 12,189 | 12,985 | 0 of 300 | 9,733 | 8,331 | 6,883 | 8,367 | 7,701 | 16,667 | 12,254 |
| on | 16,702 | 12,194 | 12,991 | 0 of 300 | 9,733 | 8,331 | 6,883 | 8,367 | 7,701 | 16,648 | 12,227 |

Six of the 71 frozen emitted-asm hashes moved and were re-frozen
(`LDH_GBCLI=… LDH_FREEZE_ASM_HASHES=<the data file> cargo test -p ldh --test it
emitted_asm_hashes`, frozen to a scratch path and diffed first): adventure
(+268 characters), rpg (+225), rogue (length held), haiku-rogue (−111), shmup
(−76), sokoban (−200). plat.ldh, pong.ldh, the platformer, haiku-platformer and
the scroller did not move. `measure_display_off.rs`'s pins moved as above;
`cli_budget.rs`'s Pong bank-1 count did not.

**What it says.**

- **The entry spill is the limit.** The caller's 10 M of stores and the
  callee's 10 M entry spill cancel; the only net saving is the served first
  prologue (6 to 8 M), and that fires only where the pointer is used at entry
  before anything takes `HL`. The re-pass chain reads its other parameters
  first, so it is not served, and the convention is about neutral there. The
  platformer's `inout` procs use the pointer at entry, so they gain.
- **The estimate needs region holding.** To keep the pointer in `HL` (or `DE`)
  across the routine and spill only where a call or another pointer takes it —
  the design's actual spill rule — is leaf 4.6's holding, which this
  convention composes with but does not replace. Re-measure once the pointer
  is held, not spilled at entry.
- **The default is on** (it is correct, the platformer gains, nothing is worse
  per call beyond placement noise); the main thread may flip it off with one
  line and a re-freeze of the six hashes and the two pins if the neutral music
  figure is not worth the code.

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
