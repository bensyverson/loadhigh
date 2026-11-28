# report-tooling.md — tooling and assets

Game: `game.ldh` in this folder. Art is three `.pixels` text files, all
converted by `gbcli` during `ldh build` / `ldh test --on both`; there are
no PNGs in `assets/` or anywhere else that the build reads.

## Art: `.pixels` text, checked with gbcli

I wrote the art by hand in the format `ldh help pixels` documents and
`gbcli help pixels` specifies. `gbcli` validated each file and reported
the frame/tile count:

```
gbcli pixels art/hero.pixels
pixels path=art/hero.pixels form=text size=64x16 colors=3 clear=1 tiles=12

gbcli pixels art/slime.pixels
pixels path=art/slime.pixels form=text size=16x8 colors=2 clear=1 tiles=2

gbcli pixels art/world.pixels
pixels path=art/world.pixels form=text size=96x8 colors=4 clear=0 tiles=12
```

What the files hold:

| file | size | contents |
| --- | --- | --- |
| `art/hero.pixels` | 64×16 | 4 frames of 16×16: `stand`, `walk1`, `walk2`, `jump` |
| `art/slime.pixels` | 16×8 | 2 frames of 8×8: `walk1`, `walk2` |
| `art/world.pixels` | 96×8 | 12 tiles of 8×8: `sky`, `grass`, `dirt`, `brick`, `coin`, `spike`, `flag`, `pole`, `cloud_l`, `cloud_m`, `cloud_r`, `coin2` |

The games' declarations name the frames/kinds in the same left-to-right
order as the sheet, and `ldh check` reports `D-ASSET-FRAME-COUNT` /
`D-ASSET-SIZE` if they disagree. I had no asset errors.

The sprite legend uses `clear` plus three DMG grays (`#aaaaaa`,
`#555555`, `#000000`) as `ldh help pixels` instructs: a sprite cannot show
shade 0, so the hero and slime are painted in three inks and transparent.
The background tiles use all four shades (`#ffffff` as well).

I checked the art two ways:

- `gbcli pixels FILE --preview out.png` writes a 4× PNG with an 8×8 grid.
- `gbcli pixels FILE` prints `frames`/`tiles` and fails loudly with a
  line and column on a bad block.

The previews are small in a report, so I enlarged them (and the game
shots) with macOS `sips -z HEIGHT WIDTH`. That is not part of the game;
`gbcli pixels --preview` already scales art, but nothing scales a
`ldh run --shot` screenshot. A `--shot-scale` on `ldh run` would remove
the need for `sips` entirely.

## Shots: interpreter and ROM

I checked the game's look with `ldh run --shot` (interpreter) and with
`ldh run --on rom --shot` (the built ROM). Both write 160×144 PNGs of the
four shades; the ROM run also prints a fingerpint:

```
ran 180 logic ticks on the ROM
shot screenshot-rom.png: 160x144, pixels ecfa67224ebe656b
```

The interpreter and ROM shots of the same input looked identical. The
files kept are:

- `screenshot-title.png` — title screen (`ldh run --logic-ticks 20`)
- `screenshot-play.png` — mid-level, interpreter
- `screenshot-rom.png` — the same input on the ROM
- `screenshot-goal.png` — the hero at the flag, from a real playthrough
- `screenshot-win.png` — the real win screen, from the same playthrough
- `screenshot-gameover.png` — reached with `ldh run --scene GameOver`

`tools/keys-play.txt` is a winning playthrough from power-on: it presses
Start, holds Right and hops, and reaches `Win` with 21 coins and 2 lives.
The play, goal and win shots all come from that one run, so they show
the real game rather than a state I poked in. (I had earlier staged a
goal shot by editing the spawn, because `ldh run` cannot start at a
position and tests can `set` state but cannot write a PNG; that staged
shot was replaced by the real one.)

## Scripts I wrote and why

### `tools/make_level.py`

The level is 96 columns × 18 rows of a legend. Rows must be exactly 96
characters, and the map literal is just text: if one row is 95 or 97
characters, the map is wrong or the game fails in a confusing way.

I wrote a small Python script that builds the grid from a compact
description (ground rows, three pits, brick shelves, coins, spikes,
stairs, the flag) and prints the 18 rows:

```
python3 tools/make_level.py
10 ............................................................................................F...
11 ..........o.o.o.........o.o........o.o.o...............o.o.o...........................B....P...
...
```

Why the tools could not do it: `ldh` has no level editor and no
row-width check for a map literal; `ldh check` only reports the map as a
whole. I pasted the rows into `game.ldh` and validated them with a
separate one-liner (`all(len(row) == 96)`). The script is a design aid,
not part of the build and not called at runtime. It also makes it easy
to move a coin or a spike and regenerate.

### `tools/keys-play.txt`

A long key script for `ldh run` / `ldh measure`, in the `--keys-file`
format that `ldh measure --help` recommends for long scripts:

```
# A winning playthrough from power-on: press Start, hold right, hop.
START@5 -START@6
RIGHT@8
A@18 -A@38
A@40 -A@60
...
```

It is a real winning run: `ldh run --keys-file tools/keys-play.txt
--logic-ticks 800` ends in `Win` with 21 coins and 2 lives. I used it
for the playthrough screenshots and the cycle measurement. The `#`
comment line at the top is accepted by the keys parser (unlike `#` in a
`.ldh` file).

### Ad-hoc helpers (not kept)

- A Python snippet to splice the generated map rows into `game.ldh`
  between the triple quotes. It is the same data `tools/make_level.py`
  prints; I kept the generator because that is the source of truth.
- A loop of `/usr/bin/sips` calls to enlarge shots/previews for reading.
- A tiny temporary game in a hidden folder to test whether a
  legend-spawned actor and a script-spawned actor behave differently
  when moved (they do; see `report-language.md`). The folder was deleted.

## Build artifacts

`ldh build` wrote:

- `build/platformer.gb` — the ROM (32,768 bytes, MBC5 header, two banks used)
- `build/platformer.sym`
- `build/platformer.layout.json` — the traced-field map
- `build/platformer.map` — gbcli's linker map
- `build/.gitignore` containing `*` (written by `ldh build`)

`gbcli` was found on `PATH` (0.2.0) and needed no configuration.
`LDH_GBCLI` was not used. `ldh test --on both` and `ldh build` both used
it automatically.

## Performance work that the tooling enabled

`ldh measure` found the game was over the 17,556 M-cycle frame on 287 of
388 Play ticks. The routine breakdown named the causes; the fixes were
in the game, not the tools:

1. The map was `cell 8 edits 64`; changing it to `cell 8 ram` (the map
   is 96×18 = 1,728 bytes, which fits WRAM) dropped the worst Play tick
   from 25,575 (145.7%, with 287 of 388 ticks over the frame) to 16,509
   (94.0%).
2. The slimes each did two `platformer.solid_at` map reads a tick; with
   fixed patrol bounds (`lo`/`hi` fields) they do none. The final game
   (five slimes, 620 Play ticks in a winning run) has a worst tick of
   14,315 (81.5%), with no tick over the frame.

The RAM map reloads at each Play start, so a new game gets its coins
back (test T12); a death inside Play keeps collected coins (the ram map
is not reloaded). This is what I wanted, but the reload behaviour of a
`ram` map across scene starts is not stated in `ldh help drawing`; I
confirmed it with a test.

## No audio check

`ldh` and `gbcli` have no way I found to listen to a ROM's sound or to
assert it. I added two `sfx` effects (`coin`, `stomp`) and `play` calls;
they build and run on the interpreter and ROM, but I could not verify
them by ear. If audio matters, a `gbcli` render-to-WAV flag or an
`ldh test` assertion on the sound registers would be needed.
