# LoadHigh design (2026-11-07)

The deep-dive design ruled for in [2026-11-07-decision-loadhigh.md](2026-11-07-decision-loadhigh.md), step 1 of the confidence plan ([2026-11-07-loadhigh-design-plan.md](2026-11-07-loadhigh-design-plan.md)). It folds in the [draft frame semantics](2026-11-07-frame-semantics.md) and is built on the bake-off ([findings](2026-11-07-notation-bakeoff-findings.md), [surface comparison](2026-11-07-surface-comparison.md), [prior-art survey](2026-11-07-prior-art-survey.md), `bakeoff/`). It is written to be attacked: every major decision states its rationale, the alternatives rejected, and the evidence; facts are marked [V] verified, [R] recollection, [I] inference with the arithmetic shown. Nothing here has been compiled or run; the spikes in part 10 are how it earns that. **Revision 1** (below) answers the [independent review](2026-11-07-loadhigh-design-review.md) under [Ben's rulings](2026-11-07-rulings-design-review.md); **Revision 2** answers the [independent check](2026-11-07-loadhigh-design-check.md) of Revision 1 under the rulings' third round.

## The design in one paragraph

LoadHigh is a synchronous reactive script language: a game is scenes that own actors in fixed pools; scenes and actors run scripts that **wait** (`wait 60`, `wait until`, `await menu […]`, `race`/`par`), and one tick runs everything in a defined order. Three callables name the two facts a reader needs: `fn` (pure), `proc` (writes, can't wait), `task` (may wait, called with `await`). Static types with inference, records passed read-only or `inout`, field-only protocols so kernels accept the author's actors, enums, tagged unions with exhaustive `match`, fixed arrays with typed indexes, ROM tables, templates with typed holes, and modules carry TypeScript's and Swift's ideas in a brace syntax; there is no heap, closure, recursion, stored reference, runtime string or float, so every program is allocatable. Arithmetic (8.8 `fx`, 16.8 `px`, wrapping ints with widening subtraction and multiplication), `sin`, `rand` and literal rounding are defined to the bit so a Rust interpreter over the typed source and the ROM agree at every tick boundary, which makes gbcli the other half of an oracle. The compiler lowers waits Céu-style into static trails and frames (sequence → union, parallel → struct, scenes → one big union), commits background writes in closed groups at VBlank, schedules HUD splits and raster bands behind a stated interrupt plan, assigns banks, and reports every budget in the author's units. Genre kernels and the runtime services (menus, dialog, fades, flicker) are LoadHigh modules; only the hardware layer (DMA, the queue drain, the handlers, SRAM) is assembly with a Rust model. The toolchain is a Rust workspace of I/O-free core libraries behind a thin `ldh` executable (`check`, `lint`, `budget`, `run`, `test`, `build`, `oracle`, `fix`, `fmt`, …) following the house CLI rules, with a diagnostics catalog grounded in the mistakes the bake-off agents made, each cited to its file and line.

## Parts

| part | file | holds |
|---|---|---|
| 1 | [design/01-language.md](design/01-language.md) | goals and non-goals, game 1 whole, the surface decisions and their alternatives, every construct with an example, what is absent and why |
| 2 | [design/02-grammar.md](design/02-grammar.md) | lexical rules and the link to the executable grammar [`scripts/ldh.lark`](../scripts/ldh.lark), with the checker that parses every example here |
| 3 | [design/03-types.md](design/03-types.md) | numbers, composites, typed indexes, templates, the `fn`/`proc`/`task` split, `inout` and exclusivity, scopes, inference, what the types enforce about the machine |
| 4 | [design/04-semantics.md](design/04-semantics.md) | the frame semantics finalized: the full intra-tick order, the single statement of arithmetic, the display physics (commit groups, the back buffer, map storage, cuts), the restated ruling 4 |
| 5 | [design/05-runtime-kernels.md](design/05-runtime-kernels.md) | language vs hardware layer vs `std` vs kernel, every service, the kernels with `inout` signatures, coverage of the nine games |
| 6 | [design/06-compilation.md](design/06-compilation.md) | pipeline with the interpreter on the typed AST, the LIR, Céu-style lowering and the data-layout decision, memory layout, banking, the interrupt plan, budgets, the `asm` hatch, the trace format |
| 7 | [design/07-toolchain-cli.md](design/07-toolchain-cli.md) | crate boundaries and portability, the verbs and exit codes, `ldh test` and what runs on the ROM, the gbcli protocol seam, determinism |
| 8 | [design/08-diagnostics.md](design/08-diagnostics.md) | message style, the one code scheme, the diagnostics and lint catalogs with their bake-off citations, `fix`, the formatter |
| 9 | [design/09-assets.md](design/09-assets.md) | authoring forms (PNG, maps, music text), the gbcli boundary, typed handles, budgets, agent workflow |
| 10 | [design/10-risks-spikes.md](design/10-risks-spikes.md) | twenty-four risks, ten spikes with PASS/FAIL that can fail, two descoped to the backlog |
| 11 | [design/11-open-questions.md](design/11-open-questions.md) | the one deferred ruling restated with its mechanism, and the questions this revision raised |

## Top decisions

1. Braces and newline-terminated statements, with Go's rule that `else` shares a line with its `}` (parts 1, 2; ruled).
2. `fn`/`proc`/`task`, with `await` only on tasks; `writes`, `reads` and `waits` inferred and checked; records and arrays passed read-only or `inout` with `&` at the call site and Swift's exclusivity rule (parts 3, 4; ruled).
3. The interpreter runs the typed AST; the compiler lowers to LIR; the oracle is a real differential test of the lowering (part 6; ruled).
4. Kernels and the runtime services are written in LoadHigh; only the hardware layer is assembly with a Rust model (parts 5, 6; ruled).
5. Display atomicity is physical: closed commit groups at VBlank, a gate on OAM DMA, `cut` or a `double` back buffer for anything over the budget, WRAM shadows for logic-readable maps; over-budget writes are errors unless the author opts in with `allow tear` (parts 4, 5, 6; ruled).
6. `ldh` depends on gbcli's `protocol` crate and never defines a twin wire type; asset conversion is gbcli's, asset *typing* and placement are `ldh`'s (parts 7, 9).
7. The grammar is executable (Lark) and every example in this design parses under it (part 2; ruled).
8. Kernels take the author's actors through field-only protocols, Swift-style, with a protocol's fields at one offset in every conforming kind (parts 1, 3, 5, 6; ruled, third round).

## Edition 1: the proof slice (ruled)

Edition 1 takes **Pong, Sokoban and the one-screen platformer** (specs games 1–3) from source to ROM through the oracle. The other six games must stay **expressible on paper**: spike S4 transcribes them and every acceptance behavior but T6 (link) and A6 (GBC) as `test` blocks, so a flaw in the core is caught before anything is built on it. *Why (Ben):* a fast iteration cycle on the language design; expanding genre by genre shows what breaks and why. The three games were chosen because they exercise the whole language (waits, handlers, pools, records, `inout`, maps, tests) and the two simplest kernels (grid, platformer physics) while needing none of the heavy runtime (streaming, menus, dialog, save, link, raster).

**What the three games need, and edition 1 therefore builds:**

| layer | needed by games 1–3 | specified for the paper games only |
|---|---|---|
| language | every item but `raster`, `asm` and `rng`; every statement but `cut fade` (Pong's scene changes are implicit cuts), `suspend`, `music`; `inout`; `test` blocks with the portable statements and `power_cycle` | `raster` bands, `asm` items, `rng` streams, `suspend`, `cut fade`, `menu`, `say`/`dialog`, `camera` writes |
| types | the number rules, records, enums, arrays and `ring` (Sokoban's undo), `Kind?`, single kinds, `tileprops`, the grid kernel's protocols (`Gridded`, `Pushable`) | typed indexes in unions (the RPG), templates stored in variables, tables, the paper kernels' protocols |
| runtime | shadow OAM and the one-byte frame publication, the write queue with commit groups, the implicit scene cut, `ram` map shadows, font and `text`/`center`, a one-row top HUD (the window plus the LYC = 7 split written in HBlank), sfx through hUGEDriver | `double` back buffer with its catch-up, streaming and the edits log, spawn points, second window segment, `messages`, menus, dialog, fades, flicker, save/SRAM, songs, link |
| kernels | `std.grid` (push, undo ring, face), `std.platformer` (control, step, coyote, buffer, one-way, squash) | topdown, shmup, battle, blocks, raster helpers |
| compiler | the full pipeline for the constructs above: trails, frames, the AoS layout, the scene union, ROM0 plus one or two banks, the VBlank handler, the STAT handler with one LYC entry, the trace | per-line band tables, bank first-fit over many scenes, the timer-paced cut path beyond what `cut { }` needs |
| toolchain | `check`, `lint`, `budget`, `ir`, `fmt`, `fix` (fixable diagnostics), `new` (two kernels), `run`, `test` (interp and rom), `build` (DMG), `trace`, `oracle`, `measure`, `assets show`, `doctor` | nothing else; deferred verbs are not verbs |

**Deferred to [backlog.md](backlog.md), each with an un-park trigger** (ruled; the entries are dated 2026-11-07): language editions and `fix --edition`; `ldh undo`; `fuzz`; `.pix` and its PNG codec (with spike S10); `asm` `cycles <=` verification; link play (with spike S9); `both` builds and spec A6; style lints; `ldh measure` reconciliation until S5; `ldh play`; a tick divisor; a tree-sitter grammar; an LIR-level evaluator for bisection; 16-bit positions per kind. A web IDE entry predates this list.

## Top risks

R17 (display atomicity, now measurable by per-frame screenshots), R18 (interrupt interplay: the early split under a full queue and audio), R2 (bit-exact agreement under the new arithmetic rules), R1 (Céu lowering's WRAM and cycle cost at real trail counts), R20 (localizing an oracle divergence between two independent executors), R6/R9 (fresh agents learn it and pick the right callable keyword), R7 (the whole tick fits with kernels in LoadHigh). Details and spikes in part 10.

## Revision 1 (2026-11-07)

Answers the [review](2026-11-07-loadhigh-design-review.md) (job leaf `U33DLI`) under the [rulings](2026-11-07-rulings-design-review.md). **The review's line citations refer to the design as of commit `34d33a6`**; git keeps that version, and the parts are revised in place because they are a living spec. Where a part's stated cause or figure was wrong, the correction is marked in the part (a `Revision 1` block quote or sentence), not reworded silently. Dispositions: **adopted** (in the design text), **rejected** (with the reason), **spike** (turned into a criterion).

| finding | disposition | where |
|---|---|---|
| F1 display atomicity (blocker) | adopted: commit groups with a committed boundary, the OAM DMA gate, `cut` and `map … double` (second BG map via LCDC.3) as the two atomic paths, `ram`/`edits` map storage counted in WRAM, `tear` in the trace; ruling 4 then ruled (second round): errors by default, `allow tear` opt-in, `goto X seamless` | 04 §7, 04 ▸ Rulings, 05 ▸ Hardware layer, 06 ▸ Memory, 06 ▸ Trace; spike S3(b), R17 |
| F2 record mutation (blocker) | adopted: `inout` + `&` with exclusivity (ruled); read-only parameters; typed indexes `arr.Index`; every kernel signature rewritten; the three cited examples fixed | 03 ▸ Callables, Arrays; 01 ▸ Constructs; 05 ▸ Kernels; R23 |
| F3 arithmetic defined twice | adopted: one table of result types and one of rounding in 04 §6, part 3 links; `-` on unsigned widens to signed, `*` widens; fx products and `as` floor; `D-MIXED-WIDTH`; both cited bugs now caught or prevented and in S2's corpus | 04 §6, 03 ▸ Numbers; spike S2 |
| F4 grammar vs examples | adopted: the grammar is executable (`scripts/ldh.lark`, ruled Lark), every construct in the review's table has a production or was removed (`await cut`, bare `say`, `center … row`, `tiles` without parentheses, `hud` as a layer), every fenced example parses, and the checker's **strict build** is conflict-free; S4's criterion replaced. **Corrected in the integration review:** the first revision's "0 LALR conflicts" came from a silent counter; a strict build found 79, all from `await`/`spawn` as sub-expressions, now right-hand sides only (02 ▸ LALR status) | 02, `scripts/`; spike S4, R4, R24 |
| F5 loop-must-wait in procs | adopted: `while c max N` required in `fn`/`proc`; scripts and tasks keep loop-must-wait or take `max N` | 04 §4, 03 ▸ Callables, 08 D-LOOP-UNBOUNDED |
| F6 intra-tick order, `when` init | adopted: phase 3 stated completely (handlers enter or resume in declaration order, then the main script's branches in textual order; `emit` continuation rule); `when` edge initialized to false; DAS in S2's corpus | 04 §3; spike S2 |
| F7 `cut` pacing | adopted: fade-out N ticks with others suspended, body in the next tick's slot without waiting, fade-in N ticks; LCD off only in VBlank; timer paces audio; `ticks` frozen while off; `lcd_off` in the trace | 04 §7, 05 ▸ Cuts; spike S3(e), R19 |
| F8 interrupt plan | adopted: enabled sources, the VBlank handler's order with `ei` before the audio tick, the STAT handler's per-line cost (50 M-cycles [I]) charged to the tick, band expressions restricted to lookups (D-BAND-NOT-TABLE) with the fill charged, the bank-switch protocol, window counter and OBJ at a split, `asm` items have callers (ISRs are the hardware layer's) | 06 ▸ Interrupts, 04 §7, 05 ▸ HUD; spike S3(c)(d), R18 |
| F9 oracle on LIR; runtime written twice | adopted (ruled): the interpreter runs the typed AST; only the hardware layer is asm plus a model; `ldh-tables` is the declared shared code; R20 added; an LIR evaluator backlogged | 06 ▸ Stages, 05 ▸ layers, 07 ▸ crates, 11; R20; backlog |
| F10 code shape | adopted in part: resume convention fixed (`DE` base, `jp hl`); AoS decided with the reason (`inout` needs contiguous records); the pattern table committed before S1/S7; 24-bit positions kept with S7 measuring per pair and 16-bit positions backlogged; **rejected** SoA as the default, because records passed `inout` and copied by value need one address | 06 ▸ Lowering; spikes S1, S7; backlog |
| F11 spikes that can't fail | adopted: S1 at 11 and 64 trails from a frozen table; S3 with (b)–(e) and a proven detector; S4's criterion is constructs covered, zero conflicts, decisions overturned ≤ 3; S6's dependency stated (Wizard-of-Oz named) and two games per agent; S7 governs R7 and counts the whole tick; S9/S10 descoped to the backlog; S0 added with a calibration against a seeded divergence | 10 ▸ Spikes |
| F12 missing risks | adopted: R17–R24 (atomicity, interrupts, cut pacing, oracle localization, gbcli capabilities, build scope accepted with the cut, `inout` expressiveness, the grammar's contextual keywords) | 10 ▸ Register |
| F13 link play | adopted (ruled): out of edition 1; the protocol, stall rules, two-unit test form and S9 are the backlog entry's content | 04 §10, backlog |
| F14 scope | adopted (ruled): the edition-1 cut above; menu `targets` over record arrays with typed indexes; `disabled` takes indexes; spawn-point semantics (armed/live/spent) for X4; map edits that outlive a scene live with the `var`s | this section; 04 §9; 05 ▸ Spawn points; 06 ▸ Memory |
| F15 D-ROM-INTO-RAM | adopted: ROM→RAM record copy is a copy; only writing ROM is an error (D-ROM-WRITE) | 03 ▸ Records, 08 |
| F16 actor references | adopted in a sharper form: a `Kind` local may live across a wait only if the kind is never killed; single kinds have one slot and a zero-live read is a debug error with `K.alive` as the guard; the generation wrap is documented | 03 ▸ Actor references |
| F17 surface familiarity | adopted (ruled): `&&`, `||`, `!`, Rust's if-expression; the old forms are fixable diagnostics; D-FN-IMPURE fixable in statement position; counted in S6 | 01, 02, 08; spike S6 |
| F18 Pong isn't game 1 | adopted: game 1 rewritten to the spec, parsing, 87 lines / 733 approx. tokens measured | 01 ▸ The shape of a program |
| F19 `--on rom` tests | adopted: portable statements run on both targets; game-code calls are interpreter-only and reported as skipped on the ROM; `power_cycle` added; R4 rewritten portably | 07 ▸ ldh test |
| F20 CLI inconsistencies | adopted: deferred verbs removed (usage error 2), `assets show`, `schema tables`, `test --std` in the table; warnings don't change exit codes; `rev` per file; gbcli's `parse_keys` named; `doctor` op replaces the nonexistent `version` op | 07 ▸ Verbs, gbcli |
| F21 unstable codes | adopted: one prefix per severity, the catalog as the only source, a grep test; missing codes added; `todo` bodies became empty bodies | 08 |
| F22 text over a scrolling background | adopted: a second window segment via the window's line counter, `text … on win at (c, r)`; L-TEXT-ON-BG-SCROLLING points at it | 04 §7, 05 ▸ HUD |
| F23 DMG-first vs A6 | adopted (ruled): A6 out of edition 1, `both` backlogged | backlog, 05 ▸ Coverage |
| F24 unverifiable inventory | adopted: the count and the word "inventory" withdrawn; the catalog's file:line citations are the evidence; rpg/S:45 dropped from L-SHARED-CURSOR. **Not rebuilt**: reconstructing a 54-item list from nine strain reports would have been a day of this leaf for a citation the rows already carry individually | 08 header, this index's paragraph |
| N1 2 MB | adopted: 8 MiB (MBC5), overflow is against the declared cartridge | 06 ▸ Banking |
| N2 OAM order | adopted: one rule (singles in spawn order, then pools) | 04 §7, 05 |
| N3 `target()` | adopted: the boot-select sentence went with `both` | 04 ▸ Semantics the draft didn't cover |
| N4 `i8` inference | adopted: compound assignment never changes an inferred type; `u8` wraps | 03 ▸ Inference |
| N5 `finally` on `goto` | adopted: one order (phase 5 of the issuing tick) and D-FINALLY-EFFECT | 04 §3 |
| N6 [R] on memory sizes | adopted: marked [V] | 06 ▸ Memory |

Grammar check after the revision: `uv run --no-cache scripts/ldh_grammar_check.py --conflicts` reports a conflict-free strict build (LALR tables and, through `interegular`, terminal collisions) and every fenced block parsed (9 of 9 on 2026-11-07). The script's own tests: `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 python -I -m unittest discover -s scripts` (42 on 2026-11-07). Ben's rulings on the questions this revision raised are in the rulings doc ▸ Second round and are applied in parts 02, 04, 05 and 08; 09 was aligned with gbcli's asset conventions in the same pass.

## Revision 2 (2026-11-07)

Answers the [independent check](2026-11-07-loadhigh-design-check.md) of Revision 1 (job leaf `U33DLI`, identity `fable-check-fixes`) under the rulings doc ▸ Third round. **The check's citations refer to commit `593a8dc`**; the parts are revised in place, and every corrected cause or figure is marked in the part (a `Revision 2` block quote or sentence). Dispositions as in Revision 1: **adopted**, **rejected** (with the reason), **spike** (a criterion). No finding reopened the model, as the check said; every finding has a disposition below.

| finding | disposition | where |
|---|---|---|
| C1 frame published piecemeal | adopted: one byte `hFrameReady` set last publishes the boundary, the shadow OAM and the register shadows together; the handler copies the boundary into its own `hDrainEnd`, so a 16-bit boundary is never read torn; input is latched by the tick in phase 1, not sampled by the handler; a tick is phases 1–6 whole; per-frame register restore in the handler's order; S3(b) runs with moving objects, a scroll and a palette step | 04 §3, §7; 05 ▸ Sprites, Background; 06 ▸ Interrupts, Memory; S3(b), R17 |
| C2 Pong breaks the type rules | adopted: `pool paddles: Paddle[2]`, `Ball.alive` guard, `rand` hoisted, `<= -8 || >= 160`, serve at y 72, the `else` "keeps `b` non-optional"; **hand-checked** (below); size restated as 91 lines / 806 tokens with the old figure corrected openly | 01 ▸ The shape of a program |
| C3 kernels need actor parameter types | adopted (ruled): field-only protocols; `Actor` root; conformance after the kind's name; protocol-typed parameters, references and iteration (`for c in Pushable`); shared offsets with a per-kind table fallback measured by S7; applied to `std.grid` (with a parsed example), `talk`/`interact_target`, `flicker`, `offscreen`, the OAM build; `menu targets` is one result type over record arrays, the pool form withdrawn to the backlog; grammar (`protocol`, `conforms`) with four new parse tests | 03 ▸ Protocols, Callables; 01; 02; 05 ▸ grid, paper kernels; 06 ▸ Data layout; 04 §9; 08; `scripts/ldh.lark`; backlog |
| C4 line-8 split writes too late | adopted (ruled): LYC = 8N − 1, a busy-wait for mode 0, WX = 167 to hide the window and LCDC OBJ on, both stores ≤ 17 M-cycles into an HBlank of ≥ 48 [I shown]; per-frame restore of WX/LCDC/LYC; the second window segment the same way; 06's "line 8" arithmetic corrected to line 7; S3(d) at LYC = 7 with a split-latency FAIL branch | 05 ▸ HUD; 06 ▸ Interrupts, Window and sprites; 04 §7; S3(d), R18 |
| C5 oracle compares counters the interpreter can't compute | adopted: `lag`, `tear`, `lcd_off` are ROM measurements in a `measured` object, reported not compared; `tear_unallowed` (a tear in a group without the opt-in flag, from the group header) fails the run by tick; `expect lag`/`tear` ROM-only | 04 §7, §11; 05 ▸ Background; 06 ▸ Trace; 07 ▸ ldh test; S2 |
| C6 `cut` timeline undefined | adopted: a tick table for `cut fade N` (resume at T+2N) and bare `cut` (1 tick, not 0; the body runs between ticks, no trace record); a scene's first tick runs with the LCD off and is a tick; `goto` in a cut body hands the fade-in to the new scene (34 frames for N = 16, inside A5's 30–34); one LCD-off figure (white frames = `lcd_off` + 1 = 2 for a map redraw with resident tiles); TMA = 188 (0.85% fast, arithmetic shown); S3(e) restated | 04 §7; 05 ▸ Cuts; S3(e), R19 |
| C7 B in bytes, drain costs per entry | adopted: each entry is charged `length + E` bytes against B, in the drain, the checker and the interpreter; E ≈ 4 by arithmetic; S3(a) measures `b` and `e` on two entry shapes and sets B and E; PASS is B ≥ 112 and E ≤ 8 (56 bytes in ≤ 7 entries with 2× margin; "96" corrected) and a full drain landing before mode 3; raised for Ben as a second measured constant | 04 §7; 05 ▸ Background; 06 ▸ Interrupts, Budgets; 08 D-WRITES-EXCEED-BUDGET; S3(a), R3; 11 ▸ 2 |
| C8 `double` goes stale | adopted: every `double` entry is appended twice, the twin queued behind the flip and addressed to the other map, so the newly hidden map catches up on the following frames; the implicit cut draws both maps; `wTear` counts only visible-map entries; S3(b)(3) is two redraws in a row | 04 §7; 05 ▸ Background, blocks; S3(b), R17 |
| C9 S4 checks parsing only | spike: S4 gains a pre-registered type-and-effect pass by a second agent on another model, with a checklist and a threshold (rules changed ≤ 3, zero kernel signatures failing to type); R13's evidence moves to S2's event-order case | 10 ▸ S4, S2, R13 |
| C10 spike criteria that can't fail or settle | adopted/spike, item by item: S0 requires the statement on both sides (`at` in the trace) and a lowering-class seed (swapped handlers), names S3, and drops the doctor-version criterion (a filed gbcli ask); S3(b)(2) exempts LCD-off and the blank re-enable frame and asserts them white; S3(c) is a `ticks_into_line` position bound (≥ 738 or < 160 on the next line) plus 5 M-cycles for dispatch by hand; S8 deferred until the front end exists; S1's 64 trails use the shmup's mix; R2 names S2's programs; R7 matches S7 (60% gate, 85% reported); S6 says "an agent on a third model" and gives it `fix`; spikes' running order stated | 10 ▸ S0, S1, S3, S6, S8, R2, R7, R13; 06 ▸ Trace; 07 ▸ gbcli; 11 ▸ 3 |
| m1 arithmetic table rows | adopted: `u8` with `fx` and `u16` with `px` are D-MIXED-WIDTH; compound assignment moved into §6; rows for `px × px`, `px ÷ px`, `fx × int`, `bool`/enum equality, the `v2`/`vel2` forms and literals | 04 §6 |
| m2 procs in expressions | adopted: a proc call is a statement or the whole right-hand side of a `let`/assignment, like `await`/`spawn`; `rand` too, no exception; D-PROC-IN-EXPRESSION fixable (hoist); expressions are pure, so evaluation order is unobservable | 03 ▸ Callables; 01; 05 ▸ platformer; 08 |
| m3 aliasing outside exclusivity | adopted: exclusivity checks read-only arguments and actor references against the callee's writes (`animate(self, body)` rejected; the example is `animate(self)`); `inout` on `proc` only, D-INOUT-IN-TASK | 03 ▸ Callables; 05 ▸ platformer; 08 |
| m4 `goto` and spawn ordering | adopted: `goto` diverges (W-UNREACHABLE); a spawn reserves its slot at the statement, freed slots are reusable next tick, phase 5 makes the reserved spawns live | 04 §3; 08 |
| m5 `loop` in `fn`/`proc` | adopted: forbidden, D-LOOP-UNBOUNDED | 03 ▸ Callables; 08 |
| m6 reference rules | adopted: map-spawned kinds count as killable; D-SINGLE-KIND-UNGUARDED and D-NOT-SINGLE-KIND; `K.alive` listed | 03 ▸ Actor references; 05 ▸ Spawn points; 01; 08 |
| m7 LCD off at the end of VBlank | adopted: the handler tests `wCutPending` first, turns the LCD off ~10 M-cycles in, skips DMA and the drain, still runs the audio tick | 06 ▸ Interrupts; 05 ▸ Cuts |
| m8 full queue under `allow tear` | adopted: an append that does not fit waits for the next drain, a lag frame, no state change | 04 §7; 05 ▸ Background |
| m9 `seamless` reach | adopted (ruled): the window may share a `double` map, rows laid out below the background's in both maps; D-DOUBLE-WITH-WINDOW withdrawn for D-DOUBLE-WINDOW-ROWS (height + window rows ≤ 32) | 04 §7; 03 ▸ What the types enforce; 08; 09; 05 ▸ blocks |
| m10 `when c` guard | adopted: a guard is a level test; the `when c` trigger is an edge | 04 §3; 01 ▸ Handlers |
| n1 | adopted: 11 and 64; 52 | 06 ▸ Trails |
| n2 | adopted: the list is normative, 67 words with `protocol`; the ruling's "55" was the question's count | 02 ▸ Lexical rules |
| n3 | adopted: D-LINK-TWICE in the catalog | 08 |
| n4 | adopted: `6 × 256` | 08 D-WRAM-OVERFLOW |
| n5 | adopted: [V], one 256-tile mode shared by BG and window, objects at `$8000` | 09 ▸ Budgets |
| n6 | adopted: `std.ui.Box`; the grid signatures renamed with the protocol rewrite (`level`, `props`) | 05 |
| n7 | adopted: the running order is stated, S0 last | 10 ▸ Spikes |
| n8 | adopted: section retitled | 05 |
| n9 | adopted, with the check's y 71 corrected to 72 (arithmetic in the part) | 01 |
| n10 | adopted | 01 |
| n11 | adopted: `screen` listed with the ROM-only statements | 07 ▸ ldh test |

**Rejected:** nothing outright. Two findings were adopted in a different form than the check proposed, with the reason in the part: C3's `menu targets` over a pool is withdrawn rather than made generic (no reference game needs it; backlog), and n9's serve row is 72, not 71.

**Hand-check of the examples against parts 3 and 4** (the check found that types and effects are where this design's defects live, and no tool checks them). Done statement by statement for **Pong** (every declaration, field, handler and script: result types of each arithmetic statement, each compound assignment, each comparison and logic operator's precedence, the single-kind read and its guard, the pool and its two spawns, the proc-position rule for `rand` and `show_scores`, loop-must-wait on `Play`'s loop, `goto`'s divergence in the `else`, the across-a-wait rule for `b`, the if-expression arms' types, `center`'s `text` argument), for the **part 1 declarations block** (`hurt`'s `i16` and `as u8`, `count_hits`'s bounded `while`, `shake` as a task that yields), for the **part 1 Hero and Boss block** (three distinct `inout` fields, `cut fade 16` in a task-shaped loop), for the **part 5 platformer block** (now `animate(self)` and the proc call as a whole right-hand side), and for the **new part 5 grid block** (conformance, `push`'s position, `slide` as an awaited task, exclusivity of `self` against `Pushable`). The "rest of the surface" block is a corpus, not a game, and was spot-checked for the proc-position rule (`let dmg = await roll_damage()`, `let hits = count_hits(8)` with `count_hits` a `fn`) and the compound assignments. **Result:** every block passes as the parts now read; the changes the check needed are the ones listed under C2, m2 and m3 above, and one rule the hand-check itself surfaced, that `==` on `bool` and enum operands had no row in 04 §6 (added). A second independent check of the changed paragraphs, as the check recommends, is still the right next step before S3 and S4 are detailed.

**For Ben** ([11-open-questions.md](design/11-open-questions.md)): whether actor references stay writable without `&` under protocols (the third-round ruling reads otherwise, and the literal reading breaks tasks); E as a second measured constant beside B; and a gbcli ask for the main thread (a protocol version on `doctor`).

Grammar check after Revision 2: `uv run --no-cache scripts/ldh_grammar_check.py --conflicts` reports a conflict-free strict build and every fenced block parsed (10 of 10 on 2026-11-07, the grid example being the tenth). The script's own tests: `uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 python -I -m unittest discover -s scripts` (47 on 2026-11-07; the five new ones cover `protocol`, conformance, protocol-typed parameters and iteration, `protocol` as a reserved word, and an empty protocol failing).

## Second check of Revision 2 (2026-11-07)

A short independent check of Revision 2's changed paragraphs, by Opus (`--as opus-check2`): [2026-11-07-loadhigh-design-check2.md](2026-11-07-loadhigh-design-check2.md). It found C1–C10 closed in the text, the new mechanisms' hardware arithmetic sound, and **0 blockers, 4 majors, 4 minors, 4 nits**, all at seams where two Revision 2 mechanisms meet; verdict "ready for spikes after the named fixes", none needing Ben. The main thread verified each major against the cited lines and applied every fix as the check proposed, except where a choice was left open (noted):

| finding | disposition | where |
|---|---|---|
| K1 a cut leaves the published frame and queued writes undefined | adopted: with the LCD off the main loop flushes a published frame (OAM, registers, the whole queue to VRAM, unbudgeted) before the body and after a first tick run with the LCD off; queued writes land before the body on both sides; S3(b)(2) and (4) gain a queued write in the cutting tick | 06 ▸ Interrupts step 1; 05 ▸ Cuts; 04 §7 table; S3(b) |
| K2 S3(d)'s bound fails by construction | adopted: ≥ 530 on line 7 or < 160 on line 8 | S3(d) |
| K3 two writers of LCDC bit 3 | adopted: `hMapSelect` in HRAM, owned by the flip; the restore takes bit 3 from it; the split stores `rLCDC \| OBJ` read before the wait; S3(b)(3) runs under a top HUD | 06 ▸ Interrupts, STAT handler, Window and sprites, Memory; 05 ▸ Background, HUD; S3(b) |
| K4 the window can't show rows below the background's | adopted: window rows 0…R−1, background below at SCY = 8R; **chosen:** bit 6 does not flip, the window stays on one map (the check's simpler option) | 04 §7; 05 ▸ blocks; 09 ▸ Budgets |
| n1 "2× margin" was 1× | adopted: PASS is E ≤ 8 and B ≥ 112 + 7E with the measured E (2× on the bytes, the entry charge once) | S3(a) |
| n2 when a `double` entry's map is decided | adopted: a logical tag resolved by the drain against `hMapSelect` | 05 ▸ Background; 06 step 3 |
| n3 the queue head read torn | adopted: the main loop reads the head with interrupts disabled | 05 ▸ Background |
| n4 fade steps for N not a multiple of 4 | adopted: steps at T+1+⌊kN/4⌋ | 04 §7 table |
| x1 B "one constant" | adopted: B and E | 04 ▸ Rulings |
| x2 a ruled question called open | adopted | 03 ▸ Protocols |
| x3 `ticks` "frozen" while the LCD is off | adopted: frozen between ticks; a first tick run with the LCD off advances it | 04 §1, 05 ▸ Cuts |
| x4 how `LcdOffLog` counts | adopted: white frames are counted from screenshots, `LcdOffLog` reported, its counting rule stated before the run | S3(e) |

The checker could not run the grammar checker (no `uv` on its PATH); the main thread ran it after these edits (below the Status).

## Status

Written 2026-11-07 by the Fable design agent (job leaf `KoDk06`); reviewed by Opus (`Ez7lUD`); ruled by Ben; revised (`U33DLI`); checked by Opus and revised again (`U33DLI`, Revision 2). Second check of Revision 2 done and its fixes applied the same day (above). Next: the spikes (`fiFK44`, detailed in [2026-11-07-spikes-plan.md](2026-11-07-spikes-plan.md)), then the conviction review.
