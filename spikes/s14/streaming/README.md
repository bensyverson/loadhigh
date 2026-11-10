# streaming

Spike S14's ROM: spike S12's band view, with Select streaming Song Options in
and out through the write queue while the song plays, and A, B and Start
changing Froggy's hat, trick and who by swapping only the tiles that change.
The finding is
[project/2026-11-10-spike-s14-streaming.md](../../../project/2026-11-10-spike-s14-streaming.md).

- `src/main.asm`: setup, the main loop (buttons, time, the playhead, the screen change, the look, sprites) and the VBlank handler.
- `src/queue.asm`: the write queue: entries (address, length, bytes) charged length + 5 against the budget `DrainBudget` (170), and the drain.
- `src/sound.asm`, `src/oam_dma.asm`, `include/hardware.inc`: copied unchanged from spike S12.
- `include/gen.inc`: tiles, maps, Froggy's versions, notes and periods, made by `../convert.py`. Do not edit it.

`gbcli build` here builds `build/streaming.gb`. `python3 -B ../rebuild.py`
rebuilds everything from the art and the mockup, re-takes the screenshots and
re-measures.
