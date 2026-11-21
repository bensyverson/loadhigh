# Spike S12: the band view, moving (2026-11-10)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them. `scripts/music_s12_compare.py` was retired with the ROM.

The music app's band view runs on a DMG as a 32 KiB hand-written ROM: four creatures bop and sing while a playhead walks the pattern at 120 bpm and the four voices play it, with Start, up, down, A and B working, and it costs 118 sprite tiles, 142 background tiles, 36 of 40 sprites with at most 10 on a line (the limit), and at worst 39% of a frame in the main loop and 60% of VBlank in the handler. Leaf `gvvG49`; the design is [2026-11-10-music-app-interface.md](2026-11-10-music-app-interface.md). The ROM is plain RGBDS assembly built with gbcli, not LoadHigh.

## Play it

The ROM is `spikes/s12/s12-band-view.gb`. It is an ordinary 32 KiB DMG cartridge image with no mapper, so it should run in any Game Boy emulator (SameBoy, BGB, mGBA, Emulicious) or on a flash cart. It opens playing, as the design says the app does.

| Button | Does |
|---|---|
| Start | pause and resume (the play mark turns into a pause mark) |
| Up, down | move the selection between the four rows |
| A | bring the selected creature in; it sounds from its next note |
| B | sit the selected creature out; it goes quiet, sleeps and keeps still |

Left, right and Select do nothing here.

## What was built

All four steps of the brief.

1. **The picture.** Banner, four rows, rolls, rules, glyphs, the cursor and the selection ground, Bun asleep with two Zs. Drawn the mockup's way, the ROM's screen matches the mockup pixel for pixel, with two exceptions, both deliberate. The title "SONG 2" is in a plain 6 × 7 face: the mockup's anti-aliased Pixelify Sans "2", snapped to four shades, reads as an "8". Moss's crown is 8 pixels wide, as `art/moss-*.txt` draws it; the mockup's is 10 (x 11 and x 20, lines 0–3 of the cell: eight pixels). `music_mockup.py`'s `tophat(crown=8)` makes the 8-wide one, so the mockup file must have been edited since. The ROM draws the art file.
2. **Motion.** The playhead lights one 8-pixel column at a time, a step every 7.466 frames (59.7275 fps ÷ 8 steps a second, kept exact with a 1/256-frame accumulator), and loops. Every playing creature is one pixel low for the first two steps of each beat. A playing creature shows its sing pose on every step a note covers; the drummer only on a hit's step. A creature sitting out shows its rest pose, does not move, and has Zs.
3. **Sound.** Lead on pulse 1 (half duty, a fading pluck), harmony on pulse 2 (quarter duty, steady), bass on the wave channel (a triangle), drums on noise (kick, snare, hat by lane). C major; pitch 0 is C4 on the pulses and C3 on the wave. The periods are `scripts/sound_periods.py`'s: the wave channel sounds an octave below a pulse channel at the same period, so one table serves both. gbcli's audio log decodes the first notes as E5, C3 and a kick on step 0, then G5 on step 2 and E5 on step 3, matching LEAD and BASS. A creature sitting out is silent. The timbres are placeholders.
4. **Buttons.** As in the table above.

## The choices

**Creatures are sprites; everything else is background.** A background tile cannot move one pixel, and the bop must. Each creature is eight 8 × 16 sprites (4 across, 2 down): four creatures take 32 of the 40 sprites and four on any line of their own rows. The bop changes the sprites' Y; the sing pose changes their tile numbers. Both are writes to OAM only, so moving costs no tiles and almost no time.

**Four shades in a three-shade sprite.** A creature's lightest shade (0) is left transparent, and the row's ground, which is shade 0, shows through: exact in the three rows that are not selected. The selected row's ground is shade 1, so there a second layer of sprites in palette OBP1, whose only color is shade 0, puts the lightest pixels back. It uses only the 8 × 16 cells that hold any shade 0: 2 to 4 sprites per creature and pose. So every creature is drawn exactly as its art file, in every row and pose; no pixel is redrawn.

**The bop is one pixel down on the beat and back up half a beat later**, for every playing creature at once. Dropped, a creature's last line falls on the first line of the row below. That is where the line limit bites (below).

**The background is precomputed.** Each row's 4 × 20 tiles exist in ROM for every state: selected or not, sitting out or not, and with every roll column lit (the playhead) or not. Moving the playhead rewrites 32 map entries (the old column and the new, in four rows); a change of selection or of who is sitting out rewrites one row's 80 entries, one row per frame. VRAM is written only in VBlank, from a job the main loop queues.

## What it costs

Each figure comes from `python3 -B spikes/s12/rebuild.py`, which runs every command below in `spikes/s12/band-view/` (with `--dir` pointing there) and prints the results. KEYS is the run that presses every button: `DOWN@200 -DOWN@202 A@230 -A@232 B@300 -B@302 UP@330 -UP@332 START@360 -START@362 START@400 -START@402`.

| What | Measured | How |
|---|---|---|
| Sprite tiles | 118 (59 8 × 16 pairs, one of them blank) | `convert.py`'s count, reconciled with the ROM: `gbcli sym '*Tiles*'` puts `SpriteTiles` at $0150 and its end at $08B0, 1,888 bytes = 118 tiles |
| Background tiles | 142 | the same: `BgTiles` $08B0 to $1190, 2,272 bytes = 142 tiles |
| Sprites in use | 36 of 40 at most (32, plus the selected creature's 2 to 4) | `gbcli run build/band-view.gb --session s12-oamj --frames 480 --keys KEYS --oam-log --json`, counted by `rebuild.py`'s `report_lines` |
| Most sprites on one line | 10, the limit, from frame 11 on line 48; none dropped | the same run; plain `--oam-log` also names dropped objects (none) |
| Worst main-loop pass | 27,652 T of a 70,224 T frame (39.4%); mean 11,566 T | `gbcli run build/band-view.gb --session s12-measure --to MainWork`, then `gbcli measure MainWork..MainDone --session s12-measure --iterations 470 --keys KEYS --frames 500` |
| Worst VBlank handler | 2,756 T of VBlank's 4,560 T (60%); mean 1,110 T | `gbcli measure VBlank..VBlankDone`, same flags; this leaves out the handler's 4 pops and `reti` (about 80 T) |
| VRAM writes dropped | none over the KEYS run | gbcli warns of every write the PPU ignored. Calibrated: a copy of the ROM with a 250-loop delay at the top of the handler drew "846 VRAM writes ignored in mode 3" |
| ROM | 8,740 bytes of ROM0's 16,384 used; the file is 32,768 bytes, the smallest size | `build/band-view.map`, SUMMARY |
| First build | 0.08–0.10 s wall | `rebuild.py` times `gbcli build` |

Of the 8,740 bytes, about 7,000 are data: tiles (4,160), row maps (2,560), and the banner, poses, notes and periods (about 300). The rest, about 1,700, is code.

The ten sprites on line 48 are Froggy's bottom four, its two overlay sprites (it is selected) and Bun's top four: Froggy has dropped onto the first line of Bun's row, and Bun, asleep, has not. Bun selected over a sleeping Moss also peaks at 10 (`--keys 'DOWN@20 -DOWN@22 A@30 -A@32 DOWN@40 -DOWN@42 B@50 -B@52 UP@60 -UP@62' --frames 200 --oam-log --json`). By arithmetic, a selected creature with its lightest shade in all four columns of its lower half, dropping onto a creature that sits out, would put 12 on that line, and the lower creature would lose two 8-pixel pieces of its top line on each beat. None of the four placeholder creatures does.

**Checks.** `rebuild.py` takes five screenshots in `spikes/s12/shots/`: `s12-rest.png` (paused at step 5, everyone at rest), `s12-midnote.png` (step 7, Froggy and Moss mid-note), `s12-beat.png` (step 8, the playing creatures down a pixel and singing), `s12-mockup.png` (step 6, the mockup's playhead) and `s12-buttons.png` (down and A: Bun selected and playing, step 9). Each is compared at scale 1 with the screen `convert.py` predicts for that state; all five differ in 0 pixels. To show that the check can fail, the beat shot is also checked as if nobody had dropped: 632 pixels differ, as they should.

## Build and run

    python3 -B spikes/s12/rebuild.py

This renders the mockup (woodcase), runs `convert.py` to write `band-view/include/gen.inc`, deletes `band-view/build` and `band-view/.gbcli`, builds, copies the ROM to `spikes/s12/s12-band-view.gb`, takes and checks the shots, and measures. It ran from clean on 2026-11-10 and passed.

> **Corrected 2026-11-10.** It no longer passes: the mockup's band view was edited after this spike (the selection is now a cursor bar, rulings ▸ Thirty-sixth round 23), so `convert.py`'s first check stops on 536 differing pixels. The ROM is unchanged. Spike S14's `rebuild.py` rebuilds this background without that check. `gen.inc` is committed, so `gbcli build` in `spikes/s12/band-view/` alone also builds the ROM. gbcli is `/Users/ben/git/gbcli/target/debug/gbcli` (env `GBCLI`).

Files: `spikes/s12/convert.py` (art, notes and mockup to `gen.inc`, and the screenshot check), `spikes/s12/rebuild.py`, `spikes/s12/pngio.py` (copied from S11), `spikes/s12/band-view/` (the gbcli project: `src/main.asm`, `src/sound.asm`, `src/oam_dma.asm`, `include/gen.inc`).

## What it suggests for the design

- **Animation is cheap; tiles and the line limit are the budget.** The bop and the sing pose are OAM writes. What they spend is sprite tiles (a pose for four creatures is about 58 tiles here, after shared tiles are merged) and sprite slots.
- **A third pose fits; a costume as extra sprites does not.** Sprites may use 256 − (142 − 128) = 242 tiles beside this background. A third pose for all four is roughly another 58, about 176 in all; a fourth would be about 234, at the edge. A costume cannot be more sprites on top: the default view already has 10 on one line and only 4 sprites spare. A hat or glasses must be baked into the creature's tiles. Since a creature wears one costume in a pattern, VRAM need hold only the current costume's tiles; changing them when the pattern changes is about 16–32 tiles (256–512 bytes) per creature, a few VBlanks' copying. Not built or measured.
- **The 32-pixel cell is full.** The art fills all 32 lines, so a drop always reaches the next row, and the line count rests on how much lightest shade the art has. Drawing creatures 31 lines tall does not help, since a sprite counts on every line it spans. A sleeping creature never moves, so it could be drawn in the background and give up its sprites. That would end the limit worry, but its tiles then depend on the ground behind it.
- **The selection ground costs sprites, not tiles.** Making the selected ground shade 0 and marking selection only with the cursor would drop the overlay altogether.
- **An editable roll cannot be precomputed.** The 142 background tiles cover this one song in every state. Notes that a child edits need roll tiles made at run time from a fixed set of cell kinds (a bar at one of four heights in a tile row, full width or ending, under a beat rule or not, lit or not, dim or not). By arithmetic that set is a few hundred tiles at most before shared tiles are merged, so it needs planning against the 256 the background can address. Not measured.

  > **Corrected 2026-11-10 (spike S13, [finding](2026-11-10-spike-s13-tile-census.md)).** Counted: 83 tiles for the band view's rolls and 10 for the creature view's, 91 together. They are a fixed set placed with map writes, so nothing is made at run time.
- **Back-to-back notes hold the mouth open.** Froggy's notes touch, so he sings from step 0 to step 14 without a break, and Bun, brought in, sings through all 16 steps. If a sing should read as one note, the mouth could close for a frame or two between notes. This is for Ben to judge by playing.

## What is not done

- The playhead's move reaches the screen one frame after its step's sound (the main loop starts the notes, and the next VBlank writes the map).
- Resume starts the current step over, so a held note that began earlier stays silent until the next note.
- The drummer's hits dim when he sits out, though the mockup never shows that (it dims notes only).
- Left and right (patterns, and beats while paused), Select, the pattern dots' meaning, and every other screen are not built, as the brief says.
- Sound has not been listened to by a person; the voices are checked only by gbcli's decoded audio log.
