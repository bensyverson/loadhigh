# Report: tooling and assets

Date: 2026-11-27. Game: `The Lantern` in this folder.

## What I made

All art is text, in `.pixels` files:

- `art/world.pixels` — 24 tiles in one 8-pixel-high row, 192×8. Kinds: floor, wall,
  beam, window, pillow, bed, door, stove, rug, night, grass, grass2, path, tree,
  trunk, stone, stone2, gate, hill, moon, tuft, lantern, altar, trail. The DMG
  shades are `#ffffff`, `#aaaaaa`, `#555555`, `#000000`.
- `art/person.pixels` — one 8×8 sprite with two frames, standing and sitting: 16×8,
  with `.` as clear. Used by `Woman` (sit) in the clearing and `Keeper` (stand) at the
  gate.

The game declares them with:

```
tiles world from "art/world.pixels" (floor, wall, beam, ...)
sprite person 8x8 from "art/person.pixels" (stand, sit)
```

`gbcli pixels` validated both before every build:

```
pixels path=art/world.pixels form=text size=192x8 colors=4 clear=0 tiles=24
pixels path=art/person.pixels form=text size=16x8 colors=2 clear=1 tiles=2
```

A frame/tile is just an 8×8 cell; no PNG and no image editor were used.

## Shots I looked at

`ldh run` with `--shot` wrote these, and I viewed every one:

- `shots/01-title.png` — the hill, moon, trail, altar, and the title/PRESS START
  text in the white message box.
- `shots/02-cabin.png` — dark plank wall, window, bed with white pillows, door,
  stove and rug on the light floor.
- `shots/03-clearing.png` — night sky, moon, black tree edges, grass, a light path,
  and the old woman sprite on the left.
- `shots/04-gate.png` — stone wall, black portcullis, grass and path, keeper sprite.
- `shots/05-hilltop.png` — pale hill, diagonal dark trail, moon, stone altar.
- `shots/06-clearing-dialog.png` — the dialog box with `Carry the light?` and
  `▶ YES   NO`.
- `shots/07-gate-dialog.png` — `Why the hill?` with `▶ LIGHT IT   LOOK`.
- `shots/07-gate-dialog-clipped.png` — the before-fix frame with the long choice
  labels, showing the second label clipped to `TO LO` at the right edge.
- `shots/08-hilltop-ending.png` — `THE END` after setting the lantern down.
- `shots/09-playthrough.png` — the state after a 1,120-tick key-file playthrough
  (scene Hilltop, `answer=1`, `lit=1`, `place=4`).
- `shots/10-rom-title.png` — the same title frame from the built ROM, with the
  fingerprint `bcac4a806c4a65c2`.

The title `--on rom --shot` was a direct check that the ROM path and the interpreter
agree on the first picture. The six tests also passed `--on both`, including the
`power_cycle` save test, so I did not find interpreter/ROM divergence.

## What the tools did well

- `ldh run --shot` is the right feedback loop: about a second per frame, real
  four-shade PNG, no manual screenshot pipeline.
- `gbcli pixels FILE` catches malformed pixel text with a line and column. I never
  had a silent bad asset.
- `gbcli pixels shot.png --preview big.png` at 4× was the fastest way to inspect my
  tiles. `gbcli pixels shot.png --text shot.pixels` was even better for debugging:
  it printed the exact shades of each 8-pixel row, which is how I found that the
  first hill design read as one pale monument and which tiles were actually where.
  (The 18-column box width came from looking at a shot and from a failing `shown`
  test, not from the text dump.)
- `gbcli pixels` has no drawing primitives by design ("There are no shapes,
  transforms or partial alpha: a script that needs them writes the file"). That is
  a reasonable boundary; it is also why I used a script for the art edits below.

## Scripts I wrote, and why

1. **A Python script to rewrite map blocks and assert row widths.** I had to change
   several 20×18 maps repeatedly. `ldh check` reports a malformed map, but not where
   I meant the change, and counting 20 characters by hand across 18 rows is exactly
   where mistakes come from. The script replaced the block and asserted every row
   was 20 characters. This is an editor aid, not a missing toolchain feature —
   `ldh fmt` does not reformat map text, and there is no map editor.
2. **A Python script to list say/dialog strings longer than 18 characters.** The
   usable box width is not documented (see `report-cli.md`), and wrapping only shows
   up when `shown()` fails in a test or when I look at a shot. I used this as a
   substitute for a "sentence will wrap" check. `ldh help text` lists
   `L-WORD-WIDER-THAN-BOX`, so I expected `ldh check`/`ldh lint` to say something
   about a 19-character sentence; `ldh check` accepted it and the shot showed it
   wrapped.
3. **A Python script to generate a 34-token key file** for `ldh run --keys-file`:
   `START@5` then an A press every 30 ticks. `--keys-file` already exists, so this
   was convenience (typing 34 `A@n -A@n+1` pairs by hand is dull), not a tool gap.
   The run ended in Hilltop with the expected `answer=1`, `lit=1`, `place=4`.
4. **A Python script to rewrite individual tile blocks in `art/world.pixels`.** When
   I changed the hill and altar art, I kept the 8×8 blocks aligned programmatically.
   The next `gbcli pixels art/world.pixels` check validated the result. This is the
   sanctioned way to make a pixel file without an editor.

I removed my temporary `_scratch/` experiments and the `lantern.ldh.bak` backup after
splitting tests into `tests.ldh`; they are not part of the deliverable.

## Tooling papercuts

### 1. `gbcli pixels` reports distinct tiles, not declared cells

After I temporarily made two tiles identical, a 23-block tile sheet printed
`tiles=22`; after the final art it printed `tiles=24` for 24 cells. The ldh
declaration names cells by position, so the count is not the number of kinds the
game declares. That is easy to misread. Expected the line to say something like
`cells=23 tiles=22`, or to report both.

### 2. Tile-sheet order is not stated in `ldh help pixels`

`ldh help pixels` says a sprite sheet is frames side by side, named in declaration
order, but it does not say the same for `tiles NAME from "…" (a, b, c)`. I assumed
left-to-right cells and confirmed it visually (the window, bed and gate landed where
I expected). Expected one sentence: tile names map to the image's 8×8 cells left to
right, top to bottom.

### 3. The `.map` output is a surprise

`ldh build . --out build/lantern.gb` also wrote `build/lantern.map` (41 KB). It is
useful, but `ldh build --help` doesn't mention it. Expected the help to list it.

### 4. `gbcli pixels --preview` wants a filename, not a folder

The flag is documented as `--preview big.png`; when pointing it at a temp folder I
had to name the file. That is consistent with the help; no real problem.

### 5. Shot paths and the build folder

`ldh run --shot` writes the PNG relative to the current working directory (or the
path given). I used `shots/...` and a temp folder for debugging. No issue.

## Environment

`gbcli doctor` was all `ok`: `rgbasm`, `rgblink`, `rgbfix` 1.0.4, built-in boot ROMs,
and the folder writable. `ldh build` worked on the first try; no install or network
step was needed. `ldh budget` reported 18,110 of 4,194,304 ROM bytes in 2 of 256
banks, 24 background tiles per scene, and 1,546 of 8,192 bytes of WRAM.
