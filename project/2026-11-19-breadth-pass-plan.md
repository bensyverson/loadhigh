# Plan: the backend breadth pass

2026-11-19, sixty-third session. Details leaf `PzHtoe` ("Detail the backend breadth pass from the survey") under stage 4 (`1n5eTd`), which Ben put inside stage 4 ahead of the agent-built examples (rulings ▸ Hundred-seventh round 1). **Imported 2026-11-19 under `1n5eTd`** (first leaf `KNZLgX`; the import dropped the last task, so `waitcallees` was added by hand as `XfwjIa`); the tracker is the plan from then on, and each breadth leaf blocks stage 4's gate `Z7K7GL`.

## Where things stand

`python3 -I scripts/build_survey.py` on main at 2e9b52b7 (2026-11-19, output `target/survey-s63a.txt`, not committed): 1,043 programs lower, 979 are refused at their first refusal across 92 constructs, 2 internal errors (both the recycle default-spawn shape that leaf `i1OUnK`/refuse63 turns into a checker refusal). By first refusal, all programs (real = every group but ldh-interp's test snippets):

| all | real | construct |
|---:|---:|---|
| 216 | 5 | a `var` of this type (no leaf layout: stored text, rings, records holding them) |
| 101 | 0 | a shift by a computed count (sound63 builds it this session, leaf `pxkDP6`) |
| 65 | 1 | a `race` with `finally` |
| 51 | 1 | this expression (unnamed) |
| 49 | 2 | a start value it cannot fold to a number |
| 28 | 2 | a menu's or dialog's `Choice` kept in a place (union63, leaf `uodumq`) |
| 24 | 1 | `goto … seamless` (seam63, leaf `HHg8Nu`) |
| 23 | 1 | this built-in (unnamed) |
| 22 | 0 | a top-level `let` it cannot fold |
| 20 | 0 | `allow tear` |
| 20, 19 | 3, 3 | this name, this call (unnamed) |
| 17 | 7 | a scene's `raster` |
| 15 | 6 | a `saved` var (save63, leaf `YIZDr7`) |
| 15 | 0 | `hud … overlay`; a stored text |
| 14 | 0 | an `if let` outside a proc, fn or task |
| about 30 | 1 | a call passing an argument of this type (KN's frame), summed over its parameter names |

> **Update 2026-11-20 (leaf `KNZLgX`, names64): the unnamed rows are named.** `python3 -I scripts/build_survey.py` on 8df73ac1 with the lowering's refusals naming their construct (crates/ldh-lower/src/naming.rs: an expression's kind, a name's resolution, a callee, a type's shape, and for a type with no layout the part inside it that has none): 1,395 programs lower, 659 are refused at their first refusal across 113 constructs (93 at this base before the naming). No row reads "this expression", "this built-in", "this name", "this call" or "a value of this type", and "a call passing … (KN's frame)" names the argument's type, not the parameter. The rows of 11 or more, and the real programs' rows that changed:
>
> | all | real | construct | leaf |
> |---:|---:|---|---|
> | 76 | 0 | a `var` holding stored text (`text`) | text values |
> | 51 | 3 | a start value it cannot fold to a number | starts |
> | 49 | 1 | a spawn as a value (`let b = spawn …` in a script) | actors |
> | 28 | 0 | a `var` holding an array of texts | text values |
> | 22 | 0 | `allow tear` | window |
> | 18 | 0 | a top-level `let` it cannot fold | starts |
> | 17 | 7 | a scene's `raster` | raster |
> | 16 | 0 | a stored text (a value of type `text`) | text values |
> | 15 | 0 | a `var` holding a ring of `uN`s | text values |
> | 15 | 0 | a scene's `hud … overlay` | window |
> | 14 | 0 | a use of a pool's name | actors |
> | 12 | 0 | the built-in `max` as a value (three or more arguments) | none |
> | 12 | 0 | a use of the built-in name `ticks` | none |
> | 11 | 0 | a `Dir` held in a temporary | frames |
> | 10, 10 | 0 | a call passing a pool, a pool of a protocol (KN's frame) | frames |
> | 9 | 2 | a call of the built-in `clear` as a statement (9 more for `blit`) | window |
> | 7 | 1 | a `var` holding a typed index (7 more a table row, 0 real) | none |
> | 7 | 1 | a `var` holding an array whose element is a record holding stored text | text values |
> | 7 | 1 | a call passing stored text (`text`) (KN's frame) | text values, frames |
> | 6 | 1 | stored text (`text`) held in a temporary | text values |
> | 4 | 1 | the built-in `first` as a value | actors |
> | 2 | 2 | a use of the built-in name `bg.pal` (a palette swap, help's flash recipe) | none |
>
> Text values hold about 158 programs at first refusal; the old 143-program `var` row was stored text (76), arrays of texts (28), rings (15), table rows and typed indexes (15, one an array of records holding a typed index) and records or arrays of records holding text (9). The rows marked none fall to no breadth leaf (a `max`/`min` of three arguments, `ticks`, a layout for `Row`/`Index` types, `bg.pal`). Each leaf has the rows as a job note.

The rest are 11 or fewer each. The session's own builders take five rows (shift, Choice, seamless, saved, and `for` over a range, 8); the leaves below take the others, grouped by the surface they touch, so that two of them rarely share a file.

## Order, and why

1. **Name the unnamed refusals first** (`names`): five of the top fifteen rows are unnamed messages ("this expression", "this built-in", "this name", "this call", "a value of this type") and "a `var` of this type" lumps several layouts; until they are named the survey cannot say what they need. Run it after this session's backend wave merges, since it touches files those builders own.
2. Then, in parallel by surface: **text values** (the largest row, and the one the RPG, the Japanese game and any text-led example need), **power-on starts**, **frames**, **race completeness**, **arithmetic**, **window segments and the drawing model**, **actors and references**. Each leaf re-runs the survey and reports its rows gone.
3. **`raster`** after its design check: the racer's raster bands are leaf `VUhtxg`'s design (the example kernels, `Jj4eY1`), so this leaf first checks whether 04's `raster` as written is what the racer needs.
4. **Waiting callees** last: "KN's callees never wait" is a deliberate property of the trail model (06 ▸ Trails); `emit`, `kill`, `goto`, `spawn` and `suspend` inside procs need a design pass on the ROM's trail shapes before building. *(Corrected 2026-11-20: this said "waits inside procs and fns", but no proc or fn can wait (D-PROC-WAITS); what they need is a non-local stop and the caller's turn. Question 908 (a) ruled them lowered in place at each call: [project/2026-11-20-waiting-callees.md](2026-11-20-waiting-callees.md), built in leaf `yT2iGn`.)*

What stays out: the single-program rows that are edge cases (an animation cycle past 255 ticks, more than N trails, a legend spawn argument, `settile`/`clear_edits` corners, a camera or spawn points over a `ram` map larger than the hardware's) go to `project/backlog.md` with what would un-park them; a named glyph waits for stage 5's fonts.

## The tasks

```yaml
tasks:
  - title: 'Name the backend''s unnamed refusals, and split "a var of this type" by layout'
    ref: names
    desc: |
      Why: the breadth pass ranks the lowering's refusals by the programs that meet them (scripts/build_survey.py; project/2026-11-19-breadth-pass-plan.md), and five of the top fifteen rows are unnamed messages: "this expression" (values.rs), "this built-in" (values.rs), "this name" (expr.rs), "this call" (calls.rs, stmts.rs) and "a value of this type"; "a `var` of this type" (216 programs) lumps stored text, rings and records holding them. An author meeting "the backend does not lower this expression yet" cannot tell what to rewrite, and the plan cannot tell what to build.

      What: every `unsupported(` site in crates/ldh-lower/src names its construct (the expression's or built-in's kind, the name's kind, the callee, the type), and "a `var` of this type" names the type's shape (stored text, ring, a record holding one, …). No behavior changes: only messages. Re-run the survey and write the new top rows into this plan's leaves as notes (`job note`), re-ranking them if the named rows change what comes first.

      Seams: crates/ldh-lower/src (the 171 `unsupported(` sites), the tests that match refusal text, scripts/build_survey.py's normalization (digits and quoted names folded).

      Risks: run after the sixty-third session's backend builders merge (they own composite.rs, statics.rs, calls.rs and others); message-matching tests in ldh-lower, ldh and ldh-oracle change with it.
    criteria:
      - no refusal message in the survey's output reads "this expression", "this built-in", "this name", "this call" or "a value of this type", in the survey run
      - the survey's new ranking is noted on each breadth leaf it changes
  - title: 'Text values on the ROM: stored text, rings and records holding them, non-literal say/menu texts'
    ref: textvals
    blockedBy: [names]
    desc: |
      Why: the largest refusal row, "a `var` of this type" (216 programs, 5 real), is mostly stored text and ring stores, with "a stored text" (15), "a say, dialog or menu text that is not a literal", "a `text` at a position not known at compile time" (8) and "a text of more than N glyphs" (8) beside it. spikes/s4/rpg.ldh's dialogue, the Japanese game (stage 5) and any text-led example need them.

      What: a `text` place (var, field, element, saved var) holds a literal or a template on the ROM as 04 ▸ A stored text in the interpreter says (the interpreter is the reference: crates/ldh-interp text.rs, text_copies.rs; the glyph buffer's limit is the tile map's 1,024 cells, `text_too_long` past it); rings as stores (03 ▸ Rings) in records and vars; say/dialog/menu of a stored text; `text` at a computed position. Layout per 06; the oracle compares what the trace carries (06 ▸ Trace format holds no text, so compare drawn cells through `screen`/`shown`).

      Already decided: 04 Revisions 238, 245, 266, 302 (copy-at-store semantics); the write queue's share rules (04 §7).

      Seams: crates/ldh-lower (composite.rs layouts, text.rs, text_waits.rs), crates/ldh-gb (text copier, queue), ldh-oracle tests.

      Open: text holes of enum, row, bool and fixed-point types wait on leaf `A85Bqk`'s ruling; build integer and text holes first.
    criteria:
      - a stored template copied from locals and shown later, a ring store in a record, and a say of a stored text each agree with the interpreter, in oracle tests
      - the survey shows no "a `var` of this type" row for stored text or rings
  - title: 'Computed power-on starts: var starts and top-level lets that do not fold'
    ref: starts
    blockedBy: [names]
    desc: |
      Why: "a start value it cannot fold to a number" (49 programs) and "a top-level `let` it cannot fold" (22) are a typical agent-written-game risk (a `var` started from a `fn` call or another `var`), met in help examples and many interpreter probes.

      What: power-on runs, in the order 04 ▸ Power-on gives (std modules' vars before the program's, file by file, declaration order), the code for every start the lowering cannot fold, and a top-level `let` that does not fold is computed once at power-on (04: every constant computed once, in declaration order; a faulting one is D-LET-FAULTS at check time). Where a `let` folds today it keeps folding.

      Seams: crates/ldh-lower (fold.rs, statics.rs, the power-on routine), crates/ldh-gb boot code, ldh-oracle tests.
    criteria:
      - a var started from a fn call, one from another var, and a non-folding top-level let read in a script each agree with the interpreter from tick 0, in oracle tests
  - title: 'Frames: locals live across a wait, if let outside a proc, composite arguments in a callee''s frame'
    ref: frames
    blockedBy: [names]
    desc: |
      Why: the lowering keeps a script's locals in temporaries that a wait does not preserve and passes only some argument types through a callee's static frame, so "a local live across a wait (frames are not built)", "an `if let` outside a proc, fn or task (its local in a frame)" (14), "a wait in a `for` body", "an `every N` whose body waits" and "a call passing X of this type (KN's frame)" (about 30 programs over its parameter names) refuse ordinary code. Agent-written games will hit these first.

      What: per-trail frames for script locals live across a wait (06 ▸ Trails; how S7's hand-lowering placed them is the reference), `if let`/`guard let` binders outside procs, waits inside a `for` body and an `every` body, and a callee's static frame for every argument type 03 allows (records, vectors, arrays, optionals, unions once union63 lands). Measure WRAM and R7 figures before and after (scripts/r7_figures.py): R7's gate must still pass.

      Seams: crates/ldh-lower (frames.rs, spills.rs, calls.rs, waits.rs, trail_code.rs), patterns.md errata.

      Out of scope: waits, `emit`, `kill` and `goto` inside procs and fns (leaf `waitcallees`).

      Risks: frames cost WRAM per trail; pools of actors multiply it. If the cost passes 06's budgets for a reference game, stop and report.
    criteria:
      - a local read after a wait, an if let in a script, a wait inside a for body and a call passing a record and an array each agree with the interpreter, in oracle tests
      - R7's figures stay under the gate (scripts/r7_figures.py), noted on the leaf
  - title: 'Race completeness: finally, break and continue out of a race, cut and suspend in a branch, named suspend, par, when handlers'
    ref: races
    blockedBy: [names]
    desc: |
      Why: "a `race` with `finally`" is the third-largest row (65 programs; timeouts with cleanup), and its neighbors are the rest of the structured-concurrency surface: `break`/`continue` out of a race, a `cut` or `suspend others` in a race branch or task, a named `suspend` (9), `par` (3), a `when` edge handler (5).

      What: each lowers per 04 §3 (race, par, finally's rules: runs on every exit, may not wait) with the interpreter's race.rs as the reference for exit order. Leaf `VCOSu8` (a general `finally` after any block) is the language side and is not built; build the race and par clause here so it can reuse the shape.

      Seams: crates/ldh-lower (races.rs, trail_code.rs, cuts.rs after seam63), crates/ldh-gb trail runtime.
    criteria:
      - race with finally at each exit (a branch winning, a kill, a goto), par, a named suspend and a when handler each agree with the interpreter, in oracle tests
  - title: 'Arithmetic breadth: fixed-point multiply and divide, wide products, vector times scalar, computed waits'
    ref: arith
    blockedBy: [names]
    desc: |
      Why: "a fixed-point `*` but by a constant power of two" (11), "a vector times a scalar other than a Dir's" (10), "a `*` product wider than two bytes" (9), "`/` or `%` of a fixed-point value or one wider than two bytes" (7) and "a `wait` of a computed or wide count" (8) refuse ordinary physics and timing code.

      What: general fixed-point `*`, `/`, `%` and wide products as runtime routines matching crates/ldh-tables exactly (saturation, rounding, the strict-shift rules), vector times scalar, and `wait n` with a computed or 16-bit count. Measure each routine's cycles; add rows to `ldh measure`'s cross-checks if it has them.

      Seams: crates/ldh-lower (fixed_mul.rs, vectors.rs, waits.rs), crates/ldh-gb math routines, ldh-tables (the reference).
    criteria:
      - each operator agrees with ldh-tables over an exhaustive or boundary-value vector set on the ROM, in oracle tests
  - title: 'Window segments and the drawing model: hud bottom and overlay, messages beside a top HUD, allow tear, a double map'
    ref: window
    blockedBy: [names]
    desc: |
      Why: `hud … overlay` (15), `hud bottom` (8), "a `messages` box beside a top HUD (a second window segment)" (7), a messages box that does not run to the last row, `allow tear` blocks (20) and "a scene's `map` of a double map" (3) are the remaining scene settings and drawing-model forms the ROM refuses; text-led and HUD-heavy examples need them.

      What: a second window segment (a mid-frame window move at a LY compare, as 04 §7 and 06 describe), `hud bottom`, `hud … overlay`, the messages box beside a top HUD, `allow tear { }` blocks (today only the scene-level flag lowers), and a `double` map as a scene's map. Measure the STAT interrupt's cost in R7's terms.

      Seams: crates/ldh-lower (settings.rs, text_box.rs after fix163, scene_maps.rs after seam63), crates/ldh-gb (the window split, STAT handler, queue).
    criteria:
      - each form agrees with the interpreter's frames or cells, in oracle tests
  - title: 'Actors and references breadth: kill of another actor, another actor''s field, pooled references, payloads, sprites cycle'
    ref: actors
    blockedBy: [names]
    desc: |
      Why: a `kill` of another actor (11, and 2 in procs), a field of another actor (4), a reference to a pooled actor, a reference kept in a `var` across a `goto` (7), arrays of references, an event's payload and `emit` with a payload (8), `any`/`all` over a pool parameter, a nested `for` over a pool, a destructuring `let`, `sprites cycle` (3; real 2) and `rand` of a named stream are the remaining actor-model rows.

      What: each lowers with the generation checks the interpreter makes (a stale reference is the dead-actor debug check on both sides; patterns.md's reference errata), `sprites cycle` per 04 §7 (question 450's order rule; scripts/sprite_cycle_sim.py is the model).

      Seams: crates/ldh-lower (refs.rs, recycle_refs.rs, protocols.rs, sprites.rs after parts63), crates/ldh-gb.
    criteria:
      - each form agrees with the interpreter, a stale reference stopping both sides alike, in oracle tests
  - title: 'raster on the ROM, after checking it against the racer''s design'
    ref: raster
    blockedBy: [names]
    desc: |
      Why: a scene's `raster` is the row real programs meet most after this session's builders land (7 real: spikes/s4/raster.ldh and help's bands and wave recipes), and the racer (05-kernel-racer) needs it.

      What: first check 04's `raster` against leaf `VUhtxg` (the racer's raster bands and sprite scaling, a main-thread design not yet done): if `VUhtxg` would change `raster`, stop and report rather than build twice. Otherwise lower `raster` per 04 and 06 (per-line SCX/SCY/palette writes from an HBlank handler), with its cycle cost measured.

      Seams: crates/ldh-lower settings.rs, crates/ldh-gb (STAT/HBlank handler; shared with the window leaf).
    criteria:
      - spikes/s4/raster.ldh builds and agrees with the interpreter, in an oracle test
  - title: 'Design waiting callees on the ROM: waits, emit, kill and goto inside procs and fns'
    ref: waitcallees
    blockedBy: [frames]
    desc: |
      Why: "`emit` in a proc or fn" (6), "`kill` in a proc or fn" (5), "`goto` in a proc or fn" (2) and a wait inside a proc are refused because the lowering's callees never wait (06 ▸ Trails: a callee runs to completion inside its caller's turn). 04 lets a proc do these, so the interpreter runs programs the ROM refuses.

      What: a design pass first: how a waiting callee's frame and resume point live on a trail (a callee stack per trail? inlining procs that wait?), what it costs, and what 06 should say; a dated doc, then leaves. The decision whether to build it in edition 1 or refuse it in the language is Ben's if the cost is high.
    labels: [decision]
    criteria:
      - a dated design doc under project/ states the shape, its cost and a recommendation, and Ben has ruled
```
