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

## Open questions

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
