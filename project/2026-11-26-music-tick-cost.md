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
