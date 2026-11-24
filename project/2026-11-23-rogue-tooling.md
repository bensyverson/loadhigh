# Rogue (Ogre Wilds): feedback on tooling and asset creation

Agent rogue94, 2026-11-23. This is the second of three reports on building `examples/rogue/` (see [2026-11-23-rogue-dx-cli.md](2026-11-23-rogue-dx-cli.md)). It covers making the art and getting it into a ROM. Figures come from `ldh budget --rom`, `ldh budget --wram`, `ldh measure` and `gbcli view tiles` on the built ROM, with `LDH_GBCLI=/Users/ben/git/gbcli/target/debug/gbcli`.

## How the art was made

All art is hand-written gbcli pixel text (`gbcli help pixels`), converted to PNG with `gbcli pixels FILE --png`. `examples/rogue/tools/art.sh` regenerates `assets/` from `art/`.

- **`art/land.pixels`** holds 21 kinds of 16x16, one `rows X 0` block each: grass, flowers, tree, rock, two water frames, road, bridge, wall, floor, two torch frames, stairs, void, five items, bones and exit. Writing every kind as its own block, with a comment on its header line, made the file easy to edit and review. The four-shade legend (`0`–`3`) keeps it in DMG terms.
- **`art/hero.pixels` and `art/foes.pixels`** are six 16x16 frames each, `.` for clear.
- **The ogre** is drawn at half size in `art/ogre_idle.24.pixels` and `art/ogre_swing.24.pixels`, using a letter legend (f floor, k black, d dark, w white).
- **`tools/ogre_tiles.py`** doubles each pose to 48x48, cuts it into 3x3 cells of 16x16, and appends them to the land tileset as kinds `oi0..oi8` and `os0..os8`. A hurt pose was made by swapping the legend of the idle file, which is a nice trick pixel text allows. It was later dropped for VRAM room, and a palette flash marks a hit instead.

Pixel text was very pleasant for an agent. I could count columns, gbcli caught ragged rows, and `gbcli pixels shot.png --text` turned a screenshot back into rows. That was how I confirmed a HUD digit was really there when a scaled-down thumbnail hid it.

## Scripts I wrote, and why

| Script | Why a script |
|---|---|
| `examples/rogue/tools/ogre_tiles.py` | gbcli's pixel text has no scale or slice. A 3x3-cell boss drawn as chunky 2x2 pixels has to be doubled, then cut into 16x16 kinds in tileset order. |
| `examples/rogue/tools/fixed_font.py` | ldh ships no font (see the CLI report). The only ASCII font at hand, gbcli's starter, is variable width. This pads it to 8 px so it is really `fixed`. It turned out not to be what broke the build, but a fixed font is the honest declaration. |
| `examples/rogue/tools/art.sh` | It runs the two steps above and three `gbcli pixels --png` calls. |
| scratchpad only (not in the repo) | Small zsh/Python helpers that cut parts out of a copy of the game to time them with `ldh measure`, and that drove the built ROM in gbcli (`run`, `read`, `view tiles`). |

> Correction, 2026-11-24 (rogue99): `tools/fixed_font.py` and `assets/fonts/main.yaff` are gone. ldh-std now ships an original built-in font, and the ROM's title and world screens read as well with it (same ROM size, `ldh budget`). The game also split into six files in its folder (`ldh check` resolves siblings now), which clears `L-LONG-FILE`.

## What I'd want from the tools

1. **A way to say "this image is N cells of WxH"** for tilesets, the way sprite sheets get `hero.16x16.png`. Today a `cell 16` tileset is a single row of kinds by convention. A 2D sheet (a 48x48 ogre laid out as 3x3 kinds) would remove `ogre_tiles.py` entirely.
2. **Pixel text in `assets/` should work for `ldh run --shot`** (see the CLI report, item 3).
3. **A shipped ASCII font,** or an `ldh help text` line saying where to get one.
4. **`gbcli font` should subset a `.yaff`.** `font import --chars` only works on a BDF. I never needed it in the end: the build packs only the glyphs used (the LIR's `font` list held 37), which the help could say.

## Where the memory went (`ldh budget`)

These limits shaped the game more than anything else.

- **WRAM.** The world map's RAM shadow must end below `$D000` (the write queue starts there), so about 2,816 bytes beside the state. The world shrank from the planned 64x64 to 64x60, then 64x56, then 56x48 (2,688 bytes: about 5.6 x 5.3 screens). Final: 5,356 of 8,192 bytes.
- **ROM bank 0.** The final build uses 15,205 of 16,384 bytes. Getting there:
  - Three 48x48 `picture`s overflowed bank 0 by 1,537 bytes, so the ogre became 18 tileset kinds (tileset art is banked).
  - The two-item title `menu` cost about 1.3 KB (`textwait`), so it became a hand-made `>` cursor.
  - Moving 10 foes' handler bodies into procs added trampolines. Code in an actor's handler lives in bank 0 ("actors' walks").
- **The object/background tile block.** Background tiles, font and sprites share 256 tiles. With 27 ogre kinds the land tileset had 156 unique tiles; the build counted 229 tiles before the sprite sheets, which overflowed. Dropping one pose (30 tiles) made it fit.
- **Cycles (`ldh measure`).** Ten foes each running `pos.x = approach(...)` in `every frame` cost about 1,270 M-cycles a foe a tick, and world ticks ran at 160% of a frame. A glide counter with a velocity set once per move brought the worst gameplay tick to 95.7%. The blank loading ticks still run past the frame, which is acceptable behind a blank screen.

## The cartridge shows no background (the major finding)

On the built ROM, `gbcli view tiles` after the world is up shows 70 tiles: the font and the hero/foe sprites. No land tiles are in VRAM. The tile map at `$9800` is correct: it holds the cell pattern, the same ids the interpreter draws. So the world and lair render as white, with only text and sprites on top. Every `ldh test --on rom` test still passes, because they compare map cells.

I checked whether it was my game. `examples/sokoban` built from the same toolchain shows the same thing in `gbcli view tiles`: 14 tiles, only the crate sprites. A minimal 2-kind `cell 16 ram` map game showed 0 tiles. So this is a backend gap or a bug in loading tilesets for maps, not something the game does. The interpreter's `--shot` pictures (`examples/rogue` when run) are what the game should look like. I did not touch the toolchain to work around it, per the brief.
