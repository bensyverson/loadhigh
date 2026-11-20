# The backend's refusals, ranked by programs blocked (2026-11-19)

Leaf TLDxr4. Every refusal of the lowering is `LowerError::Unsupported`
("the backend does not lower X yet"); this ranks the 90 distinct constructs
by the programs that meet each as their first refusal.

Reproduce (about 1 minute; no gbcli, the lowering only; commit feebf37d plus
this change):

    python3 -I scripts/build_survey.py              # both rankings
    python3 -I scripts/build_survey.py --list       # each row's programs
    python3 -I scripts/build_survey.py --no-tests   # skip ldh-interp's tests

It runs `crates/ldh-lower/examples/build_survey.rs` over the inputs of
`scripts/untyped_survey.py` (S4 corpus and fixtures/programs, std, help
examples, design blocks, fixtures/parse) plus every typed program
ldh-interp's tests check (hook: `LDH_BUILD_SURVEY=DIR` in that crate's
`tests/it/support.rs`; each program counted once by content).

## Counts

| group | lowers | refused | untyped | skipped (does not check) |
|---|---:|---:|---:|---:|
| corpus (spikes/s4, fixtures/programs) | 24 | 3 | 0 | 4 |
| std | 8 | 0 | 0 | 0 |
| help examples | 51 | 41 | 0 | 0 |
| design blocks | 10 | 5 | 0 | 32 |
| fixtures/parse | 73 | 8 | 0 | 167 |
| ldh-interp tests | 830 | 969 + 2 internal | 0 | 0 |
| all | 996 | 1026 | 0 | 203 |

No accepted program is untyped. In the corpus group the three refused are `raster.ldh` (`raster`), `rpg.ldh` (`messages`) and
`round3-battle.ldh` (a `var` of a type with no leaf layout).

Two internal errors, both ldh-interp probes of a recycle pool's member whose
default spawns into the pool ("the checker's waits fact is Timed, the code's
Untimed"): `recycle_running.the_new_members_default_spawns_into_the_pool` and
`rv109_probes.rv109_a_recycling_spawn_from_a_half_made_members_default`.
These are crashes, not refusals; filed here for the integrator.

## Two caveats on the ranking

- The ldh-interp group is 1,800 test snippets, many one-line probes of one
  rule, so its counts say how much of the interpreter's test surface the ROM
  cannot yet run, not what a game needs. The ranking below gives both: "all"
  and "real" (every group but ldh-interp). The 150-odd real programs are
  mostly help examples, each a few lines.
- The lowering stops at its first error, so a program shows one refusal. There
  is no second pass: it would need the lowering to record a refusal and
  continue, which it cannot (a refusal is an `Err` returned up the stack with
  half-built state). Counts are programs blocked at their first refusal; a
  program past its first may meet more. Rerun after each fix to see the next.
  The 171 `unsupported(` call sites in crates/ldh-lower/src give the
  90 normalized messages seen here (digits and quoted names folded).

## The top 15 (by all programs; "real" in the second column)

Needs: M music app (examples/music), R rpg (spikes/s4/rpg.ldh), S shmup, K racer
(design 05-kernel-racer), J Japanese text game (stage 5; not built), A the
agent-built examples (TLRpK3; what they will write is unknown, so "A" marks
constructs a typical small game would use).

| rank | all | real | construct | who needs it |
|---:|---:|---:|---|---|
| 1 | 146 | 3 | a `var` of this type (a type with no leaf layout: ring stores, stored `text`, records holding them) | R (dialogue text), J, A; round3-battle; ldh-interp's ring_store, template and stored-text tests |
| 2 | 107 | 2 | a start value it cannot fold to a number | A (computed `var` starts); mostly interp probes of `Dir` sums, literals, kill |
| 3 | 98 | 0 | a shift by a computed count | no reference program; interp `fiftieth` probes (74); A when they scale by a variable |
| 4 | 70 | 3 | a scene's `messages` | R (rpg.ldh), J, any text-led A; help recipes choice and text |
| 5 | 63 | 1 | a `race` with `finally` | no reference game; interp race and recycle tests; A (timeouts with cleanup) |
| 6 | 51 | 1 | this expression (unnamed refusal in values.rs) | interp chain tests; unknown, needs a name |
| 7 | 41 | 12 | a scene's `voices` | M (first refusal at music.ldh:344), A with sound; the most-needed construct by real programs (12 of 150) |
| 8 | 23 | 1 | this built-in (unnamed, values.rs) | interp pool and type probes; unknown, needs a name |
| 9 | 21 | 1 | `goto … seamless` | M (screen changes), A; help recipes |
| 10 | 20 | 2 | a value of this type (no scalar form) | J, A; help types, template-hole examples |
| 11 | 20 | 3 | this name (unnamed, expr.rs) | help flash and palettes recipes (palette names); interp seamless tests |
| 12 | 19 | 0 | `allow tear` | interp blit and clear tests; A with a drawing model |
| 13 | 18 | 0 | a top-level `let` it cannot fold | A; interp const tests |
| 14 | 17 | 7 | a scene's `raster` | K (racer), `raster.ldh`, help bands and wave recipes |
| 15 | 17 | 3 | this call (unnamed, calls.rs and stmts.rs) | help aim, fade, scenes recipes; interp blit and clear |

By real programs the order differs: `voices` 12, `raster` 7, `saved` 5
(help saving recipe and codes), then `var` of this type, `messages`, this
name, this call (3 each), a start value it cannot fold, a value of this
type, an event's payload, `sprites cycle` (2 each).

Also in the 16 to 25 range by all programs: `hud overlay` 15, a stored text
15, an `if let` outside a proc 14, a `saved` var 13, a `kill` of another
actor 11, a fixed-point `*` by a power of two 11, a vector times a scalar 10.
The full table of 90 is the script's output.

## What this says

1. Five refusals have unnamed messages ("this expression", "this built-in",
   "this name", "this call", "a value of this type") and 5 of the top 15 are
   among them, 153 programs together. Naming them (one message per construct)
   would sharpen the next survey; until then they cannot be ranked by need.
2. `voices` is the construct real programs meet most (12 of about 150) and the
   one that blocks the music app; `raster` and `saved` follow. All three are
   already on stage 4's list (patterns.md rows pending; see the stage-4 rest
   plan).
3. Typed-layout refusals (a `var` or value of a type with no leaf layout:
   stored text, rings) are the most common first refusal overall, almost all
   from interp tests of text and ring stores. They block `messages` and the
   Japanese game's text too.
4. A computed shift count and a start value that does not fold are
   frequent in tests but met by no reference program; they are a typical
   agent-written-game risk (TLRpK3), so worth watching in its first output.

The ranking is a snapshot; the numbers change with every lowering fix, and
the script is the source.
