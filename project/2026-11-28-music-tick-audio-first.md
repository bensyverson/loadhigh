# The music app's tick, audio first (leaf aa7qmm)

> **Correction (2026-11-30, leaf `RI4cLy`):** a 32 × 32 sprite is 8 objects (4 columns of 8 × 16), not 16 as this note says.

Base `87b3b163`, 2026-11-28. The playtest note is
[2026-11-28-music-app-playtest-2.md](2026-11-28-music-app-playtest-2.md) ▸ 1; this is what the
first leaf built, what it measured, and the one cost it did not reach.

## What changed

- **One drawing budget.** `draw.ldh`'s `draw_budget()` is the cells a tick may write, shared with
  `screens.ldh` (`advance` and the cursor loops spend it). Paused: 16. Playing: `CALM_WRITES`
  (5, 5, 4, 3, 2 by how many tracks sound). A tick that starts notes and has a singer: 0 — nothing
  is drawn or refreshed. The burst path no longer raises the rate: a touch spends the same budget
  and takes longer.
- **The 2 px playhead.** A DARK bar across the top two pixels of the sequence's first row (band
  view y = 2, creature view y = 4), one tile a step: a move writes the new step's cell and clears
  the old, two cells instead of 32 and 14. `PBAND`/`PCREATURE` are the bar over the step's own
  background (plain, beat, tonic). The old vertical tint and its `bg 2` (lit) tiles are gone: the
  six bar tiles replace seven lit band tiles, so the scene stays at 230 of its 230 background
  tiles. `scripts/music_ui.py ▸ barred`, `test_music_ui.py`.
- **Only real changes draw.** `turned` (the pattern heard changed), `edited` (a mask of rows an
  edit proc changed) and `restyled` (the banner or header changed) replace the old "any key went
  down" and "any playhead move with A or B held" triggers. A plain press marks nothing; B over an
  empty step marks nothing. `sign()` runs only for `turned`/`shown`/`restyled`/the picked row,
  never on a note-start tick and no longer in the idle heal.
- **B clears without a rescan.** In the creature view `take_out` reads the note under the playhead
  (`nt`, the drawn note) first, so a step with none returns at once; when it clears, it ends the
  note in place (one `cover`, not `clear`'s second) and redraws only the steps the note covered
  (`cells`/`mark`), rather than a refresh scan from step 0.
- **A turn is cheaper and spread.** `turn_to` unrolls its four tracks (a computed `Track` is
  ~1,000 M), and the re-dress is one row a tick (the turn's own tick dresses none; a new song
  dresses all at once).
- **The scene change leaves the picture alone.** While `loading` or a `goto` is fading
  (`leaving`), the actors do not animate and the scenes do not paint; the music keeps running.
  The slow `heal` sweep is paused-only (its row draw and note refresh were the lag on a playing
  tick).
- **Refresh chunks.** While playing, a burst refresh scans two notes a tick (one `refresh_start`
  a tick, then `refresh_run(2)`); paused it is whole.

## Measurements

`scripts/music_song.py` composes the default song; `ldh build` then gbcli. A lag frame is one in
which the CPU never halted with the LCD on (`--frame-budget`). The 8-note song is a note every two
steps in every row (`python3 -I scripts/music_song.py DIR 2 2 2 2`); the sparse one is the
playtest's 4/8/4/2.

Reproduce (from the repo root; the ROM folder needs a `.gbcli/`):

```
python3 -I scripts/music_song.py target/turn-song 2 2 2 2
target/debug/ldh build target/turn-song --out music.gb      # writes ./music.gb; move it beside the game
gbcli run music.gb --dir target/turn-song --session s --frames 120 --json
gbcli run --dir target/turn-song --session s --frames 300 --keys 'RIGHT@0 -RIGHT@3' --frame-budget --json
gbcli run --dir target/turn-song --session s2 --frames 300 --keys 'A@0 -A@2 B@60 -B@100' --frame-budget --json
gbcli run --dir target/turn-song --session s3 --frames 300 --keys 'SELECT@0 -SELECT@3' --frame-budget --json
```

Lag frames of the 300 measured frames:

| scenario, 8-note song | before `87b3b163` | after |
|---|---|---|
| RIGHT to turn a pattern | 11 | 0 |
| B held 40 frames in the creature view | 17 | 0 |
| SELECT into the Chooser | 19 | 3 |

The playtest's sparse song read 6 of the next 11, 16 of 80 and 18 of 80; the after figures are the
same or better (the scene change on the sparse song is 2, the map draw below).

`music_ticks_rom.rs` holds the turn and the B hold to zero lag and a tick a frame; both are green
(`prerelease_an_eight_note_song_turns_a_pattern_without_a_lag_frame`,
`..._holds_b_without_a_lag_frame`). The scene test
(`prerelease_an_eight_note_song_changes_scene_without_a_lag_frame`) is red at 3 frames and stays
ignored. The app's own tests are 61 now; `M58`/`M59` check the bar in both views, `M60` that a turn
to an untouched source refreshes nothing, `M61` that a plain press and B over an empty step mark
nothing.

## What the scene change still costs

Profiled with `gbcli run --profile` on the frames after SELECT (one frame, the scene start's):

| routine | M-cycles |
|---|---|
| `SeamTick` | 12,410 |
| `SeamRow` ×18 | 10,008 |
| the new scene's `run()` | 3,247 |
| `ObjActor` (16 objects × 4 actors) | 2,706 |

`SeamDraw` (crates/ldh-gb/src/seamless.rs) queues the whole 20 × 18 map in the tick after a
seamless start, one `SeamRow` a row, in one queue group so the map never tears. That 10k plus the
music, the scene's tick and the sprites is over the 17,556 M frame whatever the song is (the sparse
song still leaves 2 frames). It is not the app's drawing: the paints return as the budget says and
the actors and paints are skipped while loading. The fix is the seamless map draw's cost or its
pacing (a row length known at codegen can copy without `SeamRow`'s byte loop, and `QAppendEntry`
is ~375 M an entry; or the draw could be paced across the loading ticks, which the group's tear
rules would then have to allow). Filed as a leaf from aa7qmm.

> **Corrected 2026-11-28 (leaf `pKMXeT`):** only one of the three lag frames is the map draw.
> The map draw is now 12,410 → 8,774 M and its tick fits (63,984 T of 70,228, 6,240 T idle);
> the scene change still lags 2 frames on the 8-note song (1 on the sparse one), and those are
> note-start ticks (14,761 M) that the new scene's tileset stream (~3,700 M) pushes over.
> [The seam draw note](2026-11-28-seam-draw.md) has the measurements and the options.


## What next session should know

- The turn's tick is a bar's first tick, so it is also a note-start tick: the 8-note song starts
  four notes there. The app's contribution was shaved to fit (sign off the tick, the track
  unroll, no re-dress on the turn); the note-start kernel is unchanged.
- The scene change moves to the next leaf with the seamless map draw.
