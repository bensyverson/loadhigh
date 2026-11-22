# Spike S17d: the wave RAM write window (the DMG's half is pending)

**Status 2026-11-22: the probe is built and checked against the emulator; the
answer needs Ben's DMG recordings.** The question: can a timer-driven write replace
each wave byte while the channel plays, removing the reload's DAC-off gate, or is
the DMG's write window one APU cycle, so the write must be cycle-exact and the CPU
is consumed? Leaf `MsoaQh`; the code is `spikes/s17d/`.

## What was built

A static 1,024 Hz tone on the wave voice (S17c's `tone8k.bin`, asserted equal) and
a CPU-only writer, interrupts off, that writes `$FF` to byte 0 once a block. The
block is 16,320 T (257.0 Hz): `x = 1793`, an odd (2048 − x) = 255, so a sample is
510 T, 2 mod 4, and successive fetches fall on both of the CPU's two APU-cycle
phases. The writer's period is exact, `gbcli measure Block..Block` reads min = max
= 16,320 T (16,324 T with `RunStep 1`); `RunFine` moves the first write in exact
4 T steps (+20 T for 5 units, +800 T for 200 [V: `gbcli run --to Block`, `t=`]).

**A change from the leaf's design.** The leaf asked for four builds at a fixed
phase (0, 256, 512, 768 T). If the window is as narrow as the emulator's, four
phases of 255 almost surely read "no landing", which is the result the leaf warns
cannot be told from a mis-timed probe. So the ROM also has a *sweep*: the writer's
period is 4 T over the block, so the phase against the channel slips 4 T a block
and one 1-second recording visits every phase (255 blocks), both CPU phases
included. A landing then stays audible, since the byte stays `$FF`. The four fixed
builds and the marker are still there, as the leaf asks.

## Corrections to S17's finding: SameBoy does land a write

S17's finding says SameBoy "cannot land one" and that its 8,192-write sweep landed
none. **That was wrong as a claim about the emulator.** `emu_map.py` runs the
writer at each of the 255 four-T phases and reads wave RAM back after stopping the
DAC with a CPU write (no frame run, so the writer cannot touch it again): **one
phase lands, `RunFine` 90 (360 T after the trigger), on byte 0, and the other 254
do not** [V: `python3 -B -I spikes/s17d/emu_map.py`, `local/s17d/emu-map.txt`].
The window in SameBoy's model is one lattice point, which is S16's reading of
`apu.c` (one APU cycle) and not "never". Why S17's 8 T and 12 T sweep missed that phase
is not established (its writes went to byte 0 as these do; I did not re-run it).
The finding's remaining claim, that a blind loop cannot stream, stands: a
one-in-255 window is not something a blind loop hits.

## The instrument, against the emulator

`python3 -B -I spikes/s17d/run.py`, the wave channel's WAV at 32,768 Hz through
`scripts/wav_highpass.py`, buzz at 257.0 Hz by `wav_probe.buzz_db`, each half second:

| case | buzz, dB | reading |
|---|---|---|
| plain | −60.9, every window | the floor |
| marker | −20.2, every window | what a landed write is: 40.7 dB above the floor |
| sweep | −20.3 rising to −15.7 | lands within the first window and keeps landing on later bytes |
| delay-0000, -0256, -0512, -0768 | −60.9 | no landing at those four phases |
| fine-0360 | −20.2 | the fixed phase that lands |

So the buzz detects a landing, the fixed-phase path works when the phase is right,
and the four leaf-specified phases would have shown the emulator "no landing" while
the window is there: the sweep is what makes "no landing" mean something.

## What the DMG recordings decide (not yet recorded)

Record the cases in `spikes/s17d/README.md` from `local/s17d/dmg/` the way S17b
did (about 15 s from power-on, same input and gain), then
`python3 -B -I spikes/s17d/run.py --take DIR` with `plain.wav`, `marker.wav`,
`sweep.wav`, `delay-0000.wav` … `fine-0360.wav`. The reading:

- **Marker well above plain** is required first: it shows the rig hears a landing.
- **Sweep reads like the marker (a buzz appearing and staying):** a write lands on
  the DMG at some phase. Then the window's width follows from how many of the
  fixed builds land and, by finer `RunFine` steps (4 T), where. A window of a
  byte period would land all four fixed builds; one APU cycle lands about one in 255.
- **Sweep reads like plain:** nothing landed at any of 255 phases, which is the
  answer "no timer-driven write is usable", and S21's gated stream stays.
- **If only the sweep and one fixed phase land,** the DMG matches SameBoy's model:
  a write must be cycle-exact, one per byte (every 1,024 T at 8 kHz) at a fixed
  phase, which is the whole CPU.

## What this means for S21

Nothing changes yet: S21 keeps the gated stream. If the DMG's window is wide, S21's
playback path changes; if it is one cycle, the route is closed.
