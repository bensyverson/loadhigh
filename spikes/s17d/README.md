# Spike S17d: the wave RAM write window

The finding is [project/2026-11-22-spike-s17d-write-window.md](../../project/2026-11-22-spike-s17d-write-window.md).
This folder is deleted when the synth spikes end.

One static 1,024 Hz tone on the wave voice, and optionally a CPU loop that
writes `$FF` to wave RAM byte 0 once a block while it plays. A write that lands
changes a byte of the table for good, so it is a buzz at the block rate (257 Hz).

## Build and run

```
python3 -B -I spikes/s17d/make_data.py    # include/tone8k.bin (S17c's tone, asserted)
gbcli build spikes/s17d                   # build/s17d.gb (32 KB, no MBC)
python3 -B -I spikes/s17d/run.py          # the emulator's rows, and the DMG's ROMs in local/s17d/dmg/
python3 -B -I spikes/s17d/emu_map.py      # which phases SameBoy lands: all 255, wave RAM read back
python3 -B -I spikes/s17d/run.py --take DIR   # Ben's DMG recordings: DIR/<case>.wav
```

## The selections (patch bytes, `gbcli run --patch NAME=$NN`)

| byte | what it does |
|---|---|
| `RunMarker` 1 | byte 0 is `$FF` from the start: what a landed write sounds like |
| `RunProbe` 1 | run the writer; its period is exactly 16,320 T (`gbcli measure Block..Block`) |
| `RunStep` 1 | the period is 16,324 T: the phase slips 4 T a block, so one recording visits every phase |
| `RunDelay` | 16 T a unit from the trigger to the first write |
| `RunFine` | 4 T a unit, added to `RunDelay` (0..255 covers both of the CPU's APU-cycle phases) |

## The cases for the DMG (`local/s17d/dmg/s17d-<case>.gb`)

| case | what it is |
|---|---|
| `plain` | the tone with no writer: the rig's floor |
| `marker` | the tone with byte 0 already `$FF`: what a landing sounds like |
| `sweep` | the writer with the phase slipping 4 T a block: one recording covers every phase in about 1 s, and a landing stays audible after |
| `delay-0000` `-0256` `-0512` `-0768` | the writer at a fixed phase (0, 256, 512, 768 T after the trigger) |
| `fine-0360` | the fixed phase SameBoy lands; on a DMG it is one more fixed phase |

Record each for about 15 s from power-on, same input and gain for all.
