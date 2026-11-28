# Report: tooling and assets — MusicBox

Date: 2026-11-27
Game: `musicbox.ldh` + `song.ldh`, built to `build/musicbox.gb`

## gbcli and the ROM

`gbcli` was on `PATH`; `ldh` found it without `LDH_GBCLI`. All of these worked:

```sh
ldh build . --out build/musicbox.gb
ldh test . --on both
ldh run . --on rom --shot shot-studio.png --logic-ticks 220 --keys '...'
ldh measure . --logic-ticks 2600 --keys-file keys-stress.txt
ldh budget .
```

`ldh build` wrote `build/musicbox.gb`, `build/musicbox.sym`,
`build/musicbox.layout.json` and (as gbcli's map) `build/musicbox.map`.
`ldh budget` read it back as:

```
rom mbc5: 22,337 of 4,194,304 bytes, in 2 of 256 banks
  bank 0  8,435 of 16,384 (51.5%)
  bank 1  13,902 of 16,384 (84.9%)
wram 3,050 of 8,192 bytes (37.2%)
```

`ldh test . --on both` compiled and ran the ROM for every test; it reported
`8 tests on both: 8 pass, 0 fail, 0 diverged, 0 skipped, 0 rom-only, 0 error`.
That comparison is the most valuable tool in the kit: it caught a real
interpreter/ROM difference (below) that the interpreter alone never would.

## Art and assets

There are none. I chose a text/tile interface so the game needs no font, no
sprite, no tilemap and no `.pixels` or PNG assets. The built-in 8x8 font and
the background/fixed layers are enough for the grid, HUD and menu. `ldh
check` and `ldh run` therefore need no gbcli for the interpreter (per `ldh run
--help`, "a game with no art needs no gbcli"); gbcli is only needed for the
ROM and for `--shot`.

I did not use `sprite`, `tiles`, `map`, `canvas`, `pixels`, `font` or
`animtiles`, so I have no asset-pipeline findings beyond what the help says.
If I had wanted a note cursor sprite, `ldh help drawing` says art comes from
`assets/sprites/NAME.png`, `assets/tiles` or `assets/bg`, and `ldh help pixels`
describes `.pixels` files; the toolchain converts them. That path was never
exercised.

## Shots

`ldh run --shot` writes a 160x144 PNG of the four shades. I used it on both
machines:

```
ldh run . --logic-ticks 30 --shot shot-title.png
ldh run . --logic-ticks 40 --keys 'START@5 -START@6 SELECT@20 -SELECT@21' \
  --shot shot-menu.png --on rom
ldh run . --logic-ticks 220 --keys 'START@5 -START@6 A@12 -A@13 ... \
  START@60 -START@61' --shot shot-studio.png --on rom
```

- `shot-title.png`: "MUSIC BOX / A SHORT PIECE / NEW SONG / PRESS START".
- `shot-studio.png`: the two-bar grid with four notes, the B-bar playhead, the
  step/note readout and the help lines.
- `shot-menu.png`: the PAUSED menu with SCALE / CLEAR / BACK.

The ROM shots print a fingerprint, e.g. `pixels 41aea726e1eb2f00` for the menu
and `pixels fd07b65d6d2772c7` for the studio. I opened the PNGs with the
session's image viewer and compared them by eye; the interpreter and ROM
shots matched after the text-variable workaround described below.

The first ROM shot was the most useful diagnostic of the whole run. The
interpreter shot showed `MUSIC BOX MAJOR` and `STEP 00 NOTE A 5`; the ROM shot
showed `MUSIC BOX` with the scale name missing and `STEP 00` with the note name
missing. The `ldh test --on both` divergence pointed at
`map cell $9C0A (tile 0)` but could not say which statement wrote it. The two
shots localized it in seconds: two `text <text variable> at` draws, both fed
by a `fn` returning `text`, drew on the interpreter and not on the ROM.
Replacing them with `if scale == 0 { text "MAJOR" at ... }` branches and a
`draw_pitch` proc of static letter branches fixed the ROM. This is recorded as a
language/backend finding in `report-language.md`.

I ran the ROM shot a few ticks past the last key because `ldh run --help` warns
that a picture drawn in the last ticks may still be on its way to the screen.
The studio shot uses 220 ticks, 160 ticks after the second START.

## Measure-driven design

`ldh measure` changed the implementation three times.

1. First design: `sequencer.put`, `sequencer.clear`, `save(0)`, a preview and a
   full info redraw in the same tick. With `keys.txt`, the worst Studio tick
   was 31,310 M-cycles (178.3%), over the 17,556-cycle frame. The top-routine
   list named `saves.asm:55 saves` (8,576 cycles), `sequencer.cover` (9,645)
   and `div_u8.asm:1 byte division` (50 calls, 6,253).
2. I packed the song into one byte per cell (bit 7 on, low seven bits place+1)
   and wrote the `Part` steps directly instead of calling `put`/`clear`/
   `repitch`. This removed the `cover`/division cost from the edit path and
   halved the save record (131 bytes instead of 259). The worst edit tick fell
   to 19,766 (112.6%).
3. I deferred the preview, the save and all edit redraws to the quiet ticks
   between sequencer steps, one job per tick, and deferred the step HUD and
   playhead draws to the next quiet tick. The worst tick is now 13,091
   (74.6%) on a fully filled 128-note song, and `ldh measure` reports no
   `W-TICK-OVERRAN`. The same stress file on the earlier version produced 13
   over-frame ticks.

The final figures (2600-tick stress run, all 128 cells filled and playing):

```
scene Title:  worst tick 1,     5,635  (32.1%)
scene Menu:   worst tick 2504,  6,681  (38.1%)
scene Studio: worst tick 1215, 13,091  (74.6%), 2,495 ticks, none over
```

The 13,091-cycle tick is a step on which all four voices strike at once. The
deferred work (save, preview, redraw) lands on the quieter mid-step ticks,
where the frame has room.

`ldh measure`'s top-routine list has one presentation problem, quoted in
`report-cli.md`: an inclusive total larger than the tick and a `runtime.asm:91
start-up (0 calls)` entry. It still identified the costs, so it did its job.

## Scripts

One script: `gen-stress-keys.py`. It writes `keys-stress.txt`, the 264-event
key script used for the worst-case measurement.

Why it exists: `ldh measure` (and `ldh run --keys`) can only drive the game
through buttons; there is no `--set`/fixture form to start from a prepared
song. To measure the real worst case — every one of the 4x32 cells filled and
all four voices striking together — I had to type 128 A presses and the
cursor moves between them. Doing that by hand in a shell string is error-prone,
so the Python script emits the timed events (`A@t -A@t+1`, `RIGHT@t ...`,
`DOWN@...`) at 8-tick spacing, then a START and a SELECT to open the menu.

It is a fixture generator, not part of the game and not needed to build or
test. `keys.txt` is the hand-written "musical pass": enter, compose on four
voices, transpose, change tempo, pause, change scale, play again. Both are
read by `ldh run`, `ldh test` and `ldh measure` via `--keys-file`.

No other scripts were written. In particular, I did not write an asset
converter, a build wrapper, or a screenshot comparer: gbcli, `ldh build`,
`ldh test --on both` and `ldh run --shot` covered those needs.
