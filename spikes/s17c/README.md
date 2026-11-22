# Spike S17c: the reload gate at 8 kHz beside 4 kHz

The finding is [project/2026-11-22-spike-s17c-4khz-gate.md](../../project/2026-11-22-spike-s17c-4khz-gate.md).
This folder is deleted when the synth spikes end.

S17's streamer, unchanged except for two added selections, playing the same tone
and the same chord at both sample rates so the reload's gate can be heard and
measured at 256 Hz (8 kHz) and 128 Hz (4 kHz). S17 itself is untouched: Ben's
DMG takes were recorded from that ROM.

## Build and run

```
python3 -B -I spikes/s17c/make_data.py    # the four packed samples in include/
gbcli build spikes/s17c                   # build/s17c.gb (32 KB, no MBC)
python3 -B -I spikes/s17c/run.py          # figures and clips; local/s17c/report.txt
```

`run.py` writes the four listenable clips to `local/fm/`:

| file | what it is |
|---|---|
| `s17c-tone-8k-gate256.wav` | a 1,024 Hz tone, streamed at 8,192 Hz, gate 256 Hz |
| `s17c-tone-4k-gate128.wav` | a 512 Hz tone, streamed at 4,096 Hz, gate 128 Hz |
| `s17c-pad-8k-gate256.wav` | the C4 major pad, 8,192 Hz |
| `s17c-pad-4k-gate128.wav` | the same chord and pitch, 4,096 Hz (half the top end) |

All four are the same 1 s window, no gain applied; the tones are 8 samples a
cycle and the pads measure the same pitch and level, so an A/B compares the gate
and the top end, not the level.

## The selections

| byte | value | what it does |
|---|---|---|
| `RunPitch` | 4 | 4,096 Hz: x = 1,536 ($600), 32,768 T a block, TAC 16,384 Hz / TMA 128 |
| `RunSample` | 2 | the 512 Hz tone packed at 4,096 Hz |
| `RunSample` | 3 | the C4 major pad packed at 4,096 Hz, envelopes halved |

The 8 kHz samples are byte-identical to S17's (`make_data.py` asserts it), so
the 8 kHz side of the A/B is the sound S17b measured and Ben heard.
