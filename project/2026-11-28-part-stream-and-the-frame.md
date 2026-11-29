# The part stream, the app's drawing, and the frame (leaf `rilP2r`)

Main `99a3b85e`, 2026-11-28. The music app's row change and its transitions still lose frames
after the seamless tileset stream was capped at four (`4706ae0e`). This note records what the
remaining cost is, why no static cap on the parted sprites' stream makes the two new ROM tests
green at today's per-tile cost, and the design choice the fix needs. No product code changed
here.

## What the stream costs

`gbcli run --profile` of a RIGHT press in the Chooser (`scripts/music_song.py target/rilP2r/app 2 2 2 2`,
`target/debug/ldh build`, `gbcli run --frames 30 --keys 'RIGHT@0 -RIGHT@3' --profile --top 80`):

| routine | M-cycles |
|---|---|
| `PartsTile`, inclusive, per tile | 1,317 |
| — `PartsSrc` (the look's mixed-radix entry) | 541 |
| — `PartsSlotOf` (the slot's row scan) | 283 |
| — `PartsDest` | 81 |
| — `PartsTile`'s own code | 339 |
| — `QAppendEntry` (16 bytes) | 73 |
| `PartsStep`'s scan and room, per busy tick | 1,005 to 1,265 |

`PartsStep` takes the drain's room uncapped, so a tick queues up to 8 tiles: the press's six
streaming ticks measured 22,593, 25,491, 25,973, 25,128, 25,614 and 23,176 M, where the same
ticks without the stream are 12,600 to 16,400. The scan alone is 1,265 M, mostly descriptor
calls: 49 `PartsDescAt` calls a tick over four sprites' parts before the first tile.

## What the frame has left

`gbcli run --frame-budget` on the app with `PartsStep` patched to `ret` (a scratch copy, not
committed) over the row test's 450 frames, no lag frame: the music app's own tick peaks at
**16,590 M of the 17,556 M frame**, so a note-start tick has **966 M** free. The free ticks
where the app draws its calm 2 to 5 cells reach about 14,200 to 15,600 M, leaving 1,950 to
3,350. One tick is worse than either figure suggests: frame 212 measures 14,208 with no
stream and 18,240 with the gated one-tile stream, so that tick's step cost about 4,000 M, not
the 2,582 of the profile's mix. The shoulder is smaller than one `PartsTile` at today's
1,317 M plus the 1,265-M scan.

That is why a cap alone cannot work: a cap of 1 left **158** lag frames in the 800-frame row
test (more ticks stream, each at about 2,300 to 4,000 M over the base), and the cap of 4 that
the tileset stream uses is about 6,000 M a tick. The scan must come down too, and the tile's
lookup must be much cheaper.

## Two separations that matter

1. **A tick that writes the sound image leaves no room.** The sequencer's note-start tick is
   the 16,590-M peak, and the app draws nothing on it (its `draw_budget` is 0 on
   `clock.fresh`). Gate the part stream on the tick's sound work — any of `std.sound`'s
   `pending` bytes or `fresh` nonzero before `SoundPublish` clears them — and the peak ticks
   stream nothing. In a scratch build (the gate plus a one-tile cap, the app's sound addresses
   at `$CAA3`–`$CAA7` hardcoded) the 450-frame row test fell from 36 lag frames to **8**, all
   in the free ticks at 212, 573 and 600–617; the transition sweep read 0 (Stage>Chooser), 1
   (Chooser>Flair), 1 (Flair>Options), 22 (Options>Stage), 0 (Stage>Chooser), 9 (Chooser>Stage).
   The 22 at Options>Stage is the cap: the 128-tile seamless slot load now takes 128+ ticks
   and runs into the app's drawing; at four tiles a tick it took 12.

2. **The app's drawing and the stream both spend the same slack.** With the same gated,
   one-tile stream and `draw_budget` forced to return 0, the 800-frame row test has **0** lag
   frames and a 16,598-M peak. The brief's "an app variant with `draw_budget` returning 0 still
   lost 36 frames" was measured on main's uncapped stream; with the stream paced, the app's
   own drawing is the whole of the remaining 8 frames. Neither side is "the cause" alone: the
   app spends what the sequencer leaves (playtest decision 1), and the kernel's stream is
   invisible to that budget.

(A 35,255-M "tick" in one dump was two lag ticks chained through a frame with no idle time,
17,557 and 17,558 M; no single tick cost 35,000.)

## Options, and what each needs

- **A cheaper part tile.** Cache the descriptor's words (`PD_INDEX`, `PD_UNITS`, `PD_WORD`,
  `PD_TILE`, `PD_VARIANTS`, `PD_WIDE`, `PD_PARTS`, `PD_TILES`) in `wPartsTmp` once per sprite
  pass and resolve a slot's unit once for its two tiles, not per tile. The profile puts the
  copied bytes at 73 M; the rest is lookup. That is a pure optimization: the interpreter does
  not model the ROM's per-tile cost, so the tiles queued and their order stay the same. At
  about 500 M a tile one fits a note-start tick's 966 M; at 700 M it needs the gate.
- **A `parts_limit` in the profile**, beside `stream_limit`, applied by both executors in
  `change.rs` and `PartsStep`. A new constant and a change to how many tiles a tick queues is
  a 04 §7 change (a design ruling, as the seamless cap was), and it makes a change and a
  seamless entry take longer: 40 tiles at 1 is 40 ticks, and the 128-tile entry is 128.
- **The app's drawing reserves the stream.** While a portrait's sprite is `pending` (readable
  as `lead.pending`), `draw_budget` returns a cell or two fewer; then a cap of 2 to 4 fits and
  a load stays 30 to 60 ticks. This is the app leaf's, not this one's, but it is the smallest
  change that keeps the loads short.
- **A queue entry that references ROM art**, which the VBlank drain copies, as the seam draw's
  rows already bypass `wTextBuf`. A part unit is 32 contiguous ROM bytes into 32 contiguous
  VRAM bytes, so the tick would append one entry of about 150 M and the drain would copy it in
  the VBlank window's unused budget. That is a 06 queue change (a new entry kind in the ring,
  in the interpreter's shaping and the oracle's compare) and the only option that both keeps
  the loads fast and spends nothing on a note-start tick.

**Recommended:** the cheaper tile first, since it is a pure optimization; then, if it lands
near 700 M rather than 500, a sound-tick gate; and the profile's `parts_limit` together with
the app's `pending` reservation as one ruling, since either alone leaves a side spending the
other's room. The cap is the part Ben should rule; the gate and the cheap tile are what a
probe should be built from.

> **Ruled 2026-11-29 (Ben):** the ROM-reference queue entry is the fix. No cap, no gate, no
> app-side deferral: the part stream's entry names the store's ROM bytes and the VBlank drain
> copies them, so the tick pays the append and not the lookup or the copy. The cap/gate and
> the app reservation below stay as the fallbacks if the drain's budget cannot carry a
> 32-byte unit cheaply. Leaf `rilP2r` carries the work.

> **Ruled again 2026-11-29 (Ben), after the entry was built:** the premise above was wrong — the
> entry alone is not the fix. Measured with `PartsStep` patched to `ret`, the app's own press
> tick is 17,325 M of the 17,556 M frame, so a note-start tick has 231 M and no per-tick part
> work fits it; the entry took the row test from 40 to 33 lag frames and left both sweeps red
> ([the finding](2026-11-29-part-unit-entry.md)). The entry stays and the app's ROM0 is freed
> for it (leaf `YcHEEW`), and the gate and cap come back **parts-only** — a sound-tick gate on
> the part stream and a small unit limit, leaving the seamless tileset stream at its four a
> tick, so the 22-frame Options>Stage regression the scratch build measured does not return.
> The app-side reservation is not the first move: the 231 M is measured with `draw_budget`
> already returning 0, so the tick that lags has nothing left to yield. The transition sweep's
> 9 and 12 are the app's own scene draws and the seamless load, which is app work (its
> `draw_budget` yielding during a seamless entry), not a kernel option.

## Reproduce

```
python3 -I scripts/music_song.py target/rilP2r/app 2 2 2 2
target/debug/ldh build target/rilP2r/app --out target/rilP2r/run/music.gb
cd target/rilP2r/run && mkdir .gbcli
gbcli run music.gb --frames 200 --keys 'SELECT@20 -SELECT@23' --json
gbcli run --frames 450 --frame-budget --json --keys 'RIGHT@10 -RIGHT@13 DOWN@40 -DOWN@43 \
  RIGHT@70 -RIGHT@73 DOWN@100 -DOWN@103 RIGHT@130 -RIGHT@133 DOWN@160 -DOWN@163 \
  RIGHT@190 -RIGHT@193 UP@220 -UP@223 LEFT@250 -LEFT@253 UP@280 -UP@283 \
  LEFT@310 -LEFT@313 UP@340 -UP@343 LEFT@370 -LEFT@373'
```

Widened to 800 frames, the row test loses 8 frames under the scratch gate and cap; on main it
loses 36 to 37. The two pre-release tests are `music_ticks_rom::prerelease_timing_`; the sweep
uses 300-frame windows from `70accf97`.
