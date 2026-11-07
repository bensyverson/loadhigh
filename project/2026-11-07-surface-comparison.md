# Surface comparison: Tick vs Gen-TS (2026-11-07)

Step 2 of [2026-11-07-semantics-plan.md](2026-11-07-semantics-plan.md). Both surfaces now sit on one set of rules, [2026-11-07-frame-semantics.md](2026-11-07-frame-semantics.md), so this compares **spelling only**:

- **Tick, revision 3** ([primer](bakeoff/primers/tick3.md)): an invented indentation syntax.
- **Gen-TS** ([primer](bakeoff/primers/gen-ts.md)): TypeScript, where a generator (`function*`) is a script that may wait and a plain function is one that can't.

Elm-TS (no waiting) is the control. The excerpts are the three hardest pieces the bake-off found, written by the main thread in all three, in [bakeoff/round3/](bakeoff/round3/):

| excerpt | stresses | Tick | Gen-TS | Elm-TS |
|---|---|---|---|---|
| `battle`: RPG round, nested menus with B to go back, act in SPD order | sequence and modality | 761 | 1,019 | 1,998 |
| `blocks`: one falling piece; DAS, gravity, lock delay, line-clear flash | a tight per-tick loop | 585 | 712 | 1,031 |
| `respawn`: scroller hero; control, death fall, respawn through a cut | phases of one actor's life | 278 | 463 | 559 |
| **total** | | **1,624** | **2,194** | **3,588** |
| primer | | 1,034 | 1,450 | 1,255 |

Tokens are approximate: `python3 -I scripts/tokcount.py --group project/bakeoff/round3` and the three primer paths, using the regex approximation, which overcounts TypeScript's braces and `yield*`. On this measure Gen-TS is 1.35× Tick and Elm-TS 2.2× Tick. Only the main thread wrote these, and it also designed Tick, so treat the comparison as indicative.

## What the excerpts show

- **Waiting is what halves the code, and both waiting surfaces have it.**
  - Gen-TS has the same structure as Tick line for line: the battle's `choose` loop, the hero's `race` between alive and dead.
  - Elm-TS needs a phase union and a dispatcher. In the battle that's seven phase kinds and a 40-line `switch`.
  - While writing Elm-TS's battle, I left a menu un-reopened after a "Not enough MP." message. It's fixed and commented in the file. That bug can't happen when the menu is a call inside a loop.
- **In a tight per-tick loop, all three are about the same** (blocks: 585 / 712 / 1,031). There, Elm-TS's cost is only the state record and the explicit flash and collapse phases.
- **Gen-TS's overhead is noise:** `function*`, `yield*`, `function* () { … }` around each `race` branch, and `held("right") ? 1 : 0` where Tick writes `held.right`. That accounts for most of its extra 35% here.

## The comparison that matters more than size

| | Tick | Gen-TS |
|---|---|---|
| Cost to learn | A new grammar. Every bake-off agent invented syntax: `break`, arrays, one-line statements, and `repeat` were all added here, during writing. | Every model already knows TypeScript. Only the library and the number rules are new. |
| Tooling an agent gets on day one | none; we write a parser, a type checker, error messages, a formatter | `tsc` type checking, language server, formatter. The round-2 RPG agent found two real bugs by running `tsc` against a stub. |
| Is the line between "waits" and "can't wait" enforced? | by our checker, once written | by TypeScript's types already: you can't `yield*` in a plain function |
| Number semantics (exact 8.8 and 16.8 math, truncation, wraparound) | ours by construction | **The hard part.** JavaScript numbers are doubles, so arithmetic must be rewritten by static type before running (e.g. `a / b` on `u8` becomes `idiv(a, b)`), using the TypeScript compiler API. That's a dependency (the `typescript` package), and a transform we must get exactly right. |
| What a valid program is | whatever we allow | a *subset* of TypeScript that the compiler must police: no escaping closures, no allocation after start, typed numbers only. `race(function* () { … })` branches are closures, which the compiler must lower to Céu-style resume points. |
| Reference interpreter | parser + type checker + evaluator + scheduler, from scratch | Node runs generators natively, so the scheduler is small. Cost: the arithmetic transform. |
| Compiler to Game Boy | we own the whole front end | we own the subset check and the lowering; parsing and type checking are free |

## Recommendation

**Gen-TS leads.** It keeps all of the waiting model's advantage over Elm-TS. It gives up about a third of Tick's compactness in return for zero syntax to learn, plus a free type checker, editor support and formatter. For an agent-first tool, those are worth more than the tokens: the bake-off's most consistent complaint was undefined syntax and semantics, not size. Tick remains a fallback if the TypeScript subset proves too hard to police.

**Two catches, for Ben's decision before step 3:**

1. **It needs a dependency: the `typescript` npm package** (Microsoft, Apache-2.0, no runtime dependencies of its own). It powers the arithmetic transform and the subset checks. Node 26 is installed here and runs TypeScript files directly by stripping types, so the interpreter needs nothing else. The house rule is to ask before adding a dependency.
2. **Where the interpreter lives.**
   - In gbhl as a TypeScript/Node package. That's the natural home for a Gen-TS front end.
   - Alternatively, alongside gbcli, which is Rust. That's harder, because the program to run *is* TypeScript.

   I'd recommend gbhl in TypeScript, with gbcli as the oracle's other side: the interpreter produces state traces, and gbcli runs the ROM and compares.

If both are approved, step 3 builds that interpreter on the semantics doc and the runtime stub, and runs Pong and Sokoban's acceptance behaviors as tests.
