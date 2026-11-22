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
