# Spike S17c: the reload's gate at 8 kHz and 4 kHz (2026-11-22)

> **Reproduce.** The spike's code is `spikes/s17c/` (deleted when the synth spikes end); `python3 -B -I spikes/s17c/make_data.py`, `gbcli build spikes/s17c`, `python3 -B -I spikes/s17c/run.py`, whose report is `local/s17c/report.txt`. The four clips for the ear are `local/fm/s17c-{tone,pad}-{8k,4k}-gate{256,128}.wav`. gbcli was `/Users/ben/git/gbcli/target-p9/debug/gbcli` (protocol 9), model `dmg-b`, on 2026-11-22.

**Verdict: the gate's rate halves at 4 kHz, its level does not — and Ben's ear
settles it for 8 kHz.** At 4,096 Hz the reload comes every **32,768 T (128 Hz)**
instead of 16,384 (256 Hz), with the same **348 T** DAC-off hole — so the hole is
half the fraction of a block, exactly as the leaf said. But the artifact that
reaches the ear is **not quieter**: the gate's first sideband sits **−26.6 dB**
below the tone at 8 kHz and **−25.4 dB** at 4 kHz, and by the third sideband the
two are within 0.3 dB. The leaf's "about 6 dB quieter" was reasoning about the
hole's fraction, and the measurement does not support it: 4 kHz moves the
same-strength artifact down an octave and halves the top end. **Ben heard both
pairs and ruled for 8 kHz:**

> "the 4K sounds a lot crunchier in the pad, which is a drawback. The idea of
> getting more sounds is appealing. But the tone is not significantly better in
> 4k than 8k. So we haven't solved the hitch in the waveform. Unless it's
> possible to eliminate the hitch completely, my advice is to accept it and roll
> forward with 8khz." (2026-11-22)

So the rate is settled: **8 kHz**, with the 256 Hz gate accepted as the wave
voice's known artifact. 4 kHz is closed: its pad is crunchier by ear, its tone is
no better, and its only gain is capacity (five chord pads against two). The one
route that could remove the gate rather than reduce it — rewriting each wave byte
just after the channel fetches it — cannot be measured in the emulator and is
filed in [backlog.md](backlog.md) with a one-DMG-session un-park trigger.

Evidence markers as in the design set: **[V]** verified by a run named here,
**[I]** inference with the reasoning shown.

## What was built

`spikes/s17c/src/main.asm` is S17's ROM with two additions, so the 8 kHz cases
are the stream S17b recorded:

- **`RunPitch 4`**: 4,096 Hz — NR33/NR34 `$00`/`$86` (x = 1,536), and a timer
  block of 32,768 T (TAC `$07`, 16,384 Hz, TMA 128). The timer's period has to
  follow the frequency register, as S17's `SetupPitch` does for its three
  pitches, or a block repeats or cuts a sample.
- **`RunSample 2` and `3`**: the 512 Hz tone and the C4 major pad packed at
  4,096 Hz. `make_data.py` writes them from `scripts/fm_instruments.py`; the pad
  has the same envelope *times* as the 8 kHz one (`stretched(pad, 0.2)` against
  `0.4`), so its prefix, slice and tail are the same seconds and its slice is
  4,096 samples (1 s at either rate). Its worst interval error is 2.5 cents.

The two 8 kHz files are byte-identical to S17's `tone.bin` and `chord.bin`, and
`make_data.py` asserts it.

## The measurements [V]

Same 1 s window (tone from 0.25 s, pad from 1.0 s), the wave channel alone,
`scripts/wav_highpass.py` applied. Each rate is judged against its own static
table (no reloads) as the floor.

| case | gate | gate figure | RMS | tone |
|---|---|---|---|---|
| static tone 8 kHz | — | −302.1 dB (floor) | −20.6 dBFS | 1,024.0 Hz |
| streamed tone 8 kHz | 256 Hz | **−26.8 dB** | −20.5 | 1,024.0 Hz |
| static tone 4 kHz | — | −287.0 dB (floor) | −20.6 | 512.0 Hz |
| streamed tone 4 kHz | 128 Hz | **−21.8 dB** | −20.4 | 512.0 Hz |
| streamed pad 8 kHz | 256 Hz | **−28.0 dB** | −28.0 | 392.8 Hz |
| streamed pad 4 kHz | 128 Hz | **−19.9 dB** | −27.9 | 392.8 Hz |

The gate's sidebands below the tone (the buzz's own spectral strength, which does
not depend on where the envelope measure puts its grid):

| rate | k = 1 | k = 2 | k = 3 |
|---|---|---|---|
| 8 kHz (tone 1,024 Hz) | −26.6 dB | −25.8 dB | −25.1 dB |
| 4 kHz (tone 512 Hz) | −25.4 dB | −25.4 dB | −25.4 dB |

The reload itself, read from the `--audio-log`'s NR30 writes: a **348.0 T** hole
at both rates, and block periods of **16,384 T** and **32,768 T**. So the hole
is 2.12% of a block at 8 kHz and 1.06% at 4 kHz.

## What the figures mean, and what they do not

- **The gate's frequency halves; its strength does not.** The sideband table is
  the honest comparison (a fixed comb at 4 kHz, one rising with harmonic order
  at 8 kHz, and the two cross by k = 3); the tone is about 1 dB worse at the
  first sideband at 4 kHz and 0.3 dB better at the third.
- **The envelope figure (`buzz_db`) should not be compared across rates.** It
  measures the amplitude envelope on a grid at the gate rate, and that grid moves
  with the rate; it reads −26.8 against −21.8 dB for the tone, i.e. the *opposite*
  of the sidebands. Both rates' figures are stable to 0.1 dB over 41 windows and
  two runs, so this is not noise — it is the measure's rate dependence. The pad's
  figures (−28.0 against −19.9) inherit the same bias.
- **It is not a level sag and it is not drift.** The mean `|x|` per block is
  identical to five decimals across eight blocks at both rates, and the upward
  zero crossings of the waveform fall at the same offsets inside every block
  (`26, 58, 90, 122` at 8 kHz; `9, 73, 137` at 4 kHz), so the stream is perfectly
  periodic and the cut lands at a fixed phase.
- **Why the 4 kHz envelope figure rises is not established.** The hole is half
  the fraction and the phase jump at the cut is half the size, so both obvious
  contributions should make 4 kHz quieter. They do not, and I did not find the
  mechanism; the sideband figures are what I would trust. Recording this rather
  than a cause, per `project/agents/evidence.md`.

## Capacity, if the ear ever says otherwise

At 4,096 Hz the pad is **4,464 B** against **8,912 B** (the header is 16 B either
way), so the 24,064-B arena would hold **five** chord pads instead of two. That is
a real gain, and it is now the only argument for 4 kHz: the gate does not improve,
and the top end halves (Nyquist 2,048 Hz).

## What it settles

- **The rate is 8 kHz, and it is not reopened by the gate.** S17c's question was
  whether the gate argues for 4 kHz; it does not (same strength, lower pitch),
  and Ben's ear adds that 4 kHz's pad is crunchier. The decision leaf (`6QsZ5d`)
  can read this as: **the gate is accepted at 8 kHz**, and no option it weighs
  should assume 4 kHz to make streaming quieter.
- **The "~6 dB quieter" premise is corrected here and in the leaf**: the hole's
  fraction halves, the artifact's level does not. A hole fraction is not a
  perceptual figure of merit; the sidebands are.
- **The only zero-gap route is the transient write while playing**, filed in
  `project/backlog.md`; it needs a DMG recording because the emulator drops those
  writes. It does not block the app, and if it ever works, S17c's ROM is the base
  to modify.

## For Ben (answered 2026-11-22)

Four one-second clips in `local/fm/`, same window, same gain: the tone pair and
the pad pair. The 4 kHz files are an octave lower on the tone by design (512 Hz
against 1,024 Hz, both 8 samples a cycle); the pad pair is the same chord at the
same pitch, so it isolates the two differences that matter: **the top end** and
**the gate's pitch**. The answer: the 4 kHz pad is crunchier, the 4 kHz tone is
not significantly better, so the hitch is not solved by the rate and 8 kHz
stands.

## Limits

- **The emulator is the only evidence.** SameBoy's `dmg-b` is not a DMG, and the
  reload's gate is exactly what emulators get wrong; the DMG's analog path also
  filters differently. That is why the transient-write route in `backlog.md`
  waits for a DMG recording rather than an emulator run.
- The tone is deliberately an octave apart, so the 4 kHz A/B cannot separate the
  gate's pitch from the tone's; the pad pair is the one to judge if the tone is
  ambiguous.
- The gate figure's own definition is the thing that reverses between rates; the
  sidebands are the measurement I would defend, and they were checked by the
  static controls reading about −300 dB.
