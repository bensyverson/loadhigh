# S22: speeding up the on-device bake (in progress; the ruling is Ben's)

Leaf `crLCMI`. Built on S21's ROM (`spikes/s22/`, a copy of S21's source with the bake's cost attacked
one lever at a time). Every figure has the command that reproduces it:
`python3 -B -I spikes/s22/bake.py [TICKS [PEAK [CTRL]]]` bakes the chord from boot in SameBoy, prints the
frame the bake finished at and the lag, and compares SRAM with the PC model's `chord.bin`.

## The starting point and where the time went

S21: **17,797 frames (4.9 minutes)** for the chord (three notes of two FM voices, 17,792 samples), two
passes, 0 of 8,912 bytes off the model. A per-sample profile (the previous sample's DIV ticks of 256 T,
read at frame stops; `wPrevT`) showed the cost was not the FM voices alone:

| region | samples | S21's cost a sample |
|---|---|---|
| attack and decay, envelopes moving | 4,800 | about 26 K T |
| sustain slice | 8,192 | about 11.5 K T (pass 1), 14.6 K T (pass 2: scale and pack add 3 K) |
| release | 4,800 | about 26 K T, then 22 K T once the index envelope reaches 0 |

An S18 envelope step costs 2,570 T a voice (two ramps and two multiplies) and S21 paid it every sample
in every region, even in the sustain where nothing moves.

## The premise that did not hold: tile one period

The leaf's lever 2 ("render one period a note and tile it") needs a voice to repeat sooner than the
8,192-sample slice. [V: `python3 -B -I spikes/s22/periods.py`] **Every voice repeats only at 8,192**:
each phase step is a multiple of 8 and odd after that (the detune and the snap), so the accumulators
return to zero only after the whole slice. The release is not the same waveform times an envelope
either: the index envelope moves too. The lever is dead; the real cost is the envelope and multiply
code, not the number of samples.

## Levers, in the order they landed (each byte-identical unless stated)

[V: `python3 -B -I spikes/s22/bake.py TICKS PEAK CTRL`; PEAK 1 is a preset's constant (no pass 1), 0 measures it;
CTRL is the samples between envelope steps; TICKS is the bake's budget a frame in DIV ticks of 256 T, 200 being 73%]

| lever | bake finishes at | bytes off the model |
|---|---|---|
| S21 as it was (2 samples a frame, two passes) | 17,797 frames (4.9 min) | 0 |
| skip an envelope's step and multiply in sustain and when finished | active work down 16% | 0 |
| a time budget a frame (DIV ticks) in place of a sample count | (the base for what follows) | 0 |
| a scaling table (the 4-bit level of every possible sum, built once) in place of a division a sample | 20,452 (two passes) | 0 |
| a preset's peak, no pass 1 (`RunPeak` 1) | 10,245 | 0 |
| envelope amp and index by table (a shared `level² >> 8`, a per-voice `index * level >> 8`) | 6,416 | 0 |
| the sustain slice's table kernel (per voice, the modulator's product and the shared amplitude, by phase byte) | 5,100 | 0 |
| both products of the attack and release inline (a quarter-square macro), not a subroutine | 3,737 | 0 |
| the predictor's resets at the dear steps (an attack's end, the release, the end of the scale phase), so lag is 0 | 3,794 at 200 ticks | 0 |
| `RunCtrl` 8 (an envelope step every 8 samples) | **2,605 (43 s)** | 49 of 8,912 bytes; 52 of 17,792 levels, each one level off; 31.9 dB against the model |

The whole matrix [V: `python3 -B -I spikes/s22/matrix.py`, saved at `local/s22/matrix.txt`]:

| budget | peak | ctrl | frames | seconds | lag (the bake's own) | levels off the model |
|---|---|---|---|---|---|---|
| 200 | preset | 1 | 3,794 | 63.2 | 0 | 0 (byte-identical) |
| 200 | preset | 2 | 3,205 | 53.4 | 0 | 8 |
| 200 | preset | 4 | 3,062 | 51.0 | 0 | 21 |
| 200 | preset | 8 | 2,605 | 43.4 | 0 | 52 |
| 200 | preset | 16 | 2,574 | 42.9 | 0 | 93 |
| 200 | measured | 1 | 7,287 | 121.5 | 1 | 0 (byte-identical) |
| 200 | measured | 8 | 4,899 | 81.7 | 0 | 52 |
| 230 | preset | 1 | 3,642 | 60.7 | 0 | 0 (byte-identical) |
| 215 | preset | 8 | 2,501 | 41.7 | 1 | 52 |

So: **a chord bakes in 63 s byte-identical to the model, or 43 s with an envelope step every 8 samples, at the
S21 budget (73% of the frame, lag 0)**, from 4.9 minutes. A preset can skip pass 1 because its peak is a
constant (`CHORD_PEAK`); an edited patch measures it and takes about twice as long (122 s exact, 82 s at Ctrl 8).
A WAV of the Ctrl 8 bake and of the model's sample is saved to A/B: `local/s22/ctrl8.wav`, `model.wav`
(and `ctrl2.wav`, `ctrl4.wav`, `ctrl16.wav`), the stored 17,792-sample chord at 8,192 Hz.

Ctrl 2 to 16 differ little in time (53 s to 43 s): past Ctrl 4 the envelope is no longer the cost; the
voice kernel and the per-sample tail are. A budget above 200 ticks lags at some cells (230 passes at Ctrl 1,
215 lags one frame at Ctrl 8, 222 lags 23): the frame's last 27% is the VBlank handler, the bar and the
granularity of one sample, and 200 is the S21 figure; the headroom is real but unproven past it.

## What it costs now, and what is left

A profile at Ctrl 8 [V: DIV ticks of the previous sample at frame stops, `wPrevT`]: the sustain slice is 15
ticks a sample (about 3.8 K T: six voices at two lookups and two adds, plus the mix, the lookup of the level
and the pack), the attack and release about 30 ticks (7.7 K T). The slice (8,192 samples) is about a quarter of
the time, the 9,600 moving samples most of the rest. Not tried: a tighter voice kernel for the moving samples
(phase updates alone are 224 T a voice), a faster `Div16` (about 3 K T each, twelve at an attack's end and at
the release, which is why those steps need their own predictor resets), a lighter pack and bar, the measured peak
over the prefix only (a model change: about 27% of pass 1), and CGB double speed.

Built honestly small: the slice kernel needs the six voices' amplitudes equal (one shared table; the preset's are)
and falls back to the general kernel otherwise, correct but slow. The tables are 3,328 B of WRAM (13 pages) plus
1,536 B (the index tables) and 768 B (the scaling table); the stack is the rest of the upper 4 KB.

Open and unmeasured: one lag frame at Ctrl 1 with a measured peak (frame 3,668, the pass-1/scale boundary), which
I did not chase; and whether Ctrl 8's 52 single-level differences are audible, which is Ben's ear.

## Ben's ruling (2026-11-22)

Ben listened to `ctrl2`, `ctrl4`, `ctrl8`, `ctrl16` against `model.wav` and could not tell any of them apart. Ruling:
take the cheapest, **`RunCtrl` 16** (42.9 s, 93 of 17,792 levels one step off the model). The default in
`spikes/s22/src/main.asm` is now 16; Ctrl 1 stays the byte-identical reference (63 s with a preset's peak). The gain
over Ctrl 8 is under a second: the remaining time is the voice kernel and the per-sample tail, not the envelope.

## Second pass: the modal bake (2026-11-22)

Ben's ruling: playback stops during a bake, and the app shows a modal with a progress bar and a cancel key, so the bake
needs no frame share. `RunShare` 0 now means flat out: `BakeLoop` calls `BakeStep` back to back with no DIV timing, no
predictor and no halt (the VBlank still draws the bar). The predictor's resets are still written but unused when flat.

| config | frames | seconds | output |
|---|---|---|---|
| Ctrl 16, flat out | **1,627** | **27.1** | 93 levels off, as before |
| Ctrl 1, flat out | 2,549 | 42.5 | byte-identical to the model |
| (paced, 200 ticks, for comparison) Ctrl 16 / Ctrl 1 | 2,574 / 3,794 | 42.9 / 63.2 | |

[V: `python3 -B -I spikes/s22/bake.py 0 1 16` and `... 0 1 1`; the "lag" in the output is by design now.] The saving is
37%, more than the 27% the freed frame share predicts, because the per-sample timing code (about 40 instructions) is
gone too. A measured peak (an edited patch) at Ctrl 1 flat out is 4,885 frames (81.4 s), byte-identical [V: `matrix.py`].

## Third pass: the block kernel (2026-11-22)

Ben's list (tables, integer tricks, binary ops, approximations, fixed-point) and the modal bake made a different shape
possible. Timing the phases flat out at Ctrl 16 [V: `gbcli read frame [wPhase] u16[wN]` every 100 frames]: the 9,600
attack and release samples took about 1,170 of 1,627 frames (about 8.3 K T a sample), the sustain slice about 450.
Stubbing the six voices out of the general kernel (`IF 0` in `VOICE_SAMPLE`, reverted) took the bake to 856 frames, so the
voices were 771 frames of the moving part and the rest was per-sample overhead.

At Ctrl 16 an envelope is constant for 16 samples, so a voice's amplitude and index are constants, and each of its two
multiplies is a lookup in a row of a ROM table keyed by that constant (`make_rows.py`: 64 KB of `sine * amp >> 8`, 128 KB
of `sine * 2 idx`, both exactly the quarter-square product's result). `include/block.asm` renders a block voice by voice:
pass A walks 16 samples with both phases in registers and the row in a bank (the modulator's product added to the
carrier's phase, the phase byte saved); pass B looks the carrier's value up in the amplitude row; a note's two voices are
summed and halved in 8 bits (`(u1 + u2) >> 1` on values offset by 128, which is the model's floor shift); the three notes
index the scaling table directly. Ctrl 16 only, because a block must be one envelope step; the hold is taken at the first
block start at or past it (a hold off a 16-sample grid rounds up).

| config | frames (from boot) | seconds | output |
|---|---|---|---|
| per-sample kernel, flat out, Ctrl 16, preset peak | 1,635 | 27.2 | the golden `include/chord-ctrl16.bin` |
| block kernel, first cut | 725 | 12.1 | byte-identical to the golden |
| + the bar and the pack batched a block at a time | 563 | 9.4 | byte-identical |
| + the row's page held in H, the amplitude rows stored offset by 128 | **535** | **8.9** | byte-identical |
| per-sample kernel, measured peak (an edited patch, two passes) | 3,057 | 51.0 | the golden `chord-ctrl16-measured.bin` (the same bytes: the measured peak is the preset's) |
| **block kernel, measured peak, both passes on the block kernel** | **1,029** | **17.1** | byte-identical |

[V: `python3 -B -I spikes/s22/bake.py 0 1 16 1` exits 0 only on a zero diff against the golden; `matrix.py` has the cell.
Red first: with `BlockRender16` a stub writing zero levels, 8,894 of 8,912 bytes differed.] The stub's frame count
(304) is the floor of everything that is not a voice: packing, the bar, the envelope step, the scaling table. The
ROM grows to 256 KB (MBC5, 14 banks used); the row tables are generated, not committed (`.gitignore`).

What is left, with the stub method (voice passes commented out of `RUN_VOICE`, reverted): the floor is 231 frames of
the 535, and the two voice passes are 304 (about 3.2 K T a voice a block). Of the floor, by estimate and unmeasured:
the scaling-table build (about 40 frames: a `Div16` per entry, where 15 thresholds `ceil((16 L - 136) peak / 127)`
would do), `StepAll` (about 40), `Combine` (about 35), the pack (about 15), voice setup (about 30), the boot (30, which
is not the bake's). Not done: the voice kernel's increments as immediates in per-voice RAM copies of `PassA` (about 11%
of the voice part); a faster `StepAll`.

Untested edges: Ctrl 1 to 8 still use the per-sample kernel (a block must be one envelope step); a hold off the
16-sample grid rounds up to the next block (the preset's is on it); three notes of two voices are hard-wired (1 to 3
voices a note, per Ben's ruling, means a kernel per voice count or a zero-amp voice); the cancel key and the modal's
screen are not built (a block is the natural poll point: about 30 K T, roughly 8 ms [V: 535 frames x 70,224 T / 1,112 blocks, minus the boot's share, at 4.19 MHz]).

## Fourth pass: 1 to 3 notes (2026-11-22)

Ben: the synth needs 1 to 3 voices, each at an interval the user sets. I read "voice" there as a chord note (a note is
two FM voices in this code, a carrier and modulator pair each); per-note FM voice count stays 2, which is a separate
question for Ben. `RunNotes` (1..3) loads all three records, then `SILENCE`s the notes the chord lacks (envelopes
finished at amplitude 0, which contributes exactly 0). That makes the per-sample kernel an exact oracle for the block
kernel's skipping: goldens `chord-ctrl16-p1.bin`, `-p2.bin` (preset peak) and `-m1.bin`, `-m2.bin` (measured peak), all
made with `bake.py 0 P 16 0 N` (kernel 0). Red first: with the notes still rendered, 1 and 2 notes were correct but took
497 and 516 frames, against a bound of about a third and two thirds of the 3-note voice time (330 and 430).

The block kernel skips the absent notes' voices, sums one, two or three note buffers (`Combine1..3`, `CombinePeak1..3`,
in bank 14 since ROM0 and bank 1 are full) and sets the scaling bias to 128 times the notes. Intervals are the case
records' carrier and modulator increments, so the kernel does not care what they are; what the app must still do is
compute a record from a patch and an interval on the device, snapping each frequency to a whole number of cycles in the
8,192-sample slice (`fm_instruments._slice_align`) so the loop is seamless. That is the next leaf's work, not the bake's.

| notes | preset peak: frames / seconds | measured peak (an edited patch): frames / seconds | output |
|---|---|---|---|
| 1 | 248 / 4.1 | 441 / 7.3 | byte-identical to the per-sample kernel |
| 2 | 394 / 6.6 | 741 / 12.3 | byte-identical |
| 3 | 539 / 9.0 | 1,036 / 17.3 | byte-identical |

[V: `python3 -B -I spikes/s22/matrix.py`; each row's cells exit 0 only on a zero diff against its golden.] Time is about
130 frames of floor plus 140 a note for the preset peak.

## Fifth pass: the second voice on or off (2026-11-22)

Ben: the user should be able to toggle a sound's second FM voice, because off is faster. `RunVoice2` 0 drops the second
voice of every note. The model's mix is `sum(voices) // len(voices)`, so a one-voice note is the first voice alone,
**unhalved** (louder than a two-voice note); the block kernel's note buffer already holds exactly that, so it skips the
second voice's two passes and nothing else changes. The per-sample kernel, the oracle, got the same rule (`NOTE2` skips
its halving when `wTwo` is 0), with goldens `chord-ctrl16-v1-m3.bin` and `-v1-m1.bin`. Red first: the block kernel
without the skip differed from them in 679 and 523 bytes (it halved). Because the one-voice sum is louder than the pad's
preset peak, **a one-voice patch needs a measured peak** (or a preset made for it); with the preset's constant the scaling
table would be indexed past what pass 1 built.

| notes | two voices, measured peak: frames / seconds | one voice, measured peak: frames / seconds |
|---|---|---|
| 3 | 1,039 / 17.3 | 609 / 10.2 |
| 1 | 442 / 7.4 | 300 / 5.0 |

[V: `python3 -B -I spikes/s22/matrix.py`; byte-identical to the goldens. 2 notes with one voice is the composition of two
tested switches, not itself run.] A one-voice note costs about 60% of a two-voice note's time, not 50%, because the
floor (scaling table, envelope step, combine, pack) does not shrink.

## Sixth pass: an estimated peak (2026-11-22)

With a measured peak the bake rendered the chord twice, and pass 1 was about half the time. `RunStride` K makes pass 1
render one block in K (the skipped blocks only advance the phases by 16 increments and step the envelopes), so the peak
is an estimate. Three guards: the first 1,024 samples are always rendered (a fast attack must not fall between blocks),
an estimate gets 3% added (so it errs quiet and a missed crest does not clip), and the scaling table now spans every
sum the notes can make, +-127 a note (+-381 for three), whatever the peak, so an estimate can never index past it.
That last change surfaced a bug in `ScaleQuant`, which had only ever seen |value| <= 127: a large negative value went
negative after the +136 and was clamped to level 15, not 0. `table_check.py` (the table is monotonic, 0 at the bottom,
15 at the top) was red without the clamp (first level 15, one place the level falls) and is green with it. A harness
hole found on the way: `bake.py` ignored a failed `--patch` (an unknown symbol) and ran the ROM's defaults, so a red
that looked like a number was a different run; it now exits 3.

[V: `python3 -B -I spikes/s22/stride.py`, 3 notes, two voices, measured peak, against the exact bake (stride 1):]

| stride | estimated peak (exact 229) | gain | frames / seconds | levels off by 1 of 17,792 |
|---|---|---|---|---|
| 1 | 229 | 0 | 1,057 / 17.6 | 0 |
| 2 | 232 | -0.11 dB | 872 / 14.5 | 285 |
| 4 | 232 | -0.11 dB | 780 / 13.0 | 285 |
| 8 | 232 | -0.11 dB | 734 / 12.2 | 285 |
| **16 (the default)** | 232 | -0.11 dB | **711 / 11.8** | 285 (1.6%) |
| 32 | 227 | +0.08 dB | 699 / 11.7 | 261 |

The 232 is the estimate (225 to 227 found) plus the 3% margin. WAVs to A/B: `local/s22/stride-K.wav`. Stride 1 and the
preset peak are still byte-identical to the goldens (`matrix.py`, all cells), and the stride cell is lossy by design.
The wider table costs the preset-peak bake about 16 frames (539 to 556 for three notes; the table is built entry by
entry with a division each, which 15 thresholds would replace).

Unproven when written: the head and the margin protect a fast transient; the pad's peak is in its sustain. The pluck test
below settles that for one fast-attack patch.

## Seventh pass: the estimate on a pluck (2026-11-22)

`make_project.py pluck16` copies the spike to `local/s22/pluck16/` with a pluck chord baked in (C4 major, one voice a note,
`make_data.py --preset pluck16`; `S22_PROJECT=local/s22/pluck16` points `bake.py`, `matrix.py` and `stride.py` at it, and
`bake.py` resyncs the copy's code from this spike each run). `pluck16` is the pluck with its decay nudged to 2,412 and its
release set to 512, because the block kernel needs the hold and the total on the 16-sample grid and the plain pluck's
settle (2,404) is not; **that rounding is what the on-device record builder must do for any user ADSR.** The chord is
11,120 samples (prefix 2,416, slice 8,192, tail 512), peak 340 by the model.

**A bug the pluck found, in code the pad never stressed:** `PackFlush` wrote only whole 16-byte SRAM blocks, so a payload
that is not a whole number of them (the pluck's 5,560 bytes is 347.5) lost its last 8 bytes, which read as erased SRAM:
level 15. The pad's 17,792 samples are exactly 556 blocks. Red: the per-sample kernel at Ctrl 1 against the model differed
in 8 bytes, the last 16 levels. Green after `PackFlush` writes `wFill` bytes and `.packDone` flushes the remainder:
byte-identical to the model, which also validates the pluck's data and the one-voice path against the PC reference.

[V: `S22_PROJECT=local/s22/pluck16 python3 -B -I spikes/s22/stride.py 3 0`; 3 notes, one voice, measured peak; the exact
peak at Ctrl 16 is 348 (the model's 340 is at Ctrl 1):]

| stride | estimated peak | gain | frames / seconds | levels off by 1 of 11,120 |
|---|---|---|---|---|
| 1 | 348 | 0 | 386 / 6.4 | 0 |
| 2 | 358 | -0.25 dB | 328 / 5.5 | 78 |
| 4 | 358 | -0.25 dB | 299 / 5.0 | 78 |
| **16 (default)** | 358 | -0.25 dB | **277 / 4.6** | 78 (0.7%) |
| 32 | 358 | -0.25 dB | 273 / 4.5 | 78 |

The estimate is right here (the raw estimate is 347 of 348; 358 includes the 3% margin) **because of the exact head**.
With `HEAD_SAMPLES` at 0 (reverted) the same bakes estimated 340 at stride 4, 311 at stride 16 (+1.2 dB too hot, so it
clips) and 163 at stride 32 (about +6 dB): a pluck's crest is in its first few samples and a sampled block misses it.
So the head is load-bearing, and its 1,024 samples are a heuristic: **a fast feature after the head (a second strike in a
long sample, a late bright burst) can still be missed.** A sturdier rule would render every block until every envelope
has settled (`wSettle`), which for the pad costs about 1 s more; not done. A clipping count in pass 2 (levels pinned at 0
or 15 by the table's clamp) would catch a bad estimate after the fact; not built.

`matrix.py` now runs three pluck cells (Ctrl 1 per-sample byte-identical to the model; the block kernel matching its Ctrl 16
golden; the stride cell, lossy by design), after the pad's, which are unchanged by the flush fix.

## Eighth pass: rendering to the settle point instead (2026-11-22)

The sturdier head rule (`RunHead` 1: pass 1 renders every block until every envelope has settled, `max(1024, wSettle)`; 0 is
the 1,024-sample head) was built, measured, and left off by default. [V: `stride.py 3 1 HEAD` on the pad, `S22_PROJECT=... stride.py 3 0 HEAD`
on the pluck, stride 16:]

| chord | head | frames / seconds | estimated peak (exact) | gain | levels off by 1 |
|---|---|---|---|---|---|
| pad | 1,024 samples (default) | 712 / 11.9 | 232 (229) | -0.11 dB | 285 |
| pad | until settled (3,520) | 790 / 13.2 | 220 (229) | +0.35 dB | 1,174 |
| pluck | 1,024 samples (default) | 277 / 4.6 | 358 (348) | -0.25 dB | 78 |
| pluck | until settled (2,416) | 292 / 4.9 | 358 (348) | -0.25 dB | 78 |

It costs 0.3 to 1.3 s and bought nothing on these two: the pad's estimate got worse. The reason: an envelope moving
smoothly cannot hide a crest from a block of 16 samples (half a period of C4 at 8,192 Hz, and any half period holds an
extreme), so what the estimate misses is not the moving part but the stationary beating of the three notes, whose crest
is where their phases align. Which blocks of that part get sampled decides the estimate: raw 213 to 225 against the true
229, i.e. the gain lands between -0.11 and +0.35 dB. That is the real uncertainty of the method (about 0.5 dB, set by
which blocks are sampled), and 4-bit levels saturate at a value of 120 of 127, so a crest 4% over full scale is
invisible in the output. The head that matters is the one that covers the attack's start (the pluck test); settling
does not add to it. `RunHead` stays as a switch for a patch whose envelopes turn out to matter.

## Ninth pass: the exact levers (2026-11-22)

Two of the three exact levers, re-measured [V: `python3 -B -I spikes/s22/matrix.py`; each cell exits 0 only on a zero diff
against its golden, except the stride cells, lossy by design]:

- **Pass 1's floor** (estimate mode only): pass 1 stops at the hold (a release only lowers the crest), and once every
  envelope has settled the K-1 skipped blocks after a rendered one are one jump of the phases (`AdvanceN`: B blocks of
  `16 * increment`) with no envelope step. The estimates are unchanged (pad 232 / 285 levels off, pluck 358 / 78).
- **The scaling table from 15 thresholds** (`ScaleFill`): level L starts at `ceil((16 L - 136) peak / 127)`, derived from
  `ScaleQuant`'s own arithmetic. Red first: `table_check.py` now compares every entry with
  `clamp((floor(127 s / peak) + 136) >> 4, 0, 15)` (the old per-entry build matched it in all 763 entries, which validates the formula)
  and the first cut differed in 375 (it kept a sign in B across `Div16`, which clobbers it); then 0 entries differ.
- **Not done:** fusing combine and pack, and trimming the envelope step (about 30 frames, unprofiled), and the voice
  kernel's RAM copies (about 20).

| bake | before this pass | now |
|---|---|---|
| pad, 3 notes, 2 voices, preset peak | 9.3 s (557 frames) | **8.7 s (521)** |
| pad, measured peak, estimate (stride 16, the default) | 11.8 s (711) | **10.2 s (613)** |
| pad, measured peak, exact (stride 1) | 17.6 s (1,058) | 17.1 s (1,028) |
| pad, 1 note, preset peak | 4.0 s | 3.8 s |
| pad, 3 notes, one voice, measured exact | 10.4 s | 9.9 s |
| pluck16, 3 notes, one voice, measured, estimate | 4.6 s (277) | **3.7 s (223)** |
| pluck16, measured exact | 6.4 s | 5.9 s |

(Frames are from boot, so about 0.5 s of each figure is the boot.) The remaining time is the six voices' passes, about 300
frames of the pad's 521: past this, only a lossy trick (dropping the modulator row's low byte, about 12% of the voice part)
or CGB double speed would cut it.

Ben's ruling on the estimate (2026-11-22): he listened to the stride clips (K = 1 to 32) and could not tell them apart, so stride 16 stays
the default.

## The bake modal's cancel key (2026-11-22, leaf `hT9svJ`)

B cancels a bake. `BakeLoop` polls the buttons once a bake step (a block, 16 samples) and, on B, `BakeCancel` drops the reserved slot (the directory's count back to 0; the next-free pointer only moves at the publish), empties the bar and idles with `wCancelled` = 1 and `wBakeDone` = 0. `python3 -B -I spikes/s22/cancel_check.py` runs the chord flat out twice from boot: with no key it publishes one entry; with B at frame 100 it stops cancelled, count 0, next-free $2000, idle, and publishes nothing afterward. The poll cost the bake 2 frames (521 to 523 from boot); `bake.py 0 1 16 1` still matches the Ctrl 16 golden. The bar is the only screen: no text tiles exist yet, so a "B: cancel" label waits for the real UI. One side effect found on the way: the builder's test had taken `RunMode` 7, which is the halt-paced stream; it is now 8.
