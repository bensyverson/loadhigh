# S21: the vertical slice (in progress)

Leaf `130bMT`. Built from S17f (the halt-paced stream), S18 (the render), S20 (the arena).
This note grows as each piece lands; each figure has the command that reproduces it.

## The bake is bit-identical to the PC model

S21's first run found four faults in the skeleton, none a design problem (commit "Fixes four
bugs in S21's bake"): the bake loop enabled the timer interrupt but waits on VBlank's refill; the
envelope step was skipped one sample in 256 (a 16-bit compare done byte by byte); the sine table
was not page-aligned though the render builds its address as `HIGH(SineTable)` plus a low byte;
and the pack step tested a flag its callees had overwritten and never cleared its pending nibble.
Each was found by comparing the device's state with the model at a chosen sample (peak 229 once
the render was right, matching `CHORD_PEAK`).

[V: `gbcli run spikes/s21/build/s21.gb --session S --from boot --patch RunMode=$01 --patch
RunShare=$02 --until "[wBakeDone]" --frames 60000`, then `gbcli sav` and a byte compare of
SRAM $2000.. against `spikes/s21/include/chord.bin`] **0 of 8,912 bytes differ** (the LDP1
header and the packed levels). The bake finishes at frame 17,797.

## The frame budget and the cost

[V: `gbcli run ... --to BakeLoop`, then `gbcli run --session S --frames 600 --frame-budget` with
RunShare 1, 2, 3] a frame is 70,224 T. Active T a frame, mean: **26,171 at 1 sample a frame,
52,045 at 2 (74%, max 52,816; lag 0), 64,981 at 3 (lag on 299 of 599 frames)**. So a sample costs
about 25.9 K T (S18: 2,231 M-cycles a pad note at Ctrl 1, three notes, plus the sum and the pack),
two samples a frame is the most that keeps lag at zero, and it leaves 17.4 K T a frame (25%) for
the UI and the VBlank handler.

The two-pass Ctrl 1 bake is 35,584 chord samples, about 920 M T of CPU: **17,797 frames, 4.9
minutes at two samples a frame**, against S18's single-pass Ctrl 8 estimate of 58 s for the same
chord (3.8 times more; the price of byte-identity with the PC model, which needs Ctrl 1, and of
finding the peak on the device). The decision leaf has the choice between this, a Ctrl 8 bake
that is close to but not byte-identical with the model, and a PC-baked ROM library.

## The progress bar

It filled twice as fast as the bake: the cell subtract used `sbc a, 0` where it needed the high
byte of `BAR_STEP` (2,224 samples a cell, both passes). Fixed, and the last sample's cell is
filled at the publish. [V: `gbcli read "[wBar]"` every 2,000 frames of the same run: 1, 3, 5, 7,
9 (pass 2 starts), 10, 12, 14, then 16 at `wBakeDone`, frame 17,797.]

## The halt-paced playback

`spikes/s21/include/halt.asm` (RunMode 7) plays the baked chord from SRAM through S17f's stream.
IME is off, the timer paces the slices, and **one copy of the 16-slice stream per pitch** (the nops
and TMA values are per pitch: `make_pitch.py`'s pattern, via `make_data.py`'s `stream.inc`) holds the
landing; a note change is a jump to that pitch's prologue at a block boundary (`NoteGo`). The pattern
has eight distinct pitches (-5 to +12 semitones), each the odd `2048 - x` nearest the interval.
The slices' work is `AppTick`: it polls LY for VBlank and runs the song, the step clock and the dot in
**three stages, one a slice** (`PlayPulse`, `PlayNoise`, `PlayRow`), never in the block's last slice
(that one carries the wrap, bank and note-change bookkeeping). `LATE_CHECK` (on) makes every slice
count itself late when the timer's flag is already set at its HALT, 32 T a slice.

**The landing is per pitch** [V: `python3 -B -I spikes/s21/calibrate.py`, 16 of 16 bytes at one
(RunDelay, RunPad)]: the table is in `include/landing.inc`:

| pitch | semitones | n | byte | delay, pad |
|---|---|---|---|---|
| 0 | -5 | 341 | 1,364 T | 24, 1 |
| 1 | -3 | 303 | 1,212 T | 20, 0 |
| 2 | 0 | 255 | 1,020 T | 14, 0 |
| 3 | +3 | 215 | 860 T | 9, 0 |
| 4 | +4 | 203 | 812 T | 7, 2 |
| 5 | +5 | 191 | 764 T | 6, 0 |
| 6 | +7 | 171 | 684 T | 3, 2 |
| 7 | +12 | 127 | 508 T | 29, 2 |

(S21's prologue differs from S17f's, so the figures differ from S17f's; at n = 127 a landing exists at
two delays 33 apart.)

**Late slices** [V: `python3 -B -I spikes/s21/verify.py 600`, a held note per pitch, the VBlank work,
song and dot running]: **0 late in 600 frames at pitches 0 to 6 (n 171 to 341); at n = 127, 142 to 219
in 300 to 600 frames**, all of them in the VBlank stages (patching the three stages out gives 0).
The pattern [V: `python3 -B -I spikes/s21/pattern.py`, 2,300 frames from the baked checkpoint]: **lag 0**
(active mean 16,405 T a frame, 23%; max 27,528, 39%), **62 late slices, all in the +12 step**.

## What the slice scheduler must satisfy

- The slice's budget is 4n - 188 T (S17f), less what the app spends before the work: with `AppTick`'s
  poll (56 T normal, 150 T in a VBlank branch) and the late check (32 T), a VBlank stage may spend
  about 4n - 188 - 32 - 150 T. **At n = 255 that is 650 T; at n = 127 it is about 140 T**, and the
  song's pulse step (130 T average, about 200 on a song frame), the row step (105 T, 250 on a step
  change) and the noise step (55 T) do not all fit. The top pitch needs the VBlank work in steps of
  about 100 T, or a pattern that stays at n >= 171 (+7 semitones, budget 496).
- The budget falls with the pitch: a note's slices have 1,176 T at -5 semitones and 320 T at +12.
  The scheduler must know the pitch it runs at, not only the slowest slice.
- **The sample's end address aliases across banks** (bank 2's `$A2D0` is also bank 1's `$A2D0`): the
  end check is armed only when the stream is in the end's bank.
- gbcli's conditional breakpoints cannot read IF late in a frame (a documented gap: "IF is unknown
  late in a mode 3"), so the stream counts its own late slices; the first overrun run of this note
  (conditional breakpoints, read as "0 late") was void for that reason and is not cited.

## The cache and the second boot

[V: `gbcli run ... --patch RunMode=$07`, then `gbcli power-cycle --sav local/s21/baked.sav` and 120
frames] a cached cart boots with `wCached` 1 and `wBakeDone` 0 and the stream is live at about
frame 10 after the validation, against 17,797 frames for the bake.

## The pattern is capped at +7 semitones

The +12 step (n 127, a 320 T slice budget) overran in the VBlank stages, so the pattern's +12 step is
now +5 and the stream has seven pitches (-5 to +7; n 341 to 171). [V: `python3 -B -I
spikes/s21/verify.py 600`: **0 late slices in 600 frames at all seven pitches**; `python3 -B -I
spikes/s21/pattern.py`: **lag 0, 0 late slices in 2,300 frames**, active mean 15,907 T (23%), max 21,332.]
The top of the range is a finer VBlank schedule (steps of about 100 T), not built: the +12 needs it.

## Held notes, an off-grid end, a chord change, the fade

The halt-paced engine now carries S21's scripted actions (`include/halt.asm`: `RunAct`, `RunCut`,
`RunFade`, `RunStep2`; `HaltTick` runs at each block boundary only while a countdown or a restore is
pending, so the common path pays about 28 T). `RunCut` counts groups of 4 blocks (128 samples), so one
byte reaches 4 s.

- **Held 1, 2, 3 slices** [V: `python3 -B -I spikes/s21/held.py`, exit 1 if the release lands more than
  256 samples from the model's end]: the recording matches the model's `unroll(loop, k)` (high-passed,
  resampled to the stream's 8,224 Hz, which is 2^21 / 255 and not 8,192), median window correlation 0.80 to
  0.81, and the release ends 125 samples from the model's end for k = 1, 2 and 3 (a slice is 8,192).

> **Correction (2026-11-22, same session).** The first version of this section said the note's length was
> `prefix + k slices` exactly. It was prefix + **k + 1** slices: `BlockEnd` wrapped whenever `wSlices` was
> nonzero, so `RunSlices` = k played k + 1 slices (the gated path's `wSlices` counts slices, the halt-paced
> one counted extra wraps). My first check was blind to it: the loop repeats, so a recording a whole slice
> late still correlates with the model through the loop, and it only showed in the release (8,067 samples
> late). Ben found it by ear (the held files sounded identical; `scn-change` ended abruptly because the new
> note, now longer than the recording window, was cut off by the take). Fixed in `BlockEnd` (wrap only when
> `wSlices` >= 2), and `held.py` now fails on the release's position. The pattern's notes, which
> were meant to be one slice (2.17 s in a 2.2 s step), had been playing two (3.17 s), so every note was cut
> by the next step in its second slice and **never reached its release**; the "cuts only its last 40 ms"
> claim in the leaf's note of 2026-11-22 07:51 held only after this fix.

- **Off the grid, and short** [V: `python3 -B -I spikes/s21/scenarios.py`]: `RunAct` 1 jumps to the loop's
  end (the tail) at the cut. A cut 1.67 slices in matches the model (the unrolled note to the cut, then the
  baked tail) at 0.74 before and 0.64 after, which equals the tail's match in the held notes; a cut at
  0.31 s, before the prefix has ended, matches at 0.50 before and 0.62 after. **0 late slices in every
  scenario.** Whether the jump is a click on the DMG is for Ben's ear: the jump lands on the tail's first
  sample from an arbitrary phase of the slice, so a step of up to a few levels is expected.
- **A chord change** (`RunAct` 2: pitch id `RunStep2` at the cut, a full `NoteGo`, so the DAC gate is the
  new note's onset and the old tail is cut): the pitch id reads 5 at the end, 0 late slices.
- **The NR32 fade** (`RunFade` 1) mutes the wave voice for one 4-block group before the cut and restores it
  the block after: the fade and no-fade recordings differ only over about 20 ms at the cut (648 samples
  of 32,768 Hz) [V: the same run, a diff of `scn-offgrid-half-wave.wav` and `scn-offgrid-half-fade-wave.wav`].

The recordings are `local/s21/scn-{held3,offgrid-half,offgrid-half-fade,short,short-fade,change,
change-fade}*.wav` and `held-{1,2,3}-wave.wav` (gitignored), the wave voice alone with each channel beside it.

## What is not done

The DMG has not heard any of this (Ben's rule: at check-in points); S21's close is the one. The +12 step
awaits a finer VBlank schedule. The decision leaf (`6QsZ5d`) takes the bake's cost, the arena's capacity
and these results.
