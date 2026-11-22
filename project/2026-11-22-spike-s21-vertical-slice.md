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

## What is not done

The chord-length and bar-line questions (criteria 5 and 6: held slices, an off-grid end, a chord change)
are built for the gated path only; the halt-paced `NoteGo` takes whole notes. The DMG has not heard any
of this (Ben's rule: at check-in points). The recording of the pattern to hear is
`local/s21/pattern-wave.wav` (the wave voice alone) and `pattern.wav` (all four): the +12 step has a
click or two a frame where the late slices are.

## Next

A finer VBlank schedule for the top pitch (or a pattern capped at +7), the held and off-grid notes in
the halt-paced engine, and a DMG check of the stream at S21's close.
