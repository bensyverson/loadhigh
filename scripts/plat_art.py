"""Writes the platformer's placeholder sprite art, which fixtures/programs/plat.ldh's
`sprite hero 16x16 (...)` and `sprite walker 16x16 (...)` read by 09's default path,
so `ldh build` and `ldh measure` can build it (no trace reads them).

Run from anywhere: python3 -I -B scripts/plat_art.py. It writes
fixtures/programs/assets/sprites/hero.png (96x16: idle, run1, run2, jump, fall,
slain, left to right), walker.png (48x16: walk1, walk2, flat) and
assets/tiles/level_tiles.png (56x8, one 8x8 tile per kind of `tiles level_tiles`,
each a flat shade or a checker of two, `empty` white). The backend does not load
tileset art yet, so the map's tiles show blank on the built ROM either way.

Each sprite frame is a 16x16 figure with a clear rim and both of its 8x16 units painted, so every actor
draws two objects as S7's ROM does; the frames differ by a band whose row is the
frame's index, so no two frames share their tiles.

It also writes the example games' art, each into examples/<game>/assets/,
where that game's sprites read it. The scroller (examples/scroller/scroller.ldh,
R7's acceptance program): sprites/hero.png and walker.png as above, lift.png
(24x8: plate) and flag.png (16x16: down, up, two 8x16 frames), and
tiles/level_tiles.png (80x8: empty, wall, ledge, spike, coin, door, water1 to
water4), drawn the same way. The platformer (examples/platformer/platformer.ldh):
the same art as fixtures/programs/assets/. Sokoban
(examples/sokoban/sokoban.ldh): sprites/hero.png, the scroller's, whose first
three frames its `sprite hero 16x16 (down, up, side)` takes, crate.png (16x16:
box) and tiles/cells.png (24x8: wall, floor, target). 01's Pong with its tests
(examples/pong/pong.ldh): sprites/paddle.png (8x24: bar) and ball.png (8x8:
dot). The RPG (examples/rpg/rpg.ldh): sprites/hero.png (six frames),
tiles/world_tiles.png (seven tiles) and bg/slime.png, bat.png and golem.png
(48x48 portraits). So `ldh build` and `ldh test --on rom` build each.
"""

import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "fixtures", "programs", "assets")
OUT = os.path.join(ASSETS, "sprites")
EXAMPLES = os.path.join(ROOT, "examples")
CLEAR = (0, 0, 0, 0)
WHITE = (255, 255, 255, 255)
LIGHT, DARK, BLACK = (170, 170, 170, 255), (85, 85, 85, 255), (0, 0, 0, 255)


def png(path, w, h, pixels):
    raw = b"".join(
        b"\0" + b"".join(bytes(pixels[y * w + x]) for x in range(w)) for y in range(h)
    )

    def chunk(kind, data):
        return (
            struct.pack(">I", len(data))
            + kind
            + data
            + struct.pack(">I", zlib.crc32(kind + data))
        )

    head = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", head))
        f.write(chunk(b"IDAT", zlib.compress(raw)))
        f.write(chunk(b"IEND", b""))


def frame(index, fw=16, fh=16):
    """An fw by fh figure: a dark outline, light inside, and a black band at
    row 2 + index (so each frame is its own picture); a figure 8 tall puts
    its band in column 2 + index instead."""
    px = []
    for y in range(fh):
        for x in range(fw):
            if x in (0, fw - 1) or y == 0:
                px.append(CLEAR)
            elif x in (1, fw - 2) or y in (1, fh - 1):
                px.append(DARK)
            elif (y == 2 + index) if fh > 8 else (x == 2 + index):
                px.append(BLACK)
            else:
                px.append(LIGHT)
    return px


def sheet(name, frames, fw=16, fh=16, out=None):
    w = fw * frames
    pixels = [CLEAR] * (w * fh)
    for f in range(frames):
        fp = frame(f, fw, fh)
        for y in range(fh):
            for x in range(fw):
                pixels[y * w + fw * f + x] = fp[y * fw + x]
    png(os.path.join(out or OUT, name), w, fh, pixels)


# Each tile kind's two shades, checkered.
TILE_LOOKS = {
    "empty": (WHITE, WHITE),
    "wall": (BLACK, BLACK),
    "ledge": (DARK, WHITE),
    "spike": (BLACK, WHITE),
    "coin": (LIGHT, WHITE),
    "door": (DARK, DARK),
    "door_open": (LIGHT, LIGHT),
    "water1": (LIGHT, DARK),
    "water2": (DARK, LIGHT),
    "water3": (LIGHT, WHITE),
    "water4": (WHITE, LIGHT),
    "floor": (WHITE, WHITE),
    "target": (LIGHT, WHITE),
    "water": (LIGHT, DARK),
    "grass": (WHITE, DARK),
    "inn": (DARK, LIGHT),
    "save_crystal": (BLACK, LIGHT),
    "town_floor": (WHITE, LIGHT),
}
PLAT_TILES = ("empty", "wall", "ledge", "spike", "coin", "door", "door_open")
SCROLLER_TILES = ("empty", "wall", "ledge", "spike", "coin", "door",
                  "water1", "water2", "water3", "water4")


SOKOBAN_TILES = ("wall", "floor", "target")


def tiles(kinds=PLAT_TILES, assets=ASSETS, name="level_tiles.png", size=8):
    """One size x size kind per entry, side by side, as assets/tiles/<name>: the
    8x8 pattern, repeated across a larger kind (`cell 16` maps take 16)."""
    looks = [TILE_LOOKS[k] for k in kinds]
    w = size * len(looks)
    pixels = []
    for y in range(size):
        for x in range(w):
            a, b = looks[x // size]
            pixels.append(a if (x + y) % 2 == 0 else b)
    os.makedirs(os.path.join(assets, "tiles"), exist_ok=True)
    png(os.path.join(assets, "tiles", name), w, size, pixels)

RPG_TILES = ("wall", "water", "floor", "grass", "inn", "save_crystal", "town_floor")
RPG_PICTURES = ("slime", "bat", "golem")


def picture(name, index, out, size=48):
    """An opaque size x size portrait: a dark rim, light inside and a black block
    whose place is the picture's index, so no two portraits are alike."""
    px = []
    for y in range(size):
        for x in range(size):
            if x in (0, size - 1) or y in (0, size - 1):
                px.append(DARK)
            elif 8 + 8 * index <= x < 16 + 8 * index and 16 <= y < 32:
                px.append(BLACK)
            else:
                px.append(LIGHT)
    png(os.path.join(out, name), size, size, px)


def rpg_art(assets=os.path.join(EXAMPLES, "rpg", "assets")):
    """examples/rpg/rpg.ldh: sprites/hero.png (96x16), tiles/world_tiles.png (56x8)
    and bg/<foe>.png, three 48x48 portraits. Its `palette` lines are declared in
    the program and its sfx and songs need no PNG."""
    out = os.path.join(assets, "sprites")
    os.makedirs(out, exist_ok=True)
    sheet("hero.png", 6, out=out)
    tiles(RPG_TILES, assets, "world_tiles.png")
    bg = os.path.join(assets, "bg")
    os.makedirs(bg, exist_ok=True)
    for i, foe in enumerate(RPG_PICTURES):
        picture(foe + ".png", i, bg)


def platformer_art(assets=ASSETS):
    out = os.path.join(assets, "sprites")
    os.makedirs(out, exist_ok=True)
    sheet("hero.png", 6, out=out)
    sheet("walker.png", 3, out=out)
    tiles(PLAT_TILES, assets)


def scroller_art(assets=os.path.join(EXAMPLES, "scroller", "assets")):
    out = os.path.join(assets, "sprites")
    os.makedirs(out, exist_ok=True)
    sheet("hero.png", 6, out=out)
    sheet("walker.png", 3, out=out)
    sheet("lift.png", 1, 24, 8, out=out)
    sheet("flag.png", 2, 8, 16, out=out)
    tiles(SCROLLER_TILES, assets)


def sokoban_art(assets=os.path.join(EXAMPLES, "sokoban", "assets")):
    out = os.path.join(assets, "sprites")
    os.makedirs(out, exist_ok=True)
    sheet("hero.png", 6, out=out)
    sheet("crate.png", 1, out=out)
    tiles(SOKOBAN_TILES, assets, "cells.png", size=16)  # its maps are `cell 16`


def pong_art(assets=os.path.join(EXAMPLES, "pong", "assets")):
    out = os.path.join(assets, "sprites")
    os.makedirs(out, exist_ok=True)
    sheet("paddle.png", 1, 8, 24, out=out)
    sheet("ball.png", 1, 8, 8, out=out)


if __name__ == "__main__":
    platformer_art()
    platformer_art(os.path.join(EXAMPLES, "platformer", "assets"))
    scroller_art()
    sokoban_art()
    pong_art()
    rpg_art()
