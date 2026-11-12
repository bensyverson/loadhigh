# Desugaring, one typing entry point and a typed IR (2026-11-12, thirty-first session)

**Status: direction agreed with Ben, not yet designed or planned.** Ben, 2026-11-12: "Yes, let's think about desugaring before checking. It would also help to formalize all the sugar rules. I just think we're not converging on a finished checker. We're only opening new issues." The next session designs and plans it (leaf below). Until then, per-position typing fixes are paused except false refusals.

## The problem

Seven reviews this session and last (rv33 to rv40) of the hard line on mixed-type arithmetic (question 384) and question 213 found the same defect again and again: **a rule exists, and some syntactic position never applies it.** Compound assignment disagreed with its plain form. An `if` used as an operand was unchecked. Array elements, table cells, parameter defaults, ring pushes, range bounds, indexes and shift counts took any type. Each fix added another hand-written path, and the next review found the next position. The surface the reviews probe is positions × rules × sugar forms, so fixing it cell by cell does not converge.

A second copy of the semantics makes it worse. The interpreter re-derives types the checker already decided, so they disagree. This happened with literal-only locals, a `Dir` held as a `u8`, fixed-point literals computed in `fx`, and tuples.

The inventory (`project/2026-11-12-sugar-inventory.md`, agent research, probes run with `ldh check` on a build of `d0c39ca` plus the then-uncommitted rv36 and `dir_vec` changes; leaves `L9qshO`, `3gw6qr`, `9ry7xR` and `DYhkPj` landed after it, so re-probe before citing a "silent" row) measured it:

- About 45 sugar forms. Most are already stated as equivalences in 03 and 04, but nothing applies them mechanically.
- 49 checker positions, judged by about eight separate paths:
  - `check_value`
  - `check_mismatch`
  - bare `mismatch`
  - `binary.rs ▸ mixed`
  - a second copy of the operator judge for compound assignment
  - a third for `min`/`max`/`clamp`
  - range bounds
  - per-statement count checkers
- D-LITERAL-RANGE alone is emitted from 17 sites in 10 files.
- `expr_expecting` passes the expected type into only 11 forms.
- 11 positions were still silent at the time, including:
  - `return 300` from `-> u8`
  - union payloads
  - non-literal argument narrowing (question 420)
  - conditions: nothing requires `bool`, so `if x` with `x: u8` checks clean
  - `repeat 1.5`
- 27 places in ldh-interp decide a type or a conversion themselves. Literals live on at run time untyped (`Val::IntLit`, `Val::FixedLit`), because the checker records no inferred type for the interpreter to read.

## The direction (recommended; for the next session to design)

1. **Formalize the sugar as a core language.**
   - The core is a small set of expression and statement forms, each with exactly one typing rule and one evaluation rule.
   - A table maps every surface form to its core form. It becomes a design part of its own, and every new feature must state what it desugars to.
   - The inventory's section 1 is the first draft of that table.
2. **Desugar before checking.**
   - A lowering pass turns syntax into core.
   - Each core node keeps its origin, the span and which sugar produced it. Diagnostics then still name `+=` and point at the right text; this is the one real cost of desugaring.
   - Some forms need a ruling on whether the core form's diagnostics are acceptable (inventory observation 3):
     - compound assignment's D-MIXED-TYPES against the core form's D-NARROWING at the store
     - a chained place `b?.hp -= 1`, which has no core form today
3. **One typing entry point.**
   - A single "check this expression against this expected type" function (bidirectional checking), called for every expression position.
   - A position nobody checks becomes structurally impossible rather than a review finding.
   - The ~17 D-LITERAL-RANGE sites and the operator judges collapse into it.
4. **A typed IR as the checker's output.**
   - Every conversion is explicit in it: a literal typed and rounded, a `Dir` as a unit `v2`, each cast.
   - The interpreter runs the IR and stops re-deriving types.
   - The backend compiles the same IR later, so it is not a third copy of the semantics.
   - 06:42-47 already sketches a LIR (`Bin(op, ty)`, `Cast`, `WaitUntil`, `WaitEdge`, `Fork`), but `ldh-ir` and `ldh-lower` are empty stubs, so this IR may be that LIR's typed upper layer.
5. **The existing tests are the oracle.**
   - ldh-check has about 2,340 integration tests, and every rv probe is among them.
   - The new pipeline passes the same suite. Convergence is measurable, and the classes of findings above can no longer arise.

## What this changes now

- **Paused:** filing or fixing per-position typing defects in ldh-check or ldh-interp, except false refusals (a legal program refused costs users now). A new typing finding goes to the refactor's test oracle as an ignored probe, not to a fix leaf.
- **Not paused:** work outside typing (the effects pass, kills and suspensions, help, the drawing model).

## Open for the design

> **Update (2026-11-12, thirty-second session):** the points below, and how a sugar form's diagnostics relate to its core form's, whether conditions require `bool`, question 420 and typing every literal, are ruled in rulings ▸ Fifty-fourth round. So is the `if` used as an operand: its arms meet in one type, overturning 03 Revision 93 (item 10). Still open: the migration order, which the plan decides.

- Which forms stay core: `??`, `?.`, template holes, `guard`/`let … else`, pool `for`, `race`/`par`.
- Whether literals get a value-carrying type (`IntLit(n)` already does; `FixedLit` did not, until fix36 read the literal's text instead).
- The migration order: desugar first and keep today's checker, or the entry point first. Each step must land green.
- What to do with the contradiction the inventory found in 03:93. "Compound assignment never changes the inferred type" stands next to Revision 89, which says it is a step, and question 230's example (`k = k - 1` makes `k` an `i8`) is overturned later in the same paragraph.
