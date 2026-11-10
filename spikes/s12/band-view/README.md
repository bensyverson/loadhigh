# band-view

Spike S12's ROM: the music app's band view, moving and playing. Started from
`gbcli new` and cut down. The finding is
[project/2026-11-10-spike-s12-band-view.md](../../../project/2026-11-10-spike-s12-band-view.md).

- `src/main.asm`: setup, the main loop (buttons, time, sprites, VRAM jobs) and the VBlank handler.
- `src/sound.asm`: the four voices.
- `src/oam_dma.asm`, `include/hardware.inc`: from `gbcli new`.
- `include/gen.inc`: tiles, maps, notes and periods, made by `../convert.py`. Do not edit it.

`gbcli build` here builds `build/band-view.gb`. `python3 -B ../rebuild.py`
rebuilds everything from the art and the mockup, and re-takes the screenshots.
