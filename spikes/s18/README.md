# Spike S18: the FM block in RGBDS, against the PC model

The finding is [project/2026-11-21-spike-s18-fm-block.md](../../project/2026-11-21-spike-s18-fm-block.md).
This folder is deleted when the synth spike ends; S21 builds on it.

## Build and run

```
python3 -B -I spikes/s18/make_data.py     # tables and the expected buffers in include/
gbcli build spikes/s18                    # build/s18.gb
python3 -B -I spikes/s18/run.py           # the byte compare, the measures, report.txt in local/s18/
```

`run.py` needs `LDH_GBCLI` (or a gbcli beside the repo) and writes its WAV-free
report to `local/s18/report.txt` (gitignored).

## The three config bytes

They sit in ROM0 (their addresses are in `build/s18.sym`, `RunCase` at $00BE):

| byte | what it does |
|---|---|
| `RunCase` | 0 the pad at C3, 1 the pad at C4, 2 the lead at C4 |
| `RunCtrl` | 1, 8 or 16: samples between envelope steps; 1 is the model's own arithmetic |
| `RunTrace` | 1: records the first 32 samples' sum, amp and index at $CF00 (wTrace) |

`gbcli run build/s18.gb --session X --from boot --patch RunCase=01 --patch
RunCtrl=08 --frames 2`, then `gbcli measure "BlockTop..BlockTop" --session X
--iterations 32` measures a sample's cycles; `python3 -B -I
spikes/s18/run.py` does all of it.

## The data

`make_data.py` writes, from `scripts/fm_instruments.py`, into `include/`:

- `sine.bin`: the 256-entry signed sine table (the script's `SINE`).
- `square-neg.bin` and `square-pos.bin`: the quarter-square table from −638 to
  637, `x²//4` 16-bit, split so the ROM's `SquareTable` and `Square0` labels
  sit the right distance apart. `make_data.py` asserts the two identities the
  multiplies rest on.
- `cases.bin`: the case records (voices, total, hold, then a voice's carrier
  step, modulator step, index and two envelope records).
- `expectN.bin`: what the ROM must write, `pack_bytes(quantize(render(...)))`.
