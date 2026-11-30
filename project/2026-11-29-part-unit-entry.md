# The part stream's ROM-reference entry, and the two walls behind it (leaf `rilP2r`)

Main `52b33f28`, 2026-11-29. Ben ruled the part stream's fix: a new queue entry
kind that references ROM art, copied by the VBlank drain (job `rilP2r`, note of
2026-11-29). It is implemented on both executors and the oracle agrees
(`cargo test -p ldh-oracle --test it -- parts rv168_probes:: seamless:: --include-ignored`,
23 passed). It does not make the two pre-release sweeps green, and it makes the
music app's ROM0 plan estimate overflow. Both are decisions above this leaf.

## What was built

A part's stream is queued a **unit** — a slot's whole 8x16 unit, 32 contiguous
bytes of the store — in one 8-byte record, `dw UnitCheck; db charge, bank;
dw dest, src` (`REC_UNIT`), charged 32 + E = 37; the room a tick takes is
floor((B - w) / 37) units. The VBlank drain copies the 32 bytes from the store's
bank into video memory and puts back the bank it found (a second exception to
06's bank-switch protocol, Revision 1948). The interpreter places the same
record through `QueueRing` and marks a slot's two tiles landed when the stream
takes them. Design: 04 Revision 1946, 06 Revisions 1947 and 1948.

Measured on the 8-note song (`scripts/music_song.py target/rilP2r-q/app 2 2 2 2`),
`gbcli run --frame-budget`, the row test's 800 frames: **40 lag frames before,
33 after**. The transition sweep is unchanged: Stage>Chooser 0, Chooser>Flair 1,
Flair>Options 1, Options>Stage 12, Stage>Chooser 0, Chooser>Stage 8.

## Wall 1: the copy was not the cost; the resolution is

`--profile` of the press tick: `PartsStep` 6,103 M inclusive. The handlers are
~3,323 (`PartsUnit`, with `PartsSrc` 2,200) and the scan is ~2,780
(`PartsDescAt` 1,140, `PartsDescByte` 1,394, `PartsDescWord` 1,050). The app's
own tick on that frame, with `PartsStep` patched to `ret`, is **17,325 M**: 231 M
of room. No per-tick part work fits that, and on the repaint ticks the room is
530 to 2,400 M, so even the scan alone overruns some.

The ruling's premise was that the copy was the per-tile cost. It was 73 M of
1,317; most is `PartsSrc`'s mixed-radix lookup (541) and the scan. A unit halves
the lookup per tile (one per slot instead of one per tile), which is the 40 -> 33
improvement. Spending nothing on a note-start tick needs one of:

- a tick-cost signal, i.e. the finding's gate (no part tiles in a tick that
  writes the sound image), which the brief's ruling did not grant; or
- the app's drawing reserving the stream while a portrait is `pending`, which is
  the app leaf's and which this leaf's brief forbids; or
- moving the lookup off the tick: the drain's VBlank budget cannot carry it (a
  32-byte copy at 4 units is already at the VBlank's edge: a save/restore per
  unit instead of per drain is what decided the banked oracle probe between 0
  and 12 differing pixels, so the 37 charge is honest only up to ~5 M a byte).

## Wall 2: the app no longer fits the ROM0 plan estimate

`same_bank_calls::no_placed_call_goes_through_a_trampoline_into_its_own_bank`
now fails: `RomOverflow { bank: 0, over: 52, contents: [sprite tiles (2,048),
scene picture (974), seamless draw (967), parts.asm:85:parts (957), trampolines
(1,500)] }`. The parts section grew 853 -> 957 (+104) and the drain 804 -> 819
(the bank restore); the app's slack under the plan's `ROM0_HEADROOM = 256` was
~150. **The real link fits**: with the headroom temporarily 128 the app builds
and bank 0 links with about 149 bytes free. The gate is the plan's 256-byte
headroom beyond the computed padding (`rom0_padding` 8 here), not the code.

Options, both above this leaf: free ~70 bytes of ROM0 in the app (or move its
`parts descriptors`, 135 bytes, into the stores' banks with a ROM0 index), or
revisit `ROM0_HEADROOM` (a toolchain-wide margin; lowering it moves overflow
failures from the plan to rgblink, with a worse message).

## Reproduce

```
python3 -I scripts/music_song.py target/rilP2r-q/app 2 2 2 2
target/debug/ldh build target/rilP2r-q/app --out target/rilP2r-q/run/music.gb
cd target/rilP2r-q/run && mkdir .gbcli
gbcli run music.gb --frames 200 --keys 'SELECT@20 -SELECT@23'
gbcli run --frames 800 --frame-budget --keys '<the test's row keys>'
```
The two pre-release tests are `music_ticks_rom::prerelease_timing_`; both are
red at the app's ROM0 estimate first, so no ROM exists to time.

## The figures behind the cap

> Moved here 2026-11-30 (leaf `Sioh0s`) from 04 §7 ▸ Sprite parts, Revision
> 1966: they are the music app's, measured to choose `parts_limit`, and not part
> of the language rule.

A unit's lookup and append cost about 830 M-cycles in the tick that queues it
(`PartsUnit` with `PartsSrc`, `gbcli run --profile`), on top of the scan that
finds it (about 1,000 to 2,800 M). A free tick had 1,950 to 3,350 M to spare, so
a tick with room spends about 2,000 M on the stream and one without spends
nothing.

## The stream after Revision 2000 (2026-11-30, leaf `Sioh0s`)

04 Revision 2000 lets a `.tune` tick stream, and forces a frame after four
starved ticks. The music app, measured with
`cargo test -p ldh --test it -- --ignored music_ticks_rom::`:

- Seven of the eight tests pass before and after.
- `prerelease_every_screen_transition_keeps_a_heavy_song_in_time`, red before
  (issue `3H14Tr`), lost 30 frames before (Options>Chooser 6, Chooser>Stage 8,
  Stage>Chooser 1, Chooser>Options 1, Options>Stage 14) and loses 29 after (the
  last is 13).

Two costs had to come out first, and both show how little room the app has:

- **ROM0.** As first written the change added 89 bytes, and the bank plan moved a
  script that runs every tick (script 1, 121 bytes) into a switched bank: one
  more frame lost at a scene change. About 31 bytes was the most it could take
  (measured by padding `parts.asm` with `ds`). As landed it adds 30, so ROM0 has
  260 bytes free where it had 290. **The next byte or two of runtime will move
  script 1 again.**
- **A seamless scene start.** Its tick had about 580 M to spare; asking every
  parted sprite whether it still waited cost more than that
  (`gbcli run --frame-budget`, frame 124 of the eight-note scene change).
