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
