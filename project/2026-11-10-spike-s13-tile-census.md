# Spike S13: the music app's tiles, counted (2026-11-10)

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them.

The music app's two piano rolls need no tiles made at run time: every cell an edited roll can show is one of 91 fixed tiles. The band view and the creature view fit one scene together, at 163 of the background's 256 tiles as mocked. All five screens do not: they need about 700. So the app cannot be one scene whose screens are modes, as [05-kernel-sequencer.md](design/05-kernel-sequencer.md) ▸ Timing said, and the design has no way yet to change a sprite's pixels as the program runs, which flair needs. Ben ruled both the same day (open questions 91 and 92; ▸ The two questions). Leaf `uBdrg8`; the design is [2026-11-10-music-app-interface.md](2026-11-10-music-app-interface.md).

This spike is a count and arithmetic. No ROM was built.

## What was counted

`python3 -B spikes/s13/census.py` renders the five mockup screens at scale 1 with woodcase, cuts each into 8 × 8 tiles, and counts the different ones. It leaves out the cells where a 32 × 32 creature stands, since those are sprites (S12), and it replaces each piano roll with every tile an edited roll can need, generated from the mockup's own drawing rules (`spikes/s12/music_mockup.py`, `band_view` and `creature_view`).

| What | Background tiles |
|---|---|
| Band view, outside its rolls | 27 |
| Creature view, outside its roll | 52 |
| Chooser | 197 |
| Song options | 230 |
| Flair | 156 |
| All five, shared tiles counted once | 619 |
| Band view and creature view together | 74 |
| Every band-view roll cell (the playhead as lit tiles) | 83 |
| Every creature-view roll cell (the same) | 10 |
| Both rolls | 91 |
| **The two views with both rolls** | **163 of 256** |
| **All five screens with both rolls** | **704 of 256** |

Without lit tiles for the playhead the band view's cells are 72, both rolls 81, the two views 153 and all five 694.

**Why the rolls are small.** In the creature view a cell is one step of one note row, exactly one tile: empty on a plain or a tinted row, with or without a beat rule, or one of four pieces of a note (its start, body and end, and a one-step note). The lit playhead is the tonic row's tint, so it adds nothing. In the band view a cell is one step wide and a quarter of a row tall, and holds a 2-pixel bar at one of four heights, whole or ending, dark or dimmed, or a part of a drum hit.

**Calibration.** The generated sets were checked against the mockup's own rolls. Of the band view's 256 roll cells, 11 are not in the generated set, and they are the ones the rules leave out on purpose: the four voice glyphs (steps 0 and 1 of each row's top line) and the cursor bar's second column (step 0 of the selected row). Of the creature view's 224, 4 are not: the cursor's box. The same run prints these.

**What the figures do not show.** The mockup's text is in anti-aliased stand-in fonts snapped to four shades, and it is not laid out on the 8-pixel grid, so the three option screens would shrink if redrawn for tiles. By arithmetic they would not shrink enough: rolls 91, a label font on three grounds 108 (36 glyphs), a title font 52 (26 letters, two tiles each), large numerals 60 (ten, six tiles each), the fourteen 16 × 16 candidates 56, fifteen flair icons 60, and about 40 others come to about 470. Each screen is counted in one state, so other names and other note names add text tiles to these counts.

## What the write budget says

By arithmetic, from 04 §7: a tick may queue B = 170 bytes of background writes, an entry is a run of bytes on one map row or one tile's 16 bytes, and it is charged its length plus E = 5. A group's header charge is not counted here.

| Event | Entries | Charge | Ticks |
|---|---|---|---|
| The playhead moves, band view (lit tiles) | the old and new columns, 32 cells | 32 × 6 = 192 | over B in one tick. Light the new column in one tick and clear the old in the next: 96 each |
| The playhead moves, creature view | 28 cells | 168 | fits alone, not beside an edit. Split the same way: 84 each |
| A note goes in or comes out | one run in one row | at most 16 + 5 = 21 | 1 |
| The pattern turns, band view | 16 rows of 16 cells | 16 × 21 = 336 | 2 |
| The pattern turns, creature view | 14 rows of 16 | 294 | 2 |
| Zoom between the two views | 18 rows of 20 | 18 × 25 = 450 | 3, on a `double` map so it flips whole |
| A screen's tiles brought in | 16 bytes a tile | 21 a tile, 8 a tick | 150 tiles: 19 ticks, a third of a second |
| A creature's flair changes | 16 tiles a pose | 336 a pose | 2 a pose; three poses, 6; all four creatures, 24 |

A step lasts 7.5 ticks at 120 beats a minute, so a playhead written over two ticks has settled long before it moves again. The last two rows are what a mechanism would cost if the design had one (below); the flair row is the whole creature, which the ruled mechanism does not copy (▸ The two questions).

## What it means for the design

1. **The rolls are settled.** A fixed tile set and `settile`: no canvas, no tiles made at run time. S12's finding guessed "a few hundred tiles at most"; the count is 91. Two things must move out of the roll's cells to keep it that small: the voice glyph (into the creature's cell or the banner) and the cursor (the band view's bar stays inside the creature's column; the creature view's box becomes a sprite or an 8 × 8 box).
2. **The lit playhead is written over two ticks.** A sprite column behind the background would cost no writes and could slide, but no part of the design gives an actor that priority, and the band view would then use all 40 sprites. Parked.
3. **The band view and the creature view are one scene.** They share the rolls and the fonts, they fit, and zooming between them is three ticks.
4. **The chooser, the song's options and flair cannot be modes of that scene.** Question 91.
5. **Flair has no mechanism.** S12 showed it must be drawn into the creature's tiles. The canvas ([05-kernel-draw.md](design/05-kernel-draw.md)) draws pixels at run time, but only into background tiles, and a creature must be sprites to bop by a pixel. Question 92.

## The two questions

Both are in [11-open-questions.md](design/11-open-questions.md) with their options, and Ben ruled both on 2026-11-10 (rulings ▸ Thirty-seventh round).

- **91. How the app changes screens without stopping the song.** Ruled as recommended: separate scenes joined by `goto … seamless`, with 04 §7 saying what it does not say today, how a seamless change brings the new scene's tiles in (through the write queue, a few a tick, behind a fade). The song keeps playing and a screen takes about half a second to arrive.
- **92. How a creature's flair reaches its sprite.** The integrator recommended an actor that shows a canvas. Ben proposed something better and ruled it: a sprite has parts (a hat, a trick's accessory), the build stores each tile once for each combination of the parts that draw in it, and a change of part copies only the changed tiles from ROM. No RAM, and by arithmetic 6 to 10 tiles a change against the canvas's 48.

## What is not done

- No ROM. The costs of the two recommended mechanisms are arithmetic until they are ruled and a spike measures them.
- The three option screens were not redrawn on the tile grid; the 470 is an estimate.
- Ruled and still not in a prototype: the third "changing notes" mouth pose and the cursor bar in place of the selected ground (rulings ▸ Thirty-sixth round 22 and 23).
