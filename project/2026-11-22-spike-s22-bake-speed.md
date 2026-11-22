# S22: speeding up the on-device bake (in progress)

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

[V: `python3 -B -I spikes/s22/bake.py 200 PEAK CTRL`, a budget of 200 ticks (73% of a frame) a frame]

| lever | bake finishes at | bytes off the model |
|---|---|---|
| S21 as it was (2 samples a frame, two passes) | 17,797 frames (4.9 min) | 0 |
| skip an envelope's step and multiply in sustain and when finished | 17,798 at 2 a frame; active work down 16% | 0 |
| a time budget a frame (DIV ticks) instead of a sample count; two passes | 21,102 (granularity: 1 sample a frame in the attack) | 0 |
| a scaling table (the 4-bit level of every possible sum, built once) in place of a division a sample | 20,452 (two passes) | 0 |
| a preset's peak (`CHORD_PEAK`), no pass 1 (`RunPeak` 1) | 10,245 | 0 |
| envelope amp and index by table (a shared `level² >> 8`, a per-voice `index * level >> 8` built once) | **6,416 (1.8 min)** | **0** |
| a coarser envelope step, every 8 samples (`RunCtrl` 8, S18's Ctrl) | **4,491 (1.25 min)** | 49 of 8,912 bytes; 52 of 17,792 levels, each one level off; 31.9 dB against the model |

A WAV of the Ctrl 8 bake and of the model's sample (`local/s22/ctrl8.wav`, `model.wav`) is saved to A/B.

## What it costs now, and what is left

After the tables the per-sample cost is the voice kernel, not the envelope (at Ctrl 8 the attack
costs about what the sustain does): six voices at about 1,700 T each. Not built yet: an inlined voice
(S18's own note says 1.5 to 2 times; every product goes through a general subroutine with its operands
in memory), per-voice tables for the sustain slice (a modulator product and an amplitude lookup by
phase byte, built once, an estimated 330 T a voice there), and a lighter pack.

A measured-peak bake (a user's edited patch, `RunPeak` 0) pays pass 1 as well: 20,452 frames before the
envelope tables; it has not been re-measured since.
