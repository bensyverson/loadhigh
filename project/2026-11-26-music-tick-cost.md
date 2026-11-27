# The music app's tick cost, and what a step is on the ROM (leaf dxb8Ne)

Base commit b4785699. Found by bandview2: `ldh measure` reports every tick of the music app over the
17,556 M-cycle frame (W-TICK-OVERRAN), so the ROM's tick is two frames and the band plays at half
the interpreter's tempo.

## What "120 bpm" means on the ROM

The step clock counts ticks, not frames. `sequencer.step` (crates/ldh-std/std/sequencer.ldh) counts
`clock.left` down once a tick, and `run()` calls it once a tick from every scene's `every frame`; a
step is `TICKS[6]` = 1,911 / 256 = 7.465 ticks at 120 bpm. In the interpreter a tick is a frame, so
the step is 7.466 frames. On the ROM a tick waits for the next VBlank after it finishes, so a tick
that takes 1.3 frames takes 2: the step is still 7.458 ticks (measured below), and as many frames as
the ticks take.

Measured with gbcli (`scripts/rom_ticks.py steps`: frames between changes of `clock.at`, 48 steps, from the
first step after the band plays; the layout map's `vars.clock.at`):

| | frames a step | frames a tick | ticks a step |
|---|---|---|---|
| base (b4785699) | 18.83 (min 14, max 28) | 2.46 | 7.458 |
| after this leaf | 11.88 (min 9, max 22) | 1.51 | 7.458 |
| spec (120 bpm) | 7.466 | 1 | 7.466 |

## Where a tick's cycles went (base)

`gbcli run music.gb --frames 120` to a checkpoint, then `gbcli run --frames 300 --profile --top 90
--read 'u16[0xC001]'`; each routine attributed to its declaration through the `.map` section names
(`FILE:LINE:WHAT`, as `ldh measure` does), cycles = profile T ÷ 4 ÷ ticks run (122). A tick's
tick-ticks word is `ticks` in the layout map (`$C001`, `u32`).

Per tick, averaged (M-cycles; the frame is 17,556):

| routine (declaration) | base | after |
|---|---|---|
| `run` (music.ldh:372), own | 8,657 | 1,459 |
| `run` with callees (the sequencer's `step` and four `perform`s) | 10,326 | 3,040 |
| `singing`, own (music.ldh:237; 4 a tick) | 1,680 | 464 |
| `awake`, own (music.ldh:173) | 847 | inlined into the above |
| `high` (music.ldh:230; 4 a tick) | (inlined) | 1,369 |
| `Mul32.byte`, `Mul32`, `Mul32S` (`32 * (i as px)`, 4 a tick) | about 1,400 | 0 |
| `PartsStep` (parts.asm, 4 parted sprites, nothing to stream) | 2,586 | 0 |
| `ObjActor` (the 4 actors' 16 objects each) | 2,656 | 2,654 |
| `paint_columns` with callees (draw.ldh:230) | 7,631 | 6,351 |
| `watch` (draw.ldh:137) | 1,159 | 1,035 |
| the Stage's tick (`P3_0`) with callees | 26,252 | 14,075 |

A tick is not a constant: a step begins every 7.46 ticks and two ticks of each step draw the
playhead's two columns (up to 16 cells written, 363 M each in `MapSetTile` plus the queue and the
comparisons around them), so the cost is two clusters:

| per tick, frames 120 to 420 | base | after |
|---|---|---|
| ticks run in 300 frames | 122 | 199 |
| median | 25,111 M | 11,772 M |
| mean | 32,784 M | 18,212 M |
| 90th percentile | 54,500 M | 34,241 M |
| worst | 65,510 M | 47,504 M |
| over a frame | 122 of 122 | 85 of 199 |

(`scripts/rom_ticks.py ticks`: gbcli's `--frame-budget`, a tick ending at the first frame in which the CPU
halts. `ldh measure --logic-ticks 300` still reports its worst tick as tick 9, the startup tick that
refreshes all four creatures' notes, 59,846 M, and 152 of its 299 ticks over the frame.)

## What was done (general first)

1. A constant factor is inline (`arith.rs ▸ scale`), where `*` called `MulU16` (250 M).
2. A computed index's element offset is that product (`indexed.rs ▸ scaled`), where it was a chain
   of 16-bit adds through HRAM temporaries (about 20 M an add, 7 to 10 adds an index).
3. A record argument at a computed index is passed by address (`calls.rs ▸ argument_parts`), where
   it was copied twice: `run` copied each creature's `Part` (35 bytes), `Inst` (23) and `Track` (28)
   two times at 12 M a byte, four times a tick.
4. `px * 32.0` is a shift (`fixed_mul.rs`), where it was a 350 M `Mul32S`.
5. A shift by a computed count is one `ShiftBy` op (`arith.rs ▸ shift_by`), 5 to 7 M a bit where
   it was a loop of blocks at about 45.
6. `PartsStep` returns at once while no part has a tile left (`parts.asm`, `PT_BUSY`).

## What is left, and the options

The mean tick (18,212 M) is still above a frame, and the step needs 7.466 frames of work in 7.466
frames: today's step is five light ticks of about 11.8k plus two drawing ticks of about 35k
(about 135k M against 131k M of CPU in 7.466 frames), and the ROM can only keep the tempo if every
tick fits its frame, since a tick that overruns waits out a whole second frame. So the tempo
cannot reach 7.466 frames a step by compiler work alone. The remaining cost is the app's drawing:
`paint_columns` and `column` (4,100 to 6,400 M a tick on average, and 15,800 M in a drawing tick for
four `column`s), `put`'s `seen` compare and `settile` (16 writes a tick), `ObjActor`'s 16 objects
a sprite (2,650 M), and `high` (1,370).

Options, each a decision for the app's owner or Ben, not for this leaf:

- **A. Restructure the drawing so a tick draws at most 3 to 4 cells and never rescans.** Lowering
  `WRITES_A_TICK` or the `*_CELLS` budgets alone makes it worse (measured on a scratch copy:
  CALM 4, BUSY 8, WRITES 8: median 20,784 M, 1.84 frames a tick; WRITES 5 alone: 22,718 M mean,
  14.25 frames a step), because a cell the tick had no room for is looked at again every tick
  (`short`, `looked`). The bit scan in `paint_columns` (`while (ev[i] & ((1 as u16) << k)) == 0`)
  costs O(k) shifts per iteration; scanning a shifting copy (`m >>= 1`) alone gave p90 34,241 to
  30,551 M, worst 47,504 to 43,803 M.
- **B. Make the step clock count frames elapsed**, so a tick that takes two frames advances the
  clock by two: a language or kernel decision (a built-in count of frames since the last tick,
  readable by `sequencer.step`; the interpreter's is always 1), after which the tempo is right
  whatever a tick costs, and a late tick sounds late, not slow.
- **C. Accept the tempo as the ROM's load makes it** and document it in the app's README.

Not done and measured as small: the sprite object loop (`ObjActor`, about 600 M a tick to save by a
fast path when a sprite is wholly on screen); the copy loop (`copy_runs.rs`, 12 M a byte, 6.5 with an
unrolled `inc c` form where the destination does not cross a page).

## Reproducing

```
cargo build -p ldh
target/debug/ldh build crates/ldh-interp/tests/it/music_app --out DIR/music.gb
gbcli run music.gb --dir DIR --session s --frames 120
gbcli run --dir DIR --session s --frames 300 --profile --top 90 --read 'u16[0xC001]'
```

`python3 -I scripts/rom_ticks.py ticks|steps|profile` produced the tables above (the base ROM was built from
b4785699's tree, the after ROM from this leaf's).

## Leaf phzzlw: the drawing spread (base commit 3c5c8c02, 2026-11-27)

Option A, done in `crates/ldh-interp/tests/it/music_app/draw.ldh` alone (music.ldh and 05's block are
untouched). A tick that plays untouched now draws at most `CALM_WRITES` cells, and no piece of
drawing is looked at twice:

- **The playhead is a move of one tint, not two redraws.** `tc` is the step the tint is drawn at, and
  every cell any path draws agrees with it (`band_id`, `creature_id`), so no step is left tinted. A
  move draws the new step's column, then wipes the old (`pw`, `pj`, `pu`: 32 cells a step in the band
  view, 28 in the creature view); a playhead that outruns the drawing skips the steps between instead
  of queueing stale columns.
- **Columns, sides and rows keep the place they stopped.** `paint_columns` draws a column's cells
  with running indexes (no `y * 20 + x`, no `<< k`), the sides and rows are cell spans (`sy/sx`,
  `ry/rx`), `put_at` has no `short` and nothing is re-looked at. A changed step is a bit in `mk[k]`
  and an entry in a 16-slot ring; a change of view sweeps `ca` over the 16 steps.
- **`refresh` is resumable** (`refresh_start`, `refresh_run`): a pattern turn or the startup refreshes a
  creature a tick (`rq`), a held key or a press the picked one at once, and the slow sweep (`heal`) four
  steps of one creature on a tick that drew nothing. The startup no longer marks every column, since
  ui.ldh's map is already the band view with no notes.
- **The rate follows the load.** `burst` (a touch, a change of view, a changed note) draws 16 cells a tick
  until what it left is drawn; otherwise `CALM_WRITES[singers]` is 5, 5, 4, 3, 2 cells for 0 to 4 rows
  with a note sounding (`tracks[i].note`), none on the tick a step begins while any sings, since that
  tick starts the notes. Each sounding row costs the sequencer's tick about 0.7k M, a cell about 1k.

Measured with `scripts/rom_ticks.py` on `ldh build`'s ROM of the music app (default song, no key
pressed; `ticks` over frames 120 to 420, `steps` over 48 steps; before is 3c5c8c02's tree):

| | before | after |
|---|---|---|
| ticks in 300 frames | 195 | 300 |
| mean, median, p90, worst (M) | 18,445, 12,091, 33,994, 43,757 | 15,445, 15,371, 16,279, 16,820 |
| over a frame | 88 of 195 | 0 of 300 |
| frames a step (`steps vars.clock.at`) | 11.69 (min 9, max 16) | 7.469 over 99 steps after the first, which is 13 (`--count 100`) |
| startup, `ticks --from 0 --frames 120`: ticks over a frame | 36 of 54 | 12 of 81 |
| the creature view playing (`var close: bool = true` build) | not measured | mean 12,733, worst 15,040, 0 over |
| Chooser, Flair, Options at rest (`goto` from Begin; `--from 300 --frames 600`) | | worst 12,039, 7,971, 6,454 |

`tests/it/music_ticks_rom.rs ▸ prerelease_timing_the_music_app_plays_untouched_a_tick_every_frame` holds
the ROM to it (no lagging frame and a tick a frame from frame 120; with 3c5c8c02's draw.ldh it fails
with 105 lagging frames).

How long a change of view takes to draw (ticks until nothing is left to draw, the interpreter, `expect
within N` with each file's own state; a scratch driver, not kept):

| | before | after |
|---|---|---|
| power-on | 29 | 13 |
| band view to the creature view | 32 | 27 |
| the creature view back | 26 | 24 |
| a pattern turn, default song (nothing to draw) | 3 | 5 |
| a pattern turn between two patterns with notes in every row | 29 | 28 |
| Stage to Chooser, Flair, Options (their stream and screens.ldh, unchanged) | 44, 53, 29 | 44, 53, 29 |

The default song's pattern turn takes two ticks more because the four creatures are refreshed one a
tick, where it was all four in one tick of 35k M.

### What this does not reach

- **A song with notes is over a frame whatever is drawn.** The default song is empty. With notes in the
  four rows (`defaults()` filled in a scratch build; every `EVERY` steps a note of that length) and
  drawing turned off, `rom_ticks.py ticks`: floor 13.4k M a tick (mean) against 10.3k, and the ticks
  that start two or three notes 21k to 25k M: 10 of 290 ticks over a frame for notes every 4, 8, 4, 2
  steps, 35 of 265 for a note every step (`sequencer.carry`, `settle`, `begin`, `singing`, a `DivU16`
  a tick). With the drawing on, 12 of 288 and 42 of 258, and the step 7.72 frames without drawing and
  7.84 with it (sparse), 8.47 and 8.67 (every step). So 120 bpm needs either the note-start
  work cut (std.sequencer and the sound kernel, not the app) or the step clock counting frames
  (option B, a decision for Ben).
- **The screens' paints are as they were.** Chooser, Flair and Options draw nothing while the band
  plays untouched, so their idle ticks are the floor above; the paint after a scene begins or a button
  is 16 cells a tick, 28k to 38k M (a pick_cell costs 1.1k M with its callees), which this leaf did not
  spread, because spreading it lengthens the scene change it was told not to.
