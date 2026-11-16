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
"""

import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "fixtures", "programs", "assets")
OUT = os.path.join(ASSETS, "sprites")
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


def frame(index):
    """A 16x16 figure: a dark outline, light inside, and a black band at row
    2 + index (so each frame is its own picture)."""
    px = []
    for y in range(16):
        for x in range(16):
            if x in (0, 15) or y == 0:
                px.append(CLEAR)
            elif x in (1, 14) or y in (1, 15):
                px.append(DARK)
            elif y == 2 + index:
                px.append(BLACK)
            else:
                px.append(LIGHT)
    return px


def sheet(name, frames):
    w = 16 * frames
    pixels = [CLEAR] * (w * 16)
    for f in range(frames):
        fp = frame(f)
        for y in range(16):
            for x in range(16):
                pixels[y * w + 16 * f + x] = fp[y * 16 + x]
    png(os.path.join(OUT, name), w, 16, pixels)


def tiles():
    """empty, wall, ledge, spike, coin, door, door_open."""
    looks = [
        (WHITE, WHITE),
        (BLACK, BLACK),
        (DARK, WHITE),
        (BLACK, WHITE),
        (LIGHT, WHITE),
        (DARK, DARK),
        (LIGHT, LIGHT),
    ]
    w = 8 * len(looks)
    pixels = []
    for y in range(8):
        for x in range(w):
            a, b = looks[x // 8]
            pixels.append(a if (x + y) % 2 == 0 else b)
    os.makedirs(os.path.join(ASSETS, "tiles"), exist_ok=True)
    png(os.path.join(ASSETS, "tiles", "level_tiles.png"), w, 8, pixels)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    sheet("hero.png", 6)
    sheet("walker.png", 3)
    tiles()
