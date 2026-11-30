# The music app's tick cost, and what a step is on the ROM (leaf dxb8Ne)

> **Correction (2026-11-30, leaf `RI4cLy`):** a 32 × 32 sprite is 8 objects (4 columns of 8 × 16), not 16 as this note says.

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

## Leaf nWdjSb: note starts (base commit f3540864, 2026-11-27)

Ben ruled the note-start work is cut first and the elapsed-frames step clock (option B) is not built.
This leaf cut what it could find, general first, and **did not reach either criterion**: with notes
the worst tick fell from 24.7k to 21.5k M of a 17,556 frame, and the number of ticks over a frame did
not change. What remains is below.

Songs, all in a copy of the app whose default song is rewritten (`scripts/music_song.py DIR E0 E1 E2
E3 [--no-draw]`: row r plays a note every Er steps, each as long as the gap; the Rust twin is
`crates/ldh/tests/it/music_ticks_rom.rs ▸ composed_app`). Built with `ldh build DIR --out OUT/music.gb`
(OUT with a `.gbcli/` in it), measured with `python3 -I scripts/rom_ticks.py ticks OUT/music.gb`
(frames 120 to 420) and `... steps OUT/music.gb vars.clock.at --count 100` (the mean below is the
steps after the first four, which the start-up lags). "Before" is f3540864's tree, built in a scratch
worktree; frame counts and cycles are the emulator's, so a loaded machine does not move them.

| notes every 4, 8, 4, 2 steps | no drawing before | no drawing after | drawing before | drawing after |
|---|---|---|---|---|
| ticks in 300 frames | 290 | 290 | 285 | 290 |
| mean, median, p90, worst (M) | 13,410, 12,971, 14,511, 24,694 | 11,267, 11,217, 11,694, 21,462 | 16,033, 15,725, 17,217, 25,695 | 13,891, 13,723, 14,467, 22,571 |
| over a frame | 10 of 290 | 10 of 290 | 15 of 285 | 10 of 290 |
| frames a step (steady) | 7.708 | 7.708 | 7.812 (max 11) | 7.708 (max 9) |

| a note every step | no drawing before | no drawing after | drawing before | drawing after |
|---|---|---|---|---|
| ticks in 300 frames | 264 | 265 | 257 | 265 |
| mean, median, p90, worst (M) | 14,643, 13,178, 23,295, 24,769 | 12,254, 11,235, 20,615, 21,495 | 17,256, 16,104, 24,296, 25,770 | 14,901, 13,941, 21,724, 22,604 |
| over a frame | 36 of 264 | 35 of 265 | 43 of 257 | 35 of 265 |
| frames a step (steady) | 8.458 | 8.458 | 8.635 (max 11) | 8.458 (max 9) |

The floor fell 2.1k M a tick and the worst tick 3.2k, but a tick that starts three or four notes is
still 21k to 22k, so every step that starts notes still has one two-frame tick and the step is 7.71
frames (spec 7.47) or 8.46 (spec 7.47). Drawing no longer adds to the lag: the steady step with drawing
on is the one without.

### What was done

1. **A byte `/` and `%` is `DivU8`** (`ldh-gb/src/div.asm`, `arith.rs ▸ div`), eight steps where
   `DivU16` took sixteen, and no high bytes stored: 577 to about 125 M a division. `settle` did two on
   every tick the wave sounds (DivU16 was 903 M a tick of the profile below).
2. **`settle` divides nothing** (`std/sequencer.ldh`): the wave's level steps when `since` is `pace` or
   twice it, found by comparing; `v != .wave` is tested before the part's and the track's fields.
   05's listing carries the same text. What the sequencer sounds on a tick is unchanged (the sound
   tests, the audio-log comparisons and the other users of std.sequencer are as they were).
3. **A field through a pointer after another through the same pointer steps `HL`** (`ldh-gb/src/track/
   ind.rs`, run by the register tracker): `rarg`'s prologue (`ld hl, PTR` / `ld a, [hl+]` / `ld h, [hl]` /
   `add k` / `ld l, a`, 13 to 14 M) is `inc l`, `dec l` or `inc hl` (up to three) or a short add from the
   last one, when neither `HL` nor the pointer's two bytes changed since and the flags and `A` allow
   it, as A1's shortcut does. It reaches every program that reads fields through a parameter: the
   platformer's tick 1 fell from 13,160 to 12,978 M and its display-off tick from 17,599 to 17,425
   (`measure_display_off.rs`'s pinned figures moved with it). It needs the two reads to follow each
   other in one straight line, and the lowering ends a line at every `if`, so most of std.sequencer's
   reads do not (below).
4. **`run` calls `perform` four times** (music.ldh, and 05's listing, which a test holds equal), not in
   a `for` over `i`: each row's `tracks[i]`, `piece.insts[i]` and `piece.patterns[src].parts[i]` is a
   constant, where a computed index of a 23, 28 or 35 byte element costs 60 to 100 M (`run`'s own
   1,466 M a tick fell to 590). That is the biggest single piece here, 1.0k to 1.1k M a tick, and it is the
   app's, not the toolchain's.

Tried and left: `ROWS[i]` for `high`'s `32 * i` (-40 M a call, not kept); `ldh-opt`'s `INLINE_OPS`
from 16 to 48 or 80 (-560 M a tick on the mean and -770 on the worst; a global change to every
program's code size, so it wants its own leaf, and a call-with-constant-arguments rule would be the
form to try).

### Where the spike tick is

Profile of one tick that starts four notes (frames 126 to 128 of the sparse song, drawing on, with
changes 1 to 3 in and 4 not yet, `rom_ticks.py profile OUT/music.gb 1 --frames 3 --from 126`): `begin` with its
callees is 10.8k of the tick's 23k M, 2.7k a note: `begin` itself 2,461 for four, `strike` 2,107,
`sing` 2,076, `sound.pulse` 1,190, `tone` 870, `period_at` 597, `sound.noise` and `wave` 570 more. They
are not dominated by any one thing: each is 20 to 40 field reads and writes through a pointer
parameter (`t`, `inst`, `part`), 13 to 16 M each, and calls with five or six parameters. The
floor tick (the 4 tracks' `perform`, 4 actors' `high` and `singing`, the sprite loop) is 11.3k without
drawing.

### What remains, and what would reach it

A tick that starts four notes needs about 5k M less (21.5k to 17.5k) with the app's drawing as it
is, and note-start work as it can be found in the library and the app is about a third of that. The
rest is the compiler's code for a field through a pointer, which a `ldh-gb` change could halve:

- **Cache the pointer across a block.** The lowering ends a straight line at every `if`, so the
  tracker restarts `HL` at each branch; most of begin, strike and sing is short blocks. Carrying the
  pointer through a join (all predecessors agree) or keeping the two or three live pointers in `BC`
  and `DE`'s spare half are the two forms; both are register allocation.

  > 2026-11-27 (leaf Im7MIu): the first form is built (ldh-gb track/meet.rs, on by default). It took 200 to 250 M off the note-start tick's mean and about 600 M off its worst, and no tick fewer over the frame (2026-11-27-pass-design-provocations.md ▸ the experiment's result).
- **A copy through two pointers** (`t.env = inst.env`, five of them in `strike`) is two prologues a
  byte, about 31 M against 8 for an absolute copy; `copy_runs.rs` only loops a run from a pointer to
  an absolute place.
- **Computed indexes** (`piece.patterns[source].parts[i & 3].resting` in `awake`, 60 to 100 M each, in
  `high` and `singing`, 2.6k M a tick together) cost what the unrolled `perform` loop did. A
  constant-argument inline rule, or a bound on `i & 3` that lets the multiply be `ld`/`add`, would take
  most of it; in the app, a mask of resting rows refreshed at the start of the first actor would too,
  but every place that edits `resting` or the source pattern would then have to agree with it.
- **Or option B** (a step clock counting frames), which Ben ruled against for now.

### Tests

`music_ticks_rom.rs` holds the untouched song to a tick a frame as before
(`prerelease_timing_the_music_app_plays_untouched_a_tick_every_frame`, still green) and has two red
probes for the songs above, `a_song_with_notes_plays_a_tick_every_frame` (15 lagging frames of 300
before, 10 after, with drawing) and `a_note_on_every_step_plays_a_tick_every_frame` (43, then 35), which
stay `#[ignore]` as red probes (not `prerelease_`, so the pre-release suite is not red) until a later
leaf brings the tick under a frame. New: `gb_track_ind.rs` (the tracker's rules on hand-written
code), `gb_track_pointer.rs` (ROM against interpreter), `div_u8.rs` (the routine each width calls, and
every pair of edge values against the interpreter), `seq_settle.rs` (no division in `settle`).

## 2026-11-27 — The note-start path lightened (leaf l8a1Y8)

Base 2294a94e (steps 4.1 to 4.6a in). This doc is still open, so the section lives here. Each change was
measured alone against that base; frame is 17,556 M.

Reproduce, per song (`scripts/music_song.py S 4 8 4 2`, and `S 1 1 1 1`):

```
python3 -I scripts/music_song.py S 4 8 4 2
target/debug/ldh build S --out O/music.gb
LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I scripts/rom_ticks.py ticks O/music.gb --worst 3
LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I scripts/rom_ticks.py profile O/music.gb 1 --from 182 --frames 2
```

| change | worst tick 4/8/4/2 | worst tick 1/1/1/1 | kept |
|---|---|---|---|
| base | 19,017 | 19,040 | |
| 1. strike's copy of the instrument (`t.env`, `t.low`, `t.wobble`) deleted outright (an upper bound: nothing reads the copy then, and the wave's level steps and an arp's and wobble's pitch would change) | 18,680 | 18,703 | no |
| 1b. `t.env = inst.env` only on the wave voice (the only reader of `t.env`) | 19,021 | 19,044 | no, +4 M: the test costs what three byte copies do |
| 2. period table / division | not built | not built | no |
| 3. the actors' `pos = (0, high(i))` skipped on a step's first tick (`clock.fresh`) | 16,863 | 16,886 | yes |

Findings against the brief:

- **The envelope copy is small.** `sound.Env` is three bytes, so strike copies five bytes in all (env,
  low, wobble), not twenty: deleting the whole copy saves 337 M, not 600. A true reference (settle and
  carry reading `inst`) would also change what a note does when its instrument is switched mid-note
  (`t.env` is "as the note was struck"), so it is not kept; with it, the worst tick would still be
  18,680.
- **There is no 16-bit division in the note-start path.** `period_at` is a table read and one 8x8
  multiply (about 184 M a call, three calls a tick); the only division in the sequencer is `sound.glide`'s
  slide-in count, which this tick's profile does not enter (no `DivU16` row). A per-song period table
  needs state and would be a new std member or a new field; at about 230 M a note it would not close the gap
  alone, so it was not built.
- **The bob was the lever.** `high` ×4 cost 1,716 M own on every tick; the actors now set `pos` except on
  a step's first tick (`clock.fresh`, the tick that starts notes), so the one-pixel bob and any
  `close`/`solo`/`pick` move land one frame late, once a step. music.ldh and 05-kernel-sequencer.md's block
  carry the same edit; `fixtures/parse/design/05-kernel-sequencer.L117.ldh` re-frozen.

After step 3: worst tick 16,863 M (4/8/4/2) and 16,886 M (1/1/1/1), both under the frame, 0 of 300 ticks
over a frame in each (`rom_ticks.py ticks`: 1.000 frames a tick). `ldh test crates/ldh-interp/tests/it/music_app
--on both --wall-guard 3600`: 59 pass, 0 diverged. The two red probes
`a_song_with_notes_plays_a_tick_every_frame` and `a_note_on_every_step_plays_a_tick_every_frame` ran
green (`cargo test -p ldh --test it music_ticks_rom -- --ignored`) and are un-ignored. The earlier
paragraph above that keeps them `#[ignore]` is superseded. The default `--wall-guard` (60 s) stops a full
`--on both` run of the app partway (M25 here, M37 on the unchanged app), so pass `--wall-guard 3600`.
