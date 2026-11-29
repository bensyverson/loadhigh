# The music app's transitions, the part stream, and the roster (2026-11-28)

Ben played the rebuild after `aa7qmm`/`pKMXeT` and reported two remaining slowdowns: changing a
band member in a row, and dismissing the Song settings (Options) back to the Song view. He asked
whether the candidate rows' background updates were the cost, and proposed evening the families
at five each with Breadcat as a drummer. This note records what was measured, the decisions, and
the leaves that carry them.

## What a transition costs

Reproduce (main `4706ae0e`; `LDH_GBCLI` unset here and gbcli on PATH):

```
python3 -I scripts/music_song.py target/bandchange 2 2 2 2
target/debug/ldh build target/bandchange --out target/bandchange/music.gb
mkdir -p target/bandchange/.gbcli
gbcli run music.gb --frames 200 --session m --keys 'SELECT@20 -SELECT@23' --dir target/bandchange
gbcli run --frames 300 --session m --frame-budget --dir target/bandchange          # Chooser at rest: 0 lag
```

`gbcli --frame-budget` counts a **lag frame** as a frame whose CPU never halted with the LCD on.
The app's own budget (`draw.ldh ▸ draw_budget`) is 0 on a note-start tick, 2 to 5 cells while
playing, 16 paused.

| scenario | lag frames | reading |
|---|---|---|
| Chooser at rest, 300 frames | 0 | the floor is sound |
| four RIGHT presses changing a row's creature, 300 frames | 38 | each press streams the portrait's part |
| the same with the row repaint unmarked (`dirty` left alone) | 37 | the background rows are not the cost |
| the same with `draw_budget` forced to 0 for 12 ticks after a change | 36 | the app's drawing is not the cost |
| the same without `wear(r)` (no part change) | 15 | the rest is the new instrument's own tick |
| Options to Stage with B, 300 frames | 13 | the entry's streams |

The profile of a RIGHT press (`gbcli run --frames 30 --keys 'RIGHT@5 -RIGHT@8' --profile --top 30`)
shows 40 `PartsSrc`/`PartsTile` calls for a pulse `who` change: 40 tiles, each about 1,358 T of
`PartsTile` plus 1,408 T of `PartsSrc`, 1,006 T of `PartsSlotOf`, and ~2,000 T of descriptor
reads. `PartsStep` takes the room the tick's writes leave, uncapped (up to 8 tiles a tick), so a
stream tick adds ~12,000 M to a music tick whose worst is already 16,400 of the 17,556 M frame
(`python3 -I scripts/rom_ticks.py ticks target/bandchange/music.gb --frames 600 --from 500`:
mean 11,132, worst 16,400).

The Options→Stage entry is worse: Options holds no sprites, so `PartsSeamless` streams **every
slot** of the four sprites — 128 `PartsTile` calls in a 400-frame run — and the queue's backlog
starves that stream for up to 300 ticks. Its lag spreads through the entry (13 frames, bursts
every ~16), which is why a short measurement window under-counts it.

## Decisions

1. **The portraits stay live sprites.** The 16×16 candidate rows are already background tiles
   (60 chooser tiles plus the `MARK` line), and the rows' updates cost ~1k a cell at the playing
   budget; they are not the slowdown. The portraits are what streams.
2. **The families go 5/5/5/5, with Breadcat a drummer** (Ben, 2026-11-28). Breadcat moves from
   pulse to noise, appended after Squirrel so the noise indices 0–3 keep their meaning; it gets a
   three-drum kit and the noise family's hiss/buzz hats. This also gives the chooser's drums row
   a fifth candidate. Six drums per drummer stays leaf `JRFIV2`; Breadcat takes three for now.
3. **The fix is the stream, not the app** (leaf `rilP2r`): the sprite part stream, including the
   seamless entry's slot load, must fit the frame's remaining cycles, on note-start ticks above
   all. Ben ruled on 2026-11-29 that a new queue entry kind carrying ROM art, copied by the
   VBlank drain, is the fix: a cap or an app-side deferral loses the portrait's speed, and the
   tick should pay the append, not the lookup. Both executors must shape and land the same
   entries, since `sprite_parts_stream.rs` compares them screen for screen.

## The regression tests

Two pre-release ROM tests in `crates/ldh/tests/it/music_ticks_rom.rs` (commit `eaf39209`), both red
on `4706ae0e`:

- `prerelease_timing_every_screen_transition_keeps_a_heavy_song_in_time` drives every distinct exit
  on the eight-note song (Stage>Chooser, Chooser>Flair, Flair>Options, Options>Stage, and back with
  A) in one run, one 300-frame window per press, and names the transitions that lost a frame. On
  `70accf97` it reads Chooser>Flair 1, Flair>Options 1, Options>Stage 12, Chooser>Stage 8; the
  entries that lost frames are the ones whose new scene holds sprites the old scene did not.
- `prerelease_timing_a_band_member_change_in_a_row_keeps_time` presses RIGHT on each row and LEFT
  back over 800 frames.

Run either with:

```
LDH_GBCLI=/opt/homebrew/bin/gbcli cargo test -p ldh --test it music_ticks_rom::prerelease_timing_ -- --ignored --nocapture
```

The roster move (leaf `FBe6ZI`) and the map diagnostics of leaf `fZS6vu` are the other work in
flight from this session; the six-drum editor is `JRFIV2`, the tabbed screens `zf5I2a`.
