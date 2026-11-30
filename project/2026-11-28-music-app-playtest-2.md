# The music app's second playtest (2026-11-28)

Ben played the ROM and gave feedback on lag, song playback, navigation, fonts and the pattern
editor. This note records what the ROM does now, the decisions taken, and the work it becomes.
The work is job container `HYnk9j` under `MpVDjT`; the screen comparison and Ben's sign-off stay
on `e4zM73`, and per-pose hat/trick shifts stay on the existing compiler leaf `oKMkVI`.

## What Ben asked for

1. The song drags when navigating (worst when changing patterns) and when holding B to clear
   notes. Let transitions take longer if that keeps the song in time. Replace the vertical
   playhead with a 2 px indicator above the sequence.
2. Play the patterns in order as a song; Up from the top row picks the Play mark, A toggles
   Pattern Loop / Song Loop. An untouched pattern plays the pattern it was copied from.
3. Replace the Select ring with a tabbed screen: SONG • BAND, Band selected; left/right in the
   tab bar; down into a tab; Select back to Song; A on a Band row opens Flair; Flair's first row
   is Hat, left/right changes, Back in the navbar; more scales and a visual Song tab.
4. The hero fonts look rougher than the mockup and space unevenly.
5. A drum editor that is not the bottom three rows; six sounds; every sound's artwork editable.
6. Note labels need 1 px, Up at the top should page octaves, the portrait should be on paper, a
   left margin, no horizontal rules, and notes should read as pills.
7. Hats do not follow the head between poses.

## What the ROM does now

Measured on `main` `87b3b163` with the sparse test song (`scripts/music_song.py`, 4/8/4/2) and
`gbcli run --frame-budget`. A lag frame is a frame in which the CPU never halted, i.e. the tick
ran into the next frame.

| scenario | lag frames | reading |
|---|---|---|
| RIGHT to change pattern | 6 of the next 11 | 6 ticks in 11 frames; about 0.1 s of drag |
| B held for 40 frames | 16 of 80 | about 0.27 s of drag while erasing |
| SELECT into the Chooser | 18 of 80 | the tileset stream plus the screen repaint |

Reproduce:

```
python3 -I scripts/music_song.py target/turn-song 4 8 4 2
target/debug/ldh build target/turn-song --out target/turn-rom/music.gb
gbcli run music.gb --frames 200 --session s --json
gbcli run --frames 80 --session s --keys 'RIGHT@0 -RIGHT@3' --frame-budget --json
```

The sequencer is not the problem. Drawing has a calm budget of 5 down to 2 cells a tick by the
number of singers, but `burst` (a turn, a button press, or B held) draws 16 cells a tick whatever
the audio load is. Each cell is roughly 1k M-cycles, and a tick that starts notes is already near
the 17,556 M frame, so the tick overruns and the step clock loses time. A plain navigation press
currently triggers a full note refresh and a burst although it changes no notes; a B held over an
empty step does the same. A pattern turn also refreshes all four creatures even when the pattern
it turns to is untouched and its source, and so its content, did not change.

## Decisions

### 1. Audio first, then the picture

The frame belongs to the sequencer. Drawing spends what is left, and a tick that starts notes
draws nothing. While playing, the calm budget applies to bursts, screen paints and tileset
streams alike; when paused, drawing is fast. Transitions may take longer; a brief screen load is
acceptable, and the tabs are richer for it.

The playhead becomes a 2 px indicator along the top of the sequence in both views, one background
tile a step, so a move is two cell writes (the new step and the old) instead of 32 in the song
view or 14 in the pattern view. It may overlap the top 2 px of the first row; Ben accepted that.
The vertical tint goes.

A turn refreshes only content that changed: if the new pattern's source is the same, no creature
is refreshed. Re-dressing a row (who, hat, trick) is spread one row a tick. A plain press marks
nothing; B does nothing on a step with no note.

### 2. Song mode and 16 pattern slots

Song mode is app-side: the waltz in 05 already chains bars. A `mode` (pattern loop / song loop)
advances 1..16 at a bar's first tick and loops; an untouched pattern plays the pattern it was
copied from (the existing `source` model); left/right still queue at the bar end and keep the
mode. The Play mark is a focus target reached by Up past the top row; A toggles it.

Sixteen patterns is an app limit, not a kernel one (`Pattern[8]`, `& 7`, eight dots, a 1-8
numeral). Ben chose **16 patterns and 3 saved songs** over 10 patterns and 4 songs. A 16-pattern
song is about 2,330 bytes; 4 save slots (3 songs and the memory slot) are about 9.3 KB, so the
game declares `sram: 32768` (the target lists it) and `save_slots: 4`. Verify save banking in the
build; if 32 KB does not work, the fallback is 12 patterns with 3 songs in 8 KB, or 10 with 4.
The banner takes 16 dots and a two-digit number by rearranging its tiles. Stored scales, steps
and drum notes keep their meanings.

### 3. Tabs

The hierarchy is Ben's: Select in Song opens the tabbed screen at Band; left/right on the tab bar
picks SONG or BAND; down enters a tab; Select returns to Song; A on a Band row opens Flair. In
Flair the rows are Hat and Trick, left/right changes the value, Back sits in the navbar, and B or
Up+A returns to Band. Flair cannot change the creature.

Internally each tab may be its own scene. The merged Band + Song screen is over the 255-tile
limit and Flair alone is 239, so a scene per tab with a shared tab-bar look is the practical
form. The change is a paced `goto ... seamless`; a brief load is acceptable and the tabs can be
visually rich. Keeping one scene stays possible later if the art shrinks, but nothing depends on
it.

**Built 2026-11-29 (leaf `zf5I2a`).** Chooser is the Band tab and Options the Song tab, each with
the same 16 px bar (`SONG`, `BAND`, the selected tab inverse) in its former banner rows; Stage's
Select opens the Band tab with the bar focused, left/right on the bar change tabs with
`goto … seamless fade 4`, down enters the first row and up returns to the bar, Select returns to
Stage and B keeps its Stage shortcut. A on a Band row opens Flair for that row. Flair's rows are
the hat and the trick under a 16 px Back bar (Up focuses it, Down returns, A/Select leaves, B or
Up+A returns to Band); it cannot change the creature. The song plays through every change. The
counts are Stage 244, Chooser 185, Flair 173 and Options 135 tiles. (**2026-11-29, leaf `Ds2ieE`:**
Options is 163 after its hero column; the four total 765.)

### 4. Song tab visuals and scales

The mockup's left icon column comes back: a large glyph for the slot, the key letter, the scale
size and the tempo, with the nav bar unchanged at 16 px. The 32 px numerals cost about 150
tiles for every value; the leaf brings the exact count before committing. If it does not fit,
the fallback is 16 px heroes or dropping the redundant large creature names from the Band tab.

Scales keep blues and add dorian, phrygian, lydian, mixolydian, aeolian, locrian and harmonic
minor, appended after the current four so saved songs keep their scale. The full name shows in
the row when selected; three-letter abbreviations are only for tight spaces.

**Built 2026-11-29 (leaf `Ds2ieE`).** The scales are `sequencer.Scale`'s six modes and harmonic
minor after `blues` (`aeolian` shares the natural minor's table), and the app cycles all eleven.
The Song tab's left column shows the slot's number, the key's letter, the scale's size and the
tempo; the mockup's 32 px set would be 210 tiles and put ROM0's plan 48 bytes over (16,432 of
16,384), so the fallback is built: 16 px glyphs in the pattern number's Jersey face, 163 tiles of
255, the plan 16,123 with 261 bytes free. The key's sharp is named from the picker's own cells;
the scale's name is full, `HARMONIC MINOR` eight tiles, none abbreviated. A tileset of 164 tiles
crosses a bank and adds 264 plan bytes, so 163 is the ceiling today.

[The Song tab beside the mockup](2026-11-29-song-tab-beside-the-mockup.png): the mockup's
`Song Options` at the left and the app's Song tab on the ROM at the right, each at 3x. The
reproduction is `woodcase shot project/mockups/music-app.umbra "Song Options" --out mockup.png`
and `ldh build crates/ldh-interp/tests/it/music_app` then
`ldh run crates/ldh-interp/tests/it/music_app --on rom --logic-ticks 400 --keys 'SELECT@30 -SELECT@31 RIGHT@120 -RIGHT@121' --shot rom.png`, each joined side by side.

### 5. Drums

Six sounds: kick, snare, closed hat, open hat, tom, crash. They are `Drum` data (rate, pace,
length), appended after the current three; stored hits 1-3 keep their meaning. A drum mode of the
pattern view shows six named lanes with icons, one hit a step, up/down lane, left/right time, A
toggles; the band's drum roll shows the same lanes.

The artwork is a source PNG sheet in `examples/music/art/` (six cells and a chars file), read by
the generator and validated by `check`, so Ben can edit it the way he edits the creature sheets.
It is not drawn by Python.

### 6. Pattern editor polish

- The note label's 1 px gap: the A-G glyphs are 5 px wide with a blank last column and sit at
  x=4 in an 8 px tile; moving them to x=3 leaves exactly 1 px.
- Octave paging: a visible base octave, Up at the top pages to the next octave with the cursor at
  the bottom, Down mirrors it; the app's 0..13 clamp goes and `sequencer.top` (31 places) is the
  limit.
- Pills: the four cell variants (start, body, end, single) become 4 px capsules with one
  highlight on the left end, in both views.
- The portrait ground becomes paper, the name and role get a one-tile left margin, and the
  horizontal row rules go (they cost no runtime cycles, but they cost tiles).

### 7. Fonts

The three faces are third-party Google Fonts under the SIL Open Font License: Tiny5 (The Tiny5
Project Authors), Pixelify Sans (The Pixelify Sans Project Authors) and Jersey 25 (The Soft Type
Project Authors). The TTFs are in `project/mockups/music-app.umbra/fonts/`; `scripts/music_fonts.py`
and `scripts/ttf_raster.py` rasterize them into `examples/music/fonts/`. The OFL text and the
copyright lines are not in the repo yet and should travel with the glyphs. If Ben modifies a TTF
itself, the OFL's reserved-name rule may require a new name; editing the generated `.yaff` and
tile sheets is the simpler path, and those become the source after generation.

The roughness is the per-glyph tile cut: each glyph is quantized to whole 8 px tiles on its own,
so its left bearing becomes blank space and the right gap depends on its width. Lay out each
whole word or string at the font's pen positions, then cut the run into tiles; use `names-16` for
creature names and `names-14` for titles; right-align the pattern numeral and render tempo
strings as runs. That is the mockup's look.

**Built 2026-11-29 (leaf `0XQYsM`).** The sheets' `.chars.txt` now carry each glyph's advance and pen column, and `scripts/music_ui.py`'s `Face` composes a word at the pen positions and cuts it into columns; the tab bar's SONG, BAND and BACK are runs (five columns instead of six), and the pattern number's digits are flush right in their two cells. The Stage banner's `SONG 1` is not a run: at pen positions it is six columns but five tiles over its shared cells, and Stage's tileset crosses its bank at 246 tiles (245 links, 244 is the table's), so it keeps its six cells; the creature names keep the 14 px face's shared cells too, since their runs are 178 tiles (55 even as 16 px cells) against the 42 the name table holds. Stage is 244 of 247 and bank 0 16,123 of 16,384. The SIL OFL text and copyright lines are in `examples/music/fonts/OFL.txt`, linked from that folder's README, which now names the `.yaff` and the sheets with their `.chars.txt` metrics as the source after generation.

### 8. Hat offsets

Not an app bug: the sprite-part system draws a part's sheet identically over every pose, so a
per-pose pixel shift is not expressible yet. The language feature is `oKMkVI`; the art already
carries the shifts in `NAME-shifts.json`. It stays its own compiler leaf and is built with the
art pass.

## Work and order

Container `HYnk9j`. Leaves, in the order I would build them:

| leaf | title | why this order |
|---|---|---|
| `aa7qmm` | tick audio-first: budget, 2 px playhead, no-op refreshes | the live-play problem; nothing else is worth tuning first |
| `SvdQuG` | song mode, 16 patterns, 3 saved songs | small, independent of the art, and settles the song model |
| `L8OQkl` | pattern editor polish | the view Ben performs in, right after the tick |
| `JRFIV2` | drum lane editor and six sounds | builds on the polished pattern view |
| `zf5I2a` | tabbed Song/Band/Flair screens | the hierarchy, after the screens' content is settled |
| `Ds2ieE` | Song tab hero glyphs and the scale set | needs the tab and its tileset |
| `0XQYsM` | fonts: whole-word layout, 16 px names, numerals, OFL | changes every screen's art, so last |
| `oKMkVI` | per-pose part shifts (existing) | compiler work; parallel if another stream is free |

The acceptance and screen comparison is `e4zM73`: a screenshot per screen beside the mockup, and
Ben's sign-off.

## Risks and fallbacks

- **32 KB save RAM.** The target lists it, but save banking across 8 KB banks must be exercised on
  the ROM. Fallback: 12 patterns with 3 songs, or 10 with 4, in 8 KB.
- **Song tab tiles.** 32 px heroes may not fit with the pickers; fallback 16 px, or drop the
  redundant large creature names.
- **Font license.** OFL permits use and modification; keep the license text with the glyphs and
  rename if a Reserved Font Name applies to a modified TTF.
- **Dense songs.** Note-start ticks are already close to the frame on the ROM. The drawing budget
  should keep them under it; if a tick still overruns, the frame-counting clock (tick-cost note,
  option B) is the fallback, but it changes what a late tick means musically, so it waits for
  measurement.

## Out of scope

- A song-order/chain editor (the waltz's `ORDER`) beyond playing 1..16 in sequence.
- More than 16 patterns.
- Game Boy Color and color art.
- The compiler work for per-pose part shifts, which is `oKMkVI`.
