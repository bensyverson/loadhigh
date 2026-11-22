# Spike S18: one FM voice with ADSR in RGBDS, against the PC model

2026-11-21. The PC prototype (`scripts/fm_instruments.py`) renders FM
instruments in integer math so a ROM can do the same bit for bit. S18 built
that render as a Game Boy routine (`spikes/s18/src/main.asm`), ran it in gbcli,
compared the buffer with the model, and measured what it costs. It settles two
things the plan needs: whether the model *is* the specification (it is), and
how long a bake takes on a DMG (about four times the plan's guess).

## What was built

A 32 KB ROM that renders one FM instrument with ADSR into a WRAM buffer at
$C080 and stops, so the tool can read the buffer back. Per sample and voice: a
16-bit carrier phase and a 16-bit modulator phase, both read through the
script's 256-entry signed sine table; the modulator pushes the carrier's phase
by `sample × index × 2`, which is added modulo 65,536; the carrier's value is
scaled by `amp = level² >> 8`; every product is a **quarter-square table**
(`a*b = (a+b)²/4 − (a−b)²/4`, exact because the two terms share a parity and the
ROM needs the product modulo 65,536 anyway), 1,276 16-bit entries. Envelopes
are the model's own `floor(M·n/D)`, kept exact by carrying the remainder
(`acc += r`, wrap by `D`, `level += p`), with `p` and `r` computed once a phase
with a 16-bit division. The sample is then cut to 4 bits exactly as
`quantize(signal, "round")` does and packed two levels a byte.

Three cases, from `make_data.py`: the pad at the production envelope stretch
0.4 at C3 and C4 (two voices, detuned ±6 cents), and the lead at C4 (one voice).

## Byte for byte

`python3 -B -I spikes/s18/run.py` (with `LDH_GBCLI` set) prints:

| case | measured |
|---|---|
| pad C3 (2 voices, C3) | byte-identical to `quantize(render(...))`, 5,400 B |
| pad C4 (2 voices, C4) | byte-identical, 5,400 B |
| lead C4 (1 voice, C4) | byte-identical, 2,300 B |

The comparison is at `Ctrl = 1`, an envelope step every sample, which is the
model's arithmetic. At `Ctrl = 8` and `16` the ROM steps the envelopes less
often, which the model has no equivalent of; the staircase costs at most one
4-bit level on the pad (SNR unchanged at 16.3 dB) and up to three on the lead's
very fast attack (20.6 dB down to 19.4 dB at Ctrl 16). **The model is the
specification: nothing here asked it to change.**

## What it costs

`gbcli measure` over the ROM's `BlockTop..BlockTop` span, 32 iterations
(`spikes/s18/measure.sh` or `run.py`), in M-cycles a sample (a T-cycle is a
quarter of an M-cycle; the CPU does 1,048,576 M-cycles a second):

| | Ctrl 1 | Ctrl 8 | Ctrl 16 |
|---|---|---|---|
| pad, 2 voices | 2,231 | **1,138** | 1,059 |
| lead, 1 voice | 1,214 | **644** | 604 |

At 8 kHz a sample is 131 M-cycles of the CPU's time, so a pad renders at
**8.7× real time** and the lead at 4.9× — the plan's guess (276 M-cycles for
the pad, 2.1×) was **3.8 times low**.

**What that means for a bake.** A looped three-note chord at stretch 0.4 is
17,792 samples a note (`looped_chord`: 4,800 settle + 8,192 slice + 4,800
release), rendered once a note and summed:

| bake | samples | M-cycles | CPU |
|---|---|---|---|
| one 3-note chord, Ctrl 8 | 53,376 | 60.7 M | **58 s** |
| one 3-note chord, Ctrl 16 | 53,376 | 56.5 M | **54 s** |
| the app's three chords, Ctrl 16 | 160,128 | 169 M | about 2.7 min |
| a lead short note at C4, Ctrl 16 | 4,600 | 2.8 M | 2.6 s |

So on-device baking is **practical but not free**: 9 to 10 s of CPU a second of
pad audio, nearly a minute for a chord, about three minutes for the app's three
chords plus a few seconds for each short sound. Baked in slices (the plan's
slice share, S21), that is a progress bar that moves for minutes, not seconds,
and a first run a user waits through — where a ROM library of PC-baked sounds
(B) has no bake at all. That is the decision leaf's call, now with a measured
number.

## Where the cycles go, and what would make it cheaper

The per-sample voice work is 1,661 T (415 M-cycles): two sine-table reads, two
quarter-square multiplies (each two table reads, a 16-bit add and a 16-bit
subtract), the accumulate and the two 16-bit phase adds. The envelope steps
cost 2,570 T a voice per step (643 M-cycles: two ramps and two multiplies); the
quantizer, packing and loop 593 T a sample.

The routine is written for clarity, not speed: every product goes through a
subroutine (`MulQS`) with its operands in memory, and the sine and square
tables are reached with `ld de,` + `add hl, de` each time. Nothing measured here
rules out an inlined version at perhaps 1.5 to 2× fewer cycles; the two
multiplies a sample and two an envelope step are the floor, since the model's
own formula needs them. The spike's figure is the honest cost of the
straightforward routine the plan describes.

## What it settles

- **The PC model is the specification, and a ROM meets it bit for bit** on the
  three cases the leaf named, including the detuned two-voice pad.
- **`scripts/fm_instruments.py`'s cost model is now measured**, not guessed:
  `COST = {"voice": 1661, "env": 2570, "tail": 593}` T-cycles, cited to
  `spikes/s18/run.py`, and `cycles_per_sample` reports M-cycles from them. The
  script's prints now say 8.69× real time for the pad and 4.91× for the lead.
- **A bake is minutes, not seconds.** S19 (the same loop in compiled LoadHigh)
  now has a real hand-written figure to be compared with: 8.7× real time for a
  two-voice pad, Ctrl 8.

## Reproduce

```
python3 -B -I spikes/s18/make_data.py          # tables and the expected buffers
gbcli build spikes/s18                         # build/s18.gb
python3 -B -I spikes/s18/run.py                # the byte compare and the measures
```

`RunCase` (0 pad C3, 1 pad C4, 2 lead C4), `RunCtrl` (1, 8 or 16) and
`RunTrace` (1 to record the first 32 samples' sum, amp and index into $CF00) are
ROM bytes at $00BE..$00C0 (from `build/s18.sym`), patchable by `gbcli run --patch`.
