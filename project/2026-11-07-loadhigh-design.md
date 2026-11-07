# LoadHigh design (2026-11-07)

The deep-dive design ruled for in [2026-11-07-decision-loadhigh.md](2026-11-07-decision-loadhigh.md), step 1 of the confidence plan ([2026-11-07-loadhigh-design-plan.md](2026-11-07-loadhigh-design-plan.md)). It folds in the [draft frame semantics](2026-11-07-frame-semantics.md) and is built on the bake-off ([findings](2026-11-07-notation-bakeoff-findings.md), [surface comparison](2026-11-07-surface-comparison.md), [prior-art survey](2026-11-07-prior-art-survey.md), `bakeoff/`). It is written to be attacked: every major decision states its rationale, the alternatives rejected, and the evidence; facts are marked [V] verified, [R] recollection, [I] inference with the arithmetic shown. Nothing here has been compiled or run; the spikes in part 10 are how it earns that. **Revision 1** (below) answers the [independent review](2026-11-07-loadhigh-design-review.md) under [Ben's rulings](2026-11-07-rulings-design-review.md).

## The design in one paragraph

LoadHigh is a synchronous reactive script language: a game is scenes that own actors in fixed pools; scenes and actors run scripts that **wait** (`wait 60`, `wait until`, `await menu […]`, `race`/`par`), and one tick runs everything in a defined order. Three callables name the two facts a reader needs: `fn` (pure), `proc` (writes, can't wait), `task` (may wait, called with `await`). Static types with inference, records passed read-only or `inout`, enums, tagged unions with exhaustive `match`, fixed arrays with typed indexes, ROM tables, templates with typed holes, and modules carry TypeScript's ideas in a brace syntax; there is no heap, closure, recursion, stored reference, runtime string or float, so every program is allocatable. Arithmetic (8.8 `fx`, 16.8 `px`, wrapping ints with widening subtraction and multiplication), `sin`, `rand` and literal rounding are defined to the bit so a Rust interpreter over the typed source and the ROM agree at every tick boundary, which makes gbcli the other half of an oracle. The compiler lowers waits Céu-style into static trails and frames (sequence → union, parallel → struct, scenes → one big union), commits background writes in closed groups at VBlank, schedules HUD splits and raster bands behind a stated interrupt plan, assigns banks, and reports every budget in the author's units. Genre kernels and the runtime services (menus, dialog, fades, flicker) are LoadHigh modules; only the hardware layer (DMA, the queue drain, the handlers, SRAM) is assembly with a Rust model. The toolchain is a Rust workspace of I/O-free core libraries behind a thin `ldh` executable (`check`, `lint`, `budget`, `run`, `test`, `build`, `oracle`, `fix`, `fmt`, …) following the house CLI rules, with a diagnostics catalog grounded in the mistakes the bake-off agents made, each cited to its file and line.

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

## Edition 1: the proof slice (ruled)

Edition 1 takes **Pong, Sokoban and the one-screen platformer** (specs games 1–3) from source to ROM through the oracle. The other six games must stay **expressible on paper**: spike S4 transcribes them and every acceptance behavior but T6 (link) and A6 (GBC) as `test` blocks, so a flaw in the core is caught before anything is built on it. *Why (Ben):* a fast iteration cycle on the language design; expanding genre by genre shows what breaks and why. The three games were chosen because they exercise the whole language (waits, handlers, pools, records, `inout`, maps, tests) and the two simplest kernels (grid, platformer physics) while needing none of the heavy runtime (streaming, menus, dialog, save, link, raster).

**What the three games need, and edition 1 therefore builds:**

| layer | needed by games 1–3 | specified for the paper games only |
|---|---|---|
| language | every item but `raster`, `asm` and `rng`; every statement but `cut fade` (Pong's scene changes are implicit cuts), `suspend`, `music`; `inout`; `test` blocks with the portable statements and `power_cycle` | `raster` bands, `asm` items, `rng` streams, `suspend`, `cut fade`, `menu`, `say`/`dialog`, `camera` writes |
| types | the number rules, records, enums, arrays and `ring` (Sokoban's undo), `Kind?`, single kinds, `tileprops` | typed indexes in unions (the RPG), templates stored in variables, tables |
| runtime | shadow OAM with the DMA gate, the write queue with commit groups, the implicit scene cut, `ram` map shadows, font and `text`/`center`, a one-row top HUD (the window plus an LYC split), sfx through hUGEDriver | `double` back buffer, streaming and the edits log, spawn points, second window segment, `messages`, menus, dialog, fades, flicker, save/SRAM, songs, link |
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

## Status

Written 2026-11-07 by the Fable design agent (job leaf `KoDk06`); reviewed by Opus (`Ez7lUD`); ruled by Ben; revised (`U33DLI`). Next: the spikes (`fiFK44`), then the conviction review.
