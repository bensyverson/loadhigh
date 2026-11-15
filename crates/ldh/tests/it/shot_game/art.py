"""Writes this game's two PNGs, which cli_shot.rs reads through gbcli.

Run from anywhere: python3 -I art.py (it writes beside itself). The PNGs
are committed; rerun only to change the art, and update cli_shot.rs's
expected pixels with it.

- assets/tiles/ts.png, 16x8: kind `empty` white, kind `wall` black.
- assets/sprites/hero.png, 8x16, one frame: columns 0-6 light gray over
  rows 0-7 and dark gray over rows 8-15, column 7 transparent. A sheet's
  color indices are its shades lightest first (gbcli build/src/images/
  indexed.rs), so these two take indices 1 and 2, whose OBP is the
  identity: the interpreter draws an object's index as its shade until
  gbcli's result carries a sheet's OBP (open question 540).
- assets/sprites/dot.png, 8x8: columns 0-6 light gray, column 7
  transparent; one frame whose height is no multiple of 16 (question 565).
- assets/sprites/boss.png, 16x24: rows 0-7 light gray, 8-15 dark gray,
  16-23 black, column 15 transparent; indices 1, 2 and 3.

cli_shot.rs and assets_objects.rs read dot.png and boss.png only in games
they write themselves, so shot_game's own game does not declare them.
"""

import os
import struct
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
WHITE, LIGHT, DARK, BLACK = 255, 170, 85, 0


def png(path, w, h, rgba):
    rows = []
    for y in range(h):
        row = b"\0" + b"".join(bytes(rgba[y * w + x]) for x in range(w))
        rows.append(row)

    def chunk(kind, data):
        crc = zlib.crc32(kind + data)
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", crc)

    header = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    data = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
    data += chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b"")
    with open(os.path.join(HERE, path), "wb") as f:
        f.write(data)


def gray(v):
    return (v, v, v, 255)


tiles = [gray(WHITE if x < 8 else BLACK) for y in range(8) for x in range(16)]
png("assets/tiles/ts.png", 16, 8, tiles)

hero = [
    (0, 0, 0, 0) if x == 7 else gray(LIGHT if y < 8 else DARK)
    for y in range(16)
    for x in range(8)
]
png("assets/sprites/hero.png", 8, 16, hero)

dot = [(0, 0, 0, 0) if x == 7 else gray(LIGHT) for y in range(8) for x in range(8)]
png("assets/sprites/dot.png", 8, 8, dot)

boss = [
    (0, 0, 0, 0) if x == 15 else gray((LIGHT, DARK, BLACK)[y // 8])
    for y in range(24)
    for x in range(16)
]
png("assets/sprites/boss.png", 16, 24, boss)
