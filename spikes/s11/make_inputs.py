"""Writes S11's PNG inputs into gbcli project directories (standard library only).

    python3 -I make_inputs.py main DIR     font, sprite sheet with flips, 212-tile map
    python3 -I make_inputs.py big256 DIR   a 256-unique-tile background (the limit)
    python3 -I make_inputs.py big257 DIR   257 unique tiles, the 257th used once
    python3 -I make_inputs.py all257 DIR   257 unique tiles, every one used once

Every image is deterministic. DIR is a gbcli project (`gbcli new`); the PNGs
go under assets/bg/ and assets/sprites/.

The font is NOT the std font: ldh-std does not exist yet. It is a synthetic
96-glyph sheet (ASCII 32..127, one blank space, 95 pseudo-random 7x7 glyphs),
in ASCII order, 16 glyphs a row. It tests the count path, not legibility.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pngio  # noqa: E402

SHADES = [(255, 255, 255, 255), (170, 170, 170, 255), (85, 85, 85, 255), (0, 0, 0, 255)]
CLEAR = (0, 0, 0, 0)


class Rng:
    """A tiny LCG so every input is reproducible without `random`."""

    def __init__(self, seed):
        self.state = seed

    def next(self, n):
        self.state = (self.state * 1103515245 + 12345) & 0x7FFFFFFF
        return (self.state >> 16) % n


def flip_x(rows):
    return [row[::-1] for row in rows]


def flip_y(rows):
    return rows[::-1]


def random_rows(rng, height, levels, density):
    """`height` rows of 8 shade indices; `levels` are the values it may take."""
    return [
        [levels[rng.next(len(levels))] if rng.next(100) < density else 0 for _ in range(8)]
        for _ in range(height)
    ]


def unique_rows(rng, count, height, levels, density, taken=None):
    """`count` tiles no two of which are equal (under no flip either)."""
    seen = set() if taken is None else taken
    out = []
    while len(out) < count:
        rows = random_rows(rng, height, levels, density)
        variants = {
            tuple(map(tuple, v))
            for v in (rows, flip_x(rows), flip_y(rows), flip_x(flip_y(rows)))
        }
        if variants & seen or len(variants) < 4:
            continue  # symmetric or flip-equal to another: would blur the test
        seen |= variants
        out.append(rows)
    return out


def paint(width_tiles, height_tiles, cells, tiles, clear_zero=False):
    """An Image from `cells` (tile index per map cell, row major) and tile rows."""
    img_w, img_h = width_tiles * 8, height_tiles * 8
    pixels = [CLEAR] * (img_w * img_h)
    for i, t in enumerate(cells):
        tx, ty = i % width_tiles, i // width_tiles
        for y in range(8):
            for x in range(8):
                v = tiles[t][y][x]
                pixels[(ty * 8 + y) * img_w + tx * 8 + x] = (
                    CLEAR if (clear_zero and v == 0) else SHADES[v]
                )
    return pngio.Image(img_w, img_h, pixels)


def font_tiles():
    rng = Rng(0xF047)
    taken, glyphs = set(), [[[0] * 8 for _ in range(8)]]  # ASCII 32 is blank
    while len(glyphs) < 96:
        rows = [
            [3 if (x < 7 and y < 7 and rng.next(100) < 45) else 0 for x in range(8)]
            for y in range(8)
        ]
        key = tuple(map(tuple, rows))
        if key in taken or not any(any(r) for r in rows):
            continue
        taken.add(key)
        glyphs.append(rows)
    return glyphs


def write_main(project):
    bg = os.path.join(project, "assets", "bg")
    sp = os.path.join(project, "assets", "sprites")
    os.makedirs(bg, exist_ok=True)
    os.makedirs(sp, exist_ok=True)

    glyphs = font_tiles()
    pngio.write(os.path.join(bg, "font.png"), paint(16, 6, list(range(96)), glyphs))

    # The sheet: four 16x16 frames, left to right. Units are 8x16 (8 wide, 16 tall).
    # Frame 0: A B. Frame 1: the mirror of frame 0 (flipX(B) flipX(A)).
    # Frame 2: A C. Frame 3: flipY(D) and flipXY(B).
    rng = Rng(0x5117)
    a, b, c, d = unique_rows(rng, 4, 16, [1, 2, 3], 60)
    frames = [
        [a, b],
        [flip_x(b), flip_x(a)],
        [a, c],
        [flip_y(d), flip_x(flip_y(b))],
    ]
    width, height = 8 * 2 * len(frames), 16
    pixels = [CLEAR] * (width * height)
    for f, units in enumerate(frames):
        for u, rows in enumerate(units):
            for y in range(16):
                for x in range(8):
                    v = rows[y][x]
                    pixels[y * width + f * 16 + u * 8 + x] = CLEAR if v == 0 else SHADES[v]
    pngio.write(os.path.join(sp, "hero.16x16.png"), pngio.Image(width, height, pixels))

    # The map: 16x14 cells = 224. 212 unique tiles (6 of them x-flipped copies of
    # others: unique on a DMG background, one tile on a GBC one), 12 repeated cells.
    rng = Rng(0x1E7E1)
    base = unique_rows(rng, 206, 8, [0, 1, 2, 3], 70)
    tiles = base + [flip_x(base[i]) for i in range(6)]
    assert len({tuple(map(tuple, t)) for t in tiles}) == 212
    cells = list(range(212)) + list(range(12))
    pngio.write(os.path.join(bg, "level.png"), paint(16, 14, cells, tiles))


def write_big(project, unique, once_only):
    bg = os.path.join(project, "assets", "bg")
    os.makedirs(bg, exist_ok=True)
    rng = Rng(0xB16 + unique)
    tiles = unique_rows(rng, unique, 8, [0, 1, 2, 3], 70)
    if once_only:
        w, h, cells = unique, 1, list(range(unique))
    else:
        # 34x16 = 544 cells: tiles 0..255 twice, tile 0 padded, tile 256 last and alone.
        w, h = 34, 16
        cells = list(range(256)) * 2 + [0] * 31 + ([256] if unique > 256 else [0])
        assert len(cells) == w * h
    pngio.write(os.path.join(bg, "big.png"), paint(w, h, cells, tiles))


if __name__ == "__main__":
    kind, project = sys.argv[1], sys.argv[2]
    if kind == "main":
        write_main(project)
    elif kind == "big256":
        write_big(project, 256, False)
    elif kind == "big257":
        write_big(project, 257, False)
    elif kind == "all257":
        write_big(project, 257, True)
    else:
        sys.exit(f"unknown kind {kind}")
