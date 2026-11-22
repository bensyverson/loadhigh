# Spike S17d: the wave RAM write window

**Status 2026-11-22: measured on Ben's DMG. A write lands at one phase (360 T after
the trigger) and not at 0, 256, 512 or 768 T: the window is narrow, as SameBoy
models it (see ▸ The DMG's recordings).** The question: can a timer-driven write replace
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

## The DMG's recordings

Ben's DMG, line-in at 48 kHz float, 16.7 to 18.5 s each, converted to 16-bit at
49,344 Hz (192 samples a block) [V: `python3 -B -I spikes/s17d/run.py --take
local/s17d/dmg`]. Buzz at 257.0 Hz, dB, per half second:

| case | buzz | reading |
|---|---|---|
| plain | −75.6 to −83.7 | the rig's floor |
| marker | −20.4 to −20.7 | what a landed write is, 55 dB above the floor: the rig hears it |
| fine-0360 | −20.4 to −20.7, same trace as the marker | **lands, every block, for 17 s** |
| delay-0000, -0256, -0512, -0768 | −74.9 to −84.1 | no landing |
| sweep | −20.6 from the cart's start, rising to +1.6 | lands, and keeps landing on later bytes |

(The sweep's recording includes the boot chime, so its first 12 windows read the
chime, −31 to −49 dB, until the cartridge's tone starts at about 6 s; the
cartridge's windows are the ones from −20.6 on.)

**The DMG agrees with SameBoy's model to the phase.** The one phase SameBoy lands,
360 T after the trigger, lands on the DMG, with the marker's exact level, and the
phases in between the fixed builds do not. So the window is narrow (not a byte
period, which would have landed all four fixed phases), and a CPU write at an exact
cycle hits it every time: the timing is deterministic, so a cycle-exact writer works.

**Not measured:** the window's width. The fixed builds tell us it is under
256 T at the spacing tested and that 360 T is inside it; SameBoy's model says one
4 T lattice point of 255. Builds at `RunFine` 88 to 92 would give the DMG's width.
That the write lands on the byte the channel is reading (as SameBoy does) rather
than on the address written is also unmeasured here: the phase was fixed with the
channel at byte 0.

## What this means for S21

S21 keeps the gated stream. The window is narrow, so a clean stream means one
cycle-exact write per wave byte, every 1,020 T at this rate, each at the fetch's
phase; the main program cannot be interrupted at a random point (an instruction's
length is the jitter, up to 24 T), so the CPU would run only cycle-counted code.
That is the leaf's "100% of the CPU" case unless a timer-driven scheme with a
halted CPU at every write is worked out, which no spike has tried.
