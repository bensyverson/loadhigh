# A returned record's copies in std.platformer's tick (leaf U5nNAn)

Base commit 283fedbd, 2026-11-27. The leaf's hypothesis (r7grow85's asm reading): std.platformer's
`Hit` (6 bytes) is copied twice a tick, `touch` into `step` and `step` into `Hero`, for 40 to 90 M.
Measured, it is copied three times, and ldh-opt now removes two of the copies: coin8's worst tick
goes from 10,407 M to 10,319 M (−88 M).

## Where the copies were

Read in `cargo run -q -p ldh --example emit_asm -- fixtures/programs/plat.ldh` and
`cargo run -q -p ldh -- ir fixtures/programs/plat.ldh --json` (with `--passes none` for the
lowering's own). Each copy runs once a tick. `ld a, [nn]` and `ld [nn], a` are 4 M each, and
`ldh [n], a` is 3 M.

| copy | from | to | M a tick |
|---|---|---|---|
| (A) `touch`'s `return hit` | `touch`'s local `hit`, $C1F2–F6 | `touch`'s `ret`, $C1EC–F0 | 5 × 8 = 40 |
| (B) `step`'s `var hit = touch(..)` … `return hit` | `touch`'s `ret` | `step`'s `ret`, $C1C0–C4 | 5 × 8 = 40 |
| (B′) `step`'s `landed` | `step`'s local, $C1C5 | `hit.ground`, $C1BF | 8 |
| (C) `Hero`'s `let hit = platformer.step(..)` | `step`'s `ret`, $C1BF–C4 | temporaries T0–T5 | 6 × 7 = 42 |

`hit.ground` in `touch`'s `ret` was already dead (`step` overwrites it), so (A) and (B) move five
bytes, not six. Forwarding had already joined `step`'s local `hit` with its `ret` within the block.

## What was done

ldh-opt's forward pass gained a step of its own, after each round's forwarding
(crates/ldh-opt/src/results.rs; `Stage::Results`): a copy from one private frame place to another
becomes one place when the two never hold different values anyone reads.

- **Built where it is returned** (A, B′): a routine's local copied to the place it returns in, at
  its one `return`, is that place throughout.
- **Into the caller's destination** (B): `call f; d = f.ret`, with `f` called from that one site:
  `f` writes `d` where it wrote its `ret`.

What it holds to is in results.rs's head: only the renamed routine names the source; neither it nor
anything it calls (nor any routine the hardware layer calls) names the destination; the source is
written on every path before it is read or the routine returns; the routine runs no code but its
calls and never waits; and nothing between the call and the copy, or after the copy at the
`return`, names either place. Both places are private (ops.rs ▸ `Private`), so a destination whose
address is taken (`v = f(&v)`) keeps its copy. A built-in-place rewrite goes first, so `step`'s
`hit` becomes its `ret` before `touch`'s `ret` becomes `step`'s.

It runs as a step of its own because the effect check (effects.rs) computes the private bytes from
the program before each step: within one step with forwarding, an `Addr` that forwarding drops
(haiku-platformer's `&hit` for the inlined `touch_row`) made `hit`'s bytes state in "before", and
moving their stores read as a dropped effect.

(C) is left. Its destination is temporaries, which a callee cannot write (a call saves the live
ones and restores them), so removing it means reading `step`'s `ret` in place, across blocks: a
read of an absolute address is 1 M dearer than a temporary's on the backend's rows, which is why
forwarding (forward.rs ▸ `rank`) never makes that trade. It is worth at most 42 M a tick, less 1 M
for each field read on the tick's path (about 37 M on coin8's tick 8).

> **Corrected 2026-11-30 (leaves 0NnAAF, xIvSHR):** (C) is no longer left. ldh-opt's across.rs
> (06 Revision 2060) reads a private copy in place across blocks when every read the copy reaches
> can, so `Hero.every frame` reads step's `ret`. The same step does far more than (C): it also
> removes inlined routines' parameter copies read in later blocks (std.platformer's `touch`,
> `move_x`, `move_y`) and `pad()`'s press and release bools. Against fb5c870b, by
> `scripts/r7_figures.py` (gbcli 0.2.0): coin8 9,514 to 9,247 M, run-jump 8,112 to 7,804, stand
> 6,664 to 6,445, ceiling 8,148 to 7,856, goto 7,482 to 7,229. The composed 4/8/4/2 song
> (`scripts/music_song.py DIR 4 8 4 2`, `ldh build`, `scripts/rom_ticks.py ticks`) falls from
> 15,698 to 15,564 M at worst and 10,324 to 10,247 mean. The music app's ROM bank 0
> (`ldh budget --rom`) goes from 16,039 to 16,027 bytes.

## Figures

`LDH_GBCLI=$(command -v gbcli) python3 -I -B scripts/r7_figures.py WORKDIR`, gameplay worst (tick):

| scenario | before (283fedbd) | after | change |
|---|---|---|---|
| run-jump | 9,011 (35) | 8,923 (35) | −88 |
| stand | 7,482 (293) | 7,394 (293) | −88 |
| ceiling | 9,093 (28) | 9,005 (28) | −88 |
| coin8 | 10,407 (8) | 10,319 (8) | −88 |
| goto | 8,409 (31) | 8,321 (31) | −88 |

The display-off tick 0 also went from 11,957 to 11,869 M. The leaf's brief quoted coin8 at
10,410 M on main; this run read 10,407.

`python3 -I scripts/tick_shapes.py WORKDIR/plat.gb --tick 8 --input WORKDIR/coin8.input.json`
agrees: 10,403 M by the steps before and 10,315 M after (−88). By routine (own M): `platformer.touch`
1,653 → 1,613 (−40, copy A), `platformer.step` 99 → 51 (−48, copies B and B′), the rest unchanged.

## Other programs

Eight emitted-asm hashes moved (crates/ldh/tests/it/data/emitted-asm-hashes.txt), each program
shorter: plat.ldh (plain, marked, measuring) and examples/platformer and haiku-platformer
(`platformer.step`, `platformer.touch`), examples/scroller (`control`, `platformer.step`,
`platformer.touch`), examples/rpg (`build_order`, `living_party_count`) and examples/shmup
(std.sound's `pulse`, `period_at`). Sections named by diffing `emit_asm` output with the step and
without it.

## Tests

- crates/ldh-lower/tests/it/opt_results.rs: both shapes and std.platformer's chain on hand-made
  LIR, the step on the real fixtures/programs/plat.ldh, and ten refusals (a callee called twice,
  a callee that reads the destination, a callee's callee that reads the result, a result copied
  twice, a read between the call and the copy, a result some path leaves unwritten, a destination
  whose address the callee reads, a local read before it is written, two `return`s, a callee that
  runs other code). Each refusal's guard was proven by mutation: removing it fails exactly that
  test (target-local script, not kept).
- crates/ldh-oracle/tests/it/results_in_place.rs: the chain built and compared with the
  interpreter (warm, with the LIR checked to have taken both rewrites), and a pre-release program
  of aliases (`p = swap(p)` by address, `v = bump(v)` by value, a result used twice, a routine
  called twice a tick).

> **Corrected 2026-11-27 (review rv94-results):** the paragraph above overstated what the oracle
> tests proved. (1) The aliases program's `swap` and `bump` are each at most `INLINE_OPS` (16) ops,
> so both were inlined at every call and the only routine left was `run`: the rewrite fired on
> nothing, and the test agreed with the interpreter about a program results.rs never touched.
> (2) The chain test's "scan copies its local" and "step copies its hit" counted copies from a
> routine's frame to a place outside it, but a `ret` is inside the routine's own frame, so both
> counts were 0 before and after the pass: they asserted nothing about the built-in-place rewrite
> (the "step copies scan's Hit" count, a copy out of the callee's frame, was sound). Fixed in
> results_in_place.rs: the aliases program is padded past inlining, built-in-place is read as a
> copy from a local to the `ret` in a `return` block that is there in the lowering and gone after
> the optimizer (every program builds the local across a loop or a branch, so forwarding within a
> block cannot have done it), and the into-the-caller rewrite as a copy of the callee's frame out
> of the caller that is there before and gone after. Each of the four warm LIR checks (chain,
> aliases, and the reviewer's padded fields-back and self-step programs, the latter proving the
> by-address `h = step(h)` keeps its copy) fails when results.rs's `run` is made to return at its
> top (target-local mutation, not kept); the three ROM agreement tests are pre-release and repeat
> the LIR check first. opt_results.rs is hand-made LIR asserted directly, so it has no such gap.
