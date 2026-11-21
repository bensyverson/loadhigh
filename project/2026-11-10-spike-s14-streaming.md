# Spike S14: a screen streamed in and a change of flair by parts, measured (2026-11-10)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them.

Both mechanisms of the [seamless-tiles and sprite-parts proposal](2026-11-10-seamless-tiles-and-sprite-parts-proposal.md) work on a DMG, and the song does not notice either. With the LCD on and the band view's song stepping every tick, Select fades to blank in 4 ticks, streams Song Options' 226 new tiles and its 18 map rows through a write queue drained at B = 170 a frame, and fades back in: the new screen is whole 40 frames (0.67 s) after the press, and the way back takes 25. Changing Froggy's hat queues 8 tiles and is whole in 1 to 3 frames; his trick, 14 tiles in 2 to 3; both at once, 18 in 3 to 4; a different creature, 28 in 4 to 5. Over a run with two screen changes and four changes of look, every one of the song's 330 sound writes lands on the same frame, register and value as in a run with no button pressed; no VRAM write was ignored; no frame lagged. Where the proposal's arithmetic was wrong: it left the new screen's map out of the screen's time, it put a trick at 6 to 10 tiles (14 here), and it undercounted the tiles where a hat and eyewear both draw, so a creature's versions cost about twice its estimate (▸ What it suggests). B = 170 is about 15% under what this drain can do: 200 worked and 210 overran. Leaf `yJhvPl`. The ROM is plain RGBDS assembly built with gbcli, not LoadHigh.

## Play it

The ROM is `spikes/s14/s14-streaming.gb`, a 32 KiB DMG cartridge with no mapper; it should run in any Game Boy emulator or on a flash cart. It opens on spike S12's band view, playing.

| Button | Does |
|---|---|
| Select | fade out, stream Song Options in, fade in; again to come back (Song Options does nothing else) |
| A | Froggy's hat: bare, thin, narrow, square |
| B | Froggy's trick (his eyewear): plain, shades, visor |
| Start | who stands in Froggy's row: Froggy or Mimi (the cat), keeping the hat and trick |

A, B and Start work only on the band view. The selected row is Moss's, and Bun sits out, so the screen is S12's with the selection moved.

## What was built

1. **A write queue** (`streaming/src/queue.asm`) modeled on 04 §7's: an entry is (VRAM address, length, bytes), charged length + E with E = 5, against B = 170 a tick; the VBlank handler drains a published tick's entries with spike S3's threaded, stack-popping copy (4.5 M-cycles a byte). Every VRAM write in the ROM goes through it: the playhead, the streamed screens and the flair. B is a byte in ROM (`DrainBudget`) so a run can patch it.
2. **The screen change.** On Select the old screen runs 4 more ticks while BGP and OBP0 step through $A4, $94, $50, $00 (4 ticks need 4 levels, so the shades fade unevenly; OBP1, the selection overlay, is 0 throughout). The next tick is the new screen's first: each tick queues as many of its tiles as fit what is left of B, then its map rows (20 bytes, 25 charged), then the palettes step back over 4 ticks. Song Options' tiles are cut from the mockup at scale 1 (`woodcase shot … "Song Options"`), snapped to four shades: 230 different tiles, of which 4 are the band view's, so 226 are streamed, into the 118 slots the band view does not use and then over 108 it does. The way back streams those 108 again. Sprites are hidden while Song Options shows. The song is stepped by the main loop every tick, first thing, as in S12.
3. **The playhead through the queue.** Moving it writes 32 single map cells, 192 charged, over B, so the new column is lit in one tick and the old one cleared in the next, 96 each, as spike S13 proposed.
4. **Parts.** Froggy's row has `who` (froggy, mimi), `hat` (4 variants, music_mockup.py's `tophat` with crowns 0, 2, 4, 8) and `trick` (plain, `shades`, a visor), drawn as layers over each pose by `convert.py`, each creature with its hat and eyewear at its own head and eyes. For each of the row's 32 tiles (2 poses × 16) the build stores one version per combination of the parts that draw in it, and a table of three strides (who, hat, trick) that maps a look to a version; a part's change marks the tiles whose version depends on that part, and the main loop queues them as the budget allows. The row's tiles have sprite slots 0–31 of their own. A check: Froggy bare-headed in shades is S12's Froggy exactly, in both poses.

## What it costs

Each figure comes from `python3 -B spikes/s14/rebuild.py`, which runs every command below in `spikes/s14/streaming/` (with `--dir` there) and prints the results. KEYS is the run that presses everything: `SELECT@100 -SELECT@102 SELECT@200 -SELECT@202 A@260 -A@262 B@280 -B@282 START@300 -START@302 A@320 B@320 -A@322 -B@322`, 360 frames.

**The screen change**

| What | Measured | How |
|---|---|---|
| Streamed into Song Options | 226 tiles (3,616 bytes) and 18 map rows (360 bytes): 5,196 charged | `convert.py`'s count; `u16[wStreamTiles]` read after the change agrees |
| Streamed back | 108 tiles (1,728 bytes) and 18 map rows | the same |
| Press to the new screen whole | 40 frames, 0.670 s: 4 fading, 32 streaming (29 of tiles, the last with 5 map rows, then 3 of map), 4 fading in | `gbcli run … --keys 'SELECT@100 -SELECT@102' --until '[wMode] == 1'`, then `--read 'u16[wChangeStart]' --read 'u16[wChangeDone]'` (the tick that read the press, and the first frame drawn whole) |
| Back | 25 frames, 0.419 s | the same, Select again |
| Worst VBlank handler while streaming | 4,068 T of VBlank's 4,560 (89%); to the drain's end 4,016 T; mean 3,792 | `gbcli run … --until '[wMode] == 3'` (the first streaming tick), then `gbcli measure VBlank..VBlankDone --iterations 34` and `VBlank..VBlankDrained`; both leave out the pops and `reti` (about 80 T) |
| VRAM writes ignored | none over KEYS at B = 170 | gbcli warns of every write the PPU ignored; calibrated by the budget sweep below, which drew 140 at B = 210 |
| LCD off during a change | never: the 8 LCD-off frames are the start's | `gbcli run … --keys KEYS --frame-budget`: `lag=0 lcd_off=8` |
| The song | all 330 sound writes on the same frame, register and value as with no button pressed; 281 on the same line, the rest up to 6,208 ticks (3,104 T) later, because a longer drain starts the tick later | `gbcli run … --frames 360 --audio-log --json`, with no keys and with KEYS, compared write by write; 5 of the 30 frames that start a note fall inside a screen change |

**The change of look** (a press at each of the 8 ticks of a step, from a checkpoint at step 8; `gbcli run --at step8 --keys 'A@d -A@d+2' --frames 20 --read '[wFlairCount]' --read 'u16[wFlairStart]' --read 'u16[wFlairDone]'`)

| Change | Tiles queued | Frames until whole |
|---|---|---|
| hat (A) | 8 (128 bytes) | 1, or 2 to 3 when the press meets the playhead's two 96-charge ticks |
| trick (B) | 14 (224 bytes) | 2 to 3 |
| hat and trick at once | 18 (288 bytes) | 3 to 4 |
| who (Start) | 28 (448 bytes): 4 of the 32 tiles are empty for both creatures | 4 to 5 |

| What | Measured | How |
|---|---|---|
| Froggy's row's tiles | 32: 14 touched by neither hat nor trick, 4 by the hat only, 10 by the trick only, 4 by both; who draws in 28 | `convert.py` |
| ROM for the versions | 212 tiles, 3,392 bytes for two creatures (108 tiles, 1,728 bytes, for one); the stride table 160 bytes; the parts' tile lists 53 | `convert.py`, reconciled with `gbcli sym 'FlairVersions*'`: $5595 to $62D5, 3,392 bytes |
| Working out which tiles changed | 596 T for the hat (8 tiles marked), 2,036 T for who (28) | `gbcli measure FlairMark..FlairMarkDone --keys 'A@1 -A@3'`, and `START` |
| Queueing them, per tick | up to 20,920 T for 8 tiles (29.8% of a frame), about 1,900 T a tile, most of it copying the 16 bytes from ROM into the queue | `gbcli measure FlairScan..FlairScanDone --iterations 4 --keys 'START@1 -START@3'`; `gbcli run --profile` puts 922 T a call in `QAppend` |
| Worst VBlank handler, whole KEYS run | 4,068 T (89%); mean 1,776 | `gbcli measure VBlank..VBlankDone --iterations 350 --keys KEYS --frames 380` |

**The whole program**

| What | Measured | How |
|---|---|---|
| Worst main-loop pass | 31,904 T of a 70,224 T frame (45.4%); mean 13,129 | `gbcli run … --to MainWork`, then `gbcli measure MainWork..MainDone --iterations 350 --keys KEYS --frames 380` |
| Lag frames | none | `--frame-budget` above |
| Sprites | 36 of 40 at most, 8 on a line at most, none dropped | `gbcli run … --keys KEYS --oam-log --json`, counted by `rebuild.py` |
| ROM | ROM0 8,770 bytes, ROMX 8,917 (bank 1, fixed without a mapper) | `streaming/build/streaming.map`, SUMMARY |
| Tiles | 102 sprite tiles (Froggy's row 32), 138 background tiles for the band view (S12's 142 less its paused banner) | `convert.py` |

**What the drain can do.** `rebuild.py` patches B upward (`gbcli run … --patch DrainBudget=N --keys …`) and streams at each:

| B | A tick carries | Worst VBlank..VBlankDrained while streaming | VRAM writes ignored |
|---|---|---|---|
| 170 | 8 tiles, or 6 map rows | 4,016 T | 0 |
| 189 | 9 tiles, or 7 rows | 4,388 T | 0 |
| 200 | 9 tiles, or 8 rows | 4,592 T | 0 |
| 210 | 10 tiles | 4,760 T | 140 |

A tile costs 372 T in the drain (4,388 − 4,016), 17.7 T a charged byte; what is left, about 1,040 T, is the interrupt's entry, OAM DMA (640 T) and the palettes. The last write must land before line 0's mode 3, 4,640 T after VBlank begins, so this drain can take about 200 charged bytes a frame: 9 tiles, not 8. S12's sound runs in the main loop, so nothing else shares VBlank here; the design's audio driver would.

**Checks.** `rebuild.py` takes fourteen screenshots in `spikes/s14/shots/`: `s14-before.png` (step 6), `s14-midfade.png` (the second fade step, BGP $94, read back from `rBGP`), `s14-midstream.png` (tiles landing under a blank screen), `s14-options.png`, `s14-back.png` (back on the band view, step 5, on the beat), `s14-hat1`–`3`, `s14-trick1`–`2`, `s14-both`, `s14-who` and `s14-who-dressed` (Mimi in the thin hat and shades). Each is compared at scale 1 with the screen `convert.py` predicts, the fades by applying the palette to the background and OBP0 and leaving the overlay at shade 0: all fourteen differ in 0 pixels. To show the check can fail, the mid-fade shot checked as unfaded differs in 3,897 pixels, and the first hat checked as bare in 38.

## Build and run

    python3 -B spikes/s14/rebuild.py

This renders the mockup's Band View and Song Options (woodcase), runs `convert.py` to write `streaming/include/gen.inc`, deletes `build/`, `streaming/build` and `streaming/.gbcli`, builds, copies the ROM to `spikes/s14/s14-streaming.gb`, takes and checks the shots, and measures. It ran from clean on 2026-11-10 and passed. `gen.inc` is committed, so `gbcli build` in `spikes/s14/streaming/` alone also builds the ROM. gbcli is `/Users/ben/git/gbcli/target/debug/gbcli` (env `GBCLI`).

Files: `spikes/s14/convert.py` (screens, parts and versions to `gen.inc`, and the screenshot check; it imports S12's `convert.py` for the band view, its art and its drawing), `spikes/s14/rebuild.py`, `spikes/s14/streaming/` (the gbcli project: `src/main.asm`, `src/queue.asm`, and S12's `src/sound.asm`, `src/oam_dma.asm` and `include/hardware.inc` unchanged).

**S12's own check now stops.** S12's `convert.py` begins by checking its drawing against the mockup, and since S12 the mockup draws the selection as a cursor bar (rulings ▸ Thirty-sixth round 23), so it exits on 536 differing pixels; `python3 -B spikes/s12/rebuild.py` therefore fails today though S12's ROM is unchanged. S14 does not use that check: it rebuilds S12's background itself and checks instead that S12's drawing differs from today's mockup only in the title's box, the selected row's creature cell and Moss's crown (842 pixels, all there).

## What it suggests for the design

- **Both mechanisms stand as ruled.** A screen's tiles can arrive behind a fade with the LCD on, and the song's every write stays on its frame; a part swaps only the tiles it draws in, a few frames at most.
- **A seamless change's time must count the map.** The proposal put 150 tiles at 4 + 19 + 4 = 27 ticks. The new screen's map is 18 rows, 450 charged, about 3 ticks more, and here the change took 4 + 32 + 4 = 40 ticks for 226 tiles. `ldh budget --writes` should print tiles and map together.
- **"About 150" tiles was low for these screens.** Song Options needs 226 the band view lacks (S13 counted 230); the screens were not redrawn on the tile grid, which S13 says would shrink them but not by enough to fit together.
- **The share k should be the tick's remainder, not B minus the worst.** With W the band view's worst other writes, a playhead column (96), k = ⌊(170 − 96) ÷ 21⌋ = 3 tiles a tick; taking what each tick leaves gives 8 on the ticks the playhead is still, which is most of them. Either way the program must append streamed tiles a share at a time: a plain FIFO given all 226 at once would hold the playhead's writes behind 30 ticks of tiles.
- **Count the tiles a hat and eyewear share.** A hat's brim and eyes sit in the same tile row on both creatures here, so 2 of a pose's 16 tiles carry every hat × trick combination, and the eyewear spans 7 tiles a pose, not 3 to 5. Measured at 2 poses, 4 hats and 3 tricks, a creature is 108 tiles (1.7 KB). At the proposal's 3 poses, 4 hats and 6 tricks the same counts give, per pose, 7 + 2 × 4 + 5 × 6 + 2 × 24 = 93 tiles, so about 279 tiles, 4.4 KB, a creature, and about 62 KB for fourteen [I: from the measured counts per pose; the art is placeholder], against the proposal's 2.4 KB and 34 KB. Fourteen creatures need a mapper, so the music app is not a 32 KiB cartridge.
- **A trick is 14 tiles, a creature 28 here (42 to 48 with three poses).** The proposal's 6 to 10 tiles a hat or trick held for the hat (8). A trick took 2 to 3 frames, a new creature 4 to 5.
- **The playhead competes.** Its two 96-charge ticks around each step leave 3 tiles each, so the same hat change takes 1 frame or 3 by when it is pressed. Nothing waits long, but `pending` is true for a varying number of ticks; the design already compares it like state, and the interpreter must replay the same shares.
- **B = 170 has room for tiles.** This drain with OAM DMA did 200 charged bytes a frame (9 tiles); S3 measured 176 for its drain with groups and lanes, and 170 with the STAT work. 170 stays right for the design's runtime, which shares VBlank with the audio driver; the spike shows the margin is there, not that B should rise.
- **The queue copies every byte twice.** An entry holds its bytes, so a tile from ROM is copied into the queue by the main loop (about 920 T a tile in `QAppend`, most of a who change's 20,920 T tick) and out of it by the drain. An entry that names a ROM source (address, length, source) would save the main loop's copy; the drain could point SP at ROM. Not built or measured.
- **The fade's steps.** On the DMG a palette fades in three shifts, so `fade 4` needs a fourth level; here the shades fade unevenly ($A4, $94, $50, $00). The design should say which levels a `fade N` other than 3 uses.

## What is not done

- Song Options does nothing; it is a picture. Chooser and Flair were not built.
- Froggy is not the selected row: a selected creature's lightest shade is redrawn by overlay sprites (S12), and those would need versions too, and their count changes with the look. Not built.
- The parts' art is placeholder, and a part that differs by pose (the proposal's third dimension) was not tried.
- The sound is S12's, run from the main loop; a VBlank audio driver would take from the drain's margin.
- The look and the screen do not interact: A, B and Start are ignored while a screen change runs or Song Options shows.
