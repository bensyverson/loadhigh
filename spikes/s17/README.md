# Spike S17: streaming a sample through the wave voice

The finding is [project/2026-11-21-spike-s17-wavestream.md](../../project/2026-11-21-spike-s17-wavestream.md). This folder stays until S17b (the DMG run) has the ROM; it is deleted when the spike ends.

## Build and run

```
python3 -B -I spikes/s17/make_data.py     # the packed tone and chord in include/
gbcli build spikes/s17                    # build/s17.gb
python3 -B -I spikes/s17/run.py           # every case, WAVs and report.txt in local/s17/
```

`gbcli run build/s17.gb --session s17 --patch RunMode=01 --patch RunPitch=00 --patch RunSample=01 --frames 360 --wav out.wav --channels each`

The three ROM bytes select the run (their addresses are in `build/s17.sym`):

| `RunMode` | what it does |
|---|---|
| 0 | one static 32-sample table, no reloads (the calibration control) |
| 1 | a timer interrupt every 32 samples: DAC off, 16 bytes, DAC on, retrigger |
| 2 | poll NR52 for a 1/256 s length to end the voice, write while idle, retrigger |
| 3 | write while the voice sounds (a blind sweep; stops and copies wave RAM to `$C010`) |

| `RunPitch` | register |
|---|---|
| 0 | 1,792 (8,192 Hz), 16,384 T a block |
| 1 | 1,856 (+5 semitones), 12,288 T |
| 2 | 1,708 (-5 semitones), 21,760 T |
| 3 | 1,799 (the "fit" register, 32 samples in 15,936 T) |

`RunSample` selects the sample: 0 the 1 kHz tone, 1 the looped C4 major pad (stretch 0.4, 8,192-sample slice).

**Fixed 2026-11-21 (S17b):** the loop bounds in `SelectSample` were the
header's byte counts compared with the pointer's absolute ROM address, so no
block ever wrapped and a "looped" sample played on through ROM. The bounds are
now the payload's address plus the byte count; S17's finding carries the
correction. Rebuild and re-record after any change here.

The packed files open with a 16-byte header: `LDP1`, prefix, slice, total (samples), rate, root (mHz), then two 4-bit levels a byte, high nibble first. `scripts/fm_instruments.py --pack PATH` writes one.

## For the DMG (S17b)

`gbcli build spikes/s17` leaves `spikes/s17/build/s17.gb` (32 KB, no MBC). The ROM defaults to mode 0, pitch 0, the tone (the static control). For a timer-pad ROM, patch the three bytes at the `RunMode`/`RunPitch`/`RunSample` addresses from `build/s17.sym` (they sit in ROM0, so the file offset is the address) to `01 00 01`; a hex editor or `printf` + `dd` does it. Build the plain ROM as the static control and the patched one as the pad, and record both the same way; the static one is the noise floor.

Ben's two takes are analyzed in the S17b finding: on the rebuilt ROMs the pad reads **−31.8 dB** at 256 Hz against a **−67.6 dB** floor and the tone **−25.3 dB** (SameBoy −25.4). `python3 -B -I spikes/s17/dmg_analyze.py --take second` reproduces them (`--take first` the earlier take). A streamed pure tone is gated at 256 Hz by the reload and sounds like a different oscillator; the pad's dense spectrum masks it.
