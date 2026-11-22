# Spike S20: the SRAM sample arena, streamed and survived

The finding is [project/2026-11-21-spike-s20-sram-arena.md](../../project/2026-11-21-spike-s20-sram-arena.md).
This folder is deleted when the spike ends; check out a commit before that to rerun it.

The ROM is **MBC5 with battery-backed 32 KB SRAM** (`$0147 = $1B`, `$0149 = $03`);
the no-mapper 32 KB layout has no SRAM, so this design is MBC5-only. It bakes
S17's packed samples into a variable-size slot arena in SRAM, streams them
through the wave voice across a bank boundary, and validates the arena on every
boot after a power-cycle.

## Build and run

```
python3 -B -I spikes/s20/make_data.py    # bass.bin, chord.bin, arena.inc
gbcli build spikes/s20                   # build/s20.gb + .sym + .map
python3 -B -I spikes/s20/run.py          # every case; local/s20/report.txt
```

`run.py` uses `LDH_GBCLI` if set, else the sibling `../gbcli` checkout (also
from a worktree). The listenable cut clips are written to
`local/fm/s20-cut-hard.wav` and `local/fm/s20-cut-fade.wav`.

## The run's knobs

The bytes are in ROM so a patched ROM plays the same on a DMG; `run.py` sets
them with `gbcli run --patch`. Patches persist into a later power-cycle, so
each run passes the mode it means.

| `RunMode` | what it does |
|---|---|
| 0 | validate the arena and idle |
| 1 | bake both slots (bass, chord) |
| 2 | stream `RunSample` from SRAM, method `RunMethod`, cut `RunCut` |
| 3 | stream `RunSample` from the ROM copy (the reference) |
| 4 | bake slot 0, then slot 1 up to `TornStop` (the interrupted write) |
| 5 | bake if needed, delete slot 0, then play a pattern naming slot 0 (fallback) |
| 6 | bake if needed, then request a bake of free + 1 bytes (the fit refusal) |
| 7 | bake if needed, then stream like mode 2 |

| `RunMethod` | the reload |
|---|---|
| 0 | the ROM copy (S17's loop) |
| 1 | SRAM, the RAM enable written once |
| 2 | SRAM, enabled and disabled around every reload |
| 3 | SRAM, the bank register written on every reload |

`RunCut` is 0 none, 1 a hard cut, 2 an `NR32 = 0` block pair before the
retrigger. `RunCutBlock` is the reload to cut after (250 = 0.98 s), `RunSong` 1
starts the pulse and noise pattern that lives in WRAM.

## What to listen for

`s20-cut-hard.wav` is the C4 major pad for 0.98 s, then the ROM changes the
read pointer to the C3 bass and retriggers at a block boundary. There is no
click beyond the 256 Hz reload gap every streamed sample already has: the
largest step near the cut is 0.077 against 0.096 in the waveform itself, and
the reload's DAC-off window is 348 T on both sides.

`s20-cut-fade.wav` holds `NR32 = 0` for two blocks (7.8 ms) before the
retrigger. The muted blocks are not silence: the wave DAC's 4-bit offset becomes
a DC step, and gbcli renders with its high-pass off, so the WAV shows a flat
level that the clip's high-pass turns into a thump. In the high-passed analysis
the drop makes both figures at the cut **worse** (step 0.077 to 0.175, RMS 0.056
to 0.076). Listen for a hole and a bump instead of a clean cut.

Both clips are the mix (the melody and noise run under the wave), high-passed
with `scripts/wav_highpass.py` (SameBoy's accurate model), because gbcli's raw
WAV has no high-pass and carries DC.

## The arena

Linear offsets in the 32 KB of SRAM: bank 0 is left to the save game's slots;
the arena runs from `$2000` to `$7DFF`; the directory is the top of bank 3 from
`$7E00` (a 16-byte header, then 8 bytes a slot, 62 slots). A slot is always a
16-byte multiple and starts on a 16-byte boundary, so a 16-byte reload never
crosses a bank.

A directory entry: offset (u16 linear), length (u16), patch hash (u16),
checksum (u16). Ids are positions and never renumber, so a deletion leaves a
hole and a pattern that names it falls back instead of silently playing a slot
that moved into its number.

## Numbers

- `make_data.py`: bass 4,096 samples (2,064 B stored), chord 17,792 samples
  (8,912 B stored), both 8,192 Hz and 16-byte multiples.
- Capacity with a save bank: **24,064 B**. Two 8,912-B pads and this spike's
  four shorts (5,818 B) fit, leaving 422 B; the plan's rounded short set
  (~6,550 B) is 310 B over, and three pads (26,736 B) are 2,672 B over.
- Capacity with no save bank (a sound toy): **32,256 B**. Three pads leave
  5,520 B, enough for three of the plan's four shorts.
- A bake that does not fit is refused with `wRefused = 1` and changes neither
  the free space nor the count. A delete moves later slots down and the moved
  bytes are identical. A boot validates and compacts in about 0.15 s.
