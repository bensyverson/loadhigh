# LoadHigh design (2026-11-07)

The deep-dive design ruled for in [2026-11-07-decision-loadhigh.md](2026-11-07-decision-loadhigh.md), step 1 of the confidence plan ([2026-11-07-loadhigh-design-plan.md](2026-11-07-loadhigh-design-plan.md)). It folds in the [draft frame semantics](2026-11-07-frame-semantics.md) and is built on the bake-off ([findings](2026-11-07-notation-bakeoff-findings.md), [surface comparison](2026-11-07-surface-comparison.md), [prior-art survey](2026-11-07-prior-art-survey.md), `bakeoff/`). It is written to be attacked: every major decision states its rationale, the alternatives rejected, and the evidence; facts are marked [V] verified, [R] recollection, [I] inference. Nothing here has been compiled or run; the spikes in part 10 are how it earns that.

## The design in one paragraph

LoadHigh is a synchronous reactive script language: a game is scenes that own actors in fixed pools; scenes and actors run scripts that **wait** (`wait 60`, `wait until`, `await menu […]`, `race`/`par`), and one tick runs everything in a defined order. Three callables name the two facts a reader needs: `fn` (pure), `proc` (writes, can't wait), `task` (may wait, called with `await`). Static types with inference, records, enums, tagged unions with exhaustive `match`, fixed arrays, ROM tables, templates with typed holes, and modules carry TypeScript's ideas in a brace syntax; there is no heap, closure, recursion, runtime string or float, so every program is allocatable. Arithmetic (8.8 `fx`, 16.8 `px`, wrapping ints), `sin`, `rand` and literal rounding are defined to the bit so a Rust interpreter and the ROM agree at every tick boundary, which makes gbcli the other half of an oracle. The compiler lowers waits Céu-style into static trails and frames (sequence → union, parallel → struct, scenes → one big union), schedules VBlank commits, HUD splits and raster bands, assigns banks, and reports every budget in the author's units. Genre kernels (platformer, grid, top-down, shmup, battle, blocks) are LoadHigh modules an author configures with records and calls piecewise. The toolchain is a Rust workspace of libraries behind a thin `ldh` executable (`check`, `lint`, `budget`, `run`, `test`, `build`, `oracle`, `fix`, `fmt`, …) following the house CLI rules, with a diagnostics catalog grounded in the 54 concrete mistakes the bake-off agents made.

## Parts

| part | file | holds |
|---|---|---|
| 1 | [design/01-language.md](design/01-language.md) | goals and non-goals, a complete Pong, the surface decisions and their alternatives, every construct with an example, what is absent and why |
| 2 | [design/02-grammar.md](design/02-grammar.md) | lexical rules and the full EBNF |
| 3 | [design/03-types.md](design/03-types.md) | numbers, composites, templates, the `fn`/`proc`/`task` split, scopes, inference, what the types enforce about the machine |
| 4 | [design/04-semantics.md](design/04-semantics.md) | the frame semantics finalized, each change from the draft marked, the five rulings with recommendations |
| 5 | [design/05-runtime-kernels.md](design/05-runtime-kernels.md) | language vs runtime vs kernel, every runtime service, the six kernels, coverage of the nine games |
| 6 | [design/06-compilation.md](design/06-compilation.md) | pipeline, the LIR, Céu-style lowering, memory layout, banking, interrupt schedule, budgets, the `asm` hatch with `model`, the trace format |
| 7 | [design/07-toolchain-cli.md](design/07-toolchain-cli.md) | crate boundaries, the verbs and exit codes, `ldh test`, the gbcli protocol seam, determinism |
| 8 | [design/08-diagnostics.md](design/08-diagnostics.md) | message style, the diagnostics and lint catalogs with their bake-off citations, `fix` and editions, the formatter |
| 9 | [design/09-assets.md](design/09-assets.md) | authoring forms (`.pix`, PNG, maps, music text), the gbcli boundary, typed handles, budgets, agent workflow |
| 10 | [design/10-risks-spikes.md](design/10-risks-spikes.md) | sixteen risks, eleven spikes with PASS/FAIL written in advance |
| 11 | [design/11-open-questions.md](design/11-open-questions.md) | thirteen decisions that are Ben's, each with a recommendation |

## Top decisions

1. Braces and newline-terminated statements, not Tick's indentation (part 1).
2. `fn`/`proc`/`task`, with `await` only on tasks; `writes` and `waits` inferred and checked (parts 3, 4).
3. One IR (LIR) executed by the interpreter and lowered by the backend, so the oracle isolates code generation (part 6).
4. Kernels written in LoadHigh with an `asm` hatch that carries a `model` the oracle checks (parts 5, 6).
5. `ldh` depends on gbcli's `protocol` crate and never defines a twin wire type; asset conversion is gbcli's, asset *typing* and placement are `ldh`'s (parts 7, 9).

## Top risks

R3 (the VRAM write budget and the HBlank window are unmeasured and the streaming, commit and raster designs lean on them), R1 (Céu lowering's WRAM and cycle cost on real scenes), R2 (bit-exact agreement, especially signed fixed-point products), R6/R9 (fresh agents learn it and pick the right callable keyword), R7 (kernels in LoadHigh are fast enough). Details and spikes in part 10.

## Status

Written 2026-11-07 by the Fable design agent (job leaf `KoDk06`). Next: independent review (`Ez7lUD`), revision, spikes.
