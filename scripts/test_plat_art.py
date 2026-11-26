"""plat_art.py: the placeholder art checked in matches what the script
writes, each sheet is the size its program's declaration needs, and only
four shades (and clear) are used."""

import os
import struct
import sys
import tempfile
import unittest
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import plat_art  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SHADES = {plat_art.CLEAR, plat_art.WHITE, plat_art.LIGHT, plat_art.DARK, plat_art.BLACK}

# The scroller's declarations (examples/scroller/scroller.ldh): frames side by side.
SCROLLER = {
    "sprites/hero.png": (16 * 6, 16),
    "sprites/walker.png": (16 * 3, 16),
    "sprites/lift.png": (24, 8),
    "sprites/flag.png": (8 * 2, 16),
    "tiles/level_tiles.png": (8 * 10, 8),
}
PLATFORMER = {
    "sprites/hero.png": (16 * 6, 16),
    "sprites/walker.png": (16 * 3, 16),
    "tiles/level_tiles.png": (8 * 7, 8),
}
# Sokoban's own (examples/sokoban/sokoban.ldh); its `sprite hero 16x16 (down,
# up, side)` takes the first three frames of the scroller's hero.png.
SOKOBAN = {
    "sprites/hero.png": (16 * 6, 16),
    "sprites/crate.png": (16, 16),
    "tiles/cells.png": (16 * 3, 16),  # its maps are `cell 16`
}
# 01's Pong (examples/pong/pong.ldh): `sprite paddle 8x24 (bar)`, `sprite ball
# 8x8 (dot)`.
PONG = {
    "sprites/paddle.png": (8, 24),
    "sprites/ball.png": (8, 8),
}
# The RPG's (examples/rpg/rpg.ldh): a six-frame hero, seven 16x16 world tiles, and
# three 48x48 portraits read by their `from` paths.
RPG = {
    "sprites/hero.png": (16 * 6, 16),
    "tiles/world_tiles.png": (16 * 7, 16),  # its map is `cell 16`
    "bg/slime.png": (48, 48),
    "bg/bat.png": (48, 48),
    "bg/golem.png": (48, 48),
}


def read_png(path):
    """(w, h, pixels) of an 8-bit RGBA PNG with filter 0 rows, as png() writes."""
    with open(path, "rb") as f:
        data = f.read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    at, idat, w, h = 8, b"", 0, 0
    while at < len(data):
        (n,) = struct.unpack(">I", data[at:at + 4])
        kind, body = data[at + 4:at + 8], data[at + 8:at + 8 + n]
        if kind == b"IHDR":
            w, h = struct.unpack(">II", body[:8])
        elif kind == b"IDAT":
            idat += body
        at += 12 + n
    raw = zlib.decompress(idat)
    px = []
    for y in range(h):
        row = raw[y * (1 + 4 * w):(y + 1) * (1 + 4 * w)]
        assert row[0] == 0
        px += [tuple(row[1 + 4 * x:5 + 4 * x]) for x in range(w)]
    return w, h, px


def example(game):
    """An example game's art folder, beside its program."""
    return os.path.join(ROOT, "examples", game, "assets")


class ArtTest(unittest.TestCase):
    def check(self, write, checked_in, sizes):
        with tempfile.TemporaryDirectory() as tmp:
            write(tmp)
            for rel, (w, h) in sizes.items():
                made = os.path.join(tmp, rel)
                kept = os.path.join(checked_in, rel)
                pw, ph, px = read_png(made)
                self.assertEqual((pw, ph), (w, h), rel)
                self.assertTrue(set(px) <= SHADES, rel)
                with open(made, "rb") as a, open(kept, "rb") as b:
                    self.assertEqual(a.read(), b.read(), f"{kept} is behind plat_art.py")

    def test_the_scrollers_art(self):
        self.check(plat_art.scroller_art, example("scroller"), SCROLLER)

    def test_sokobans_art(self):
        self.check(plat_art.sokoban_art, example("sokoban"), SOKOBAN)

    def test_pongs_art(self):
        self.check(plat_art.pong_art, example("pong"), PONG)

    def test_the_platformers_art(self):
        self.check(plat_art.platformer_art, plat_art.ASSETS, PLATFORMER)

    def test_the_example_platformers_art(self):
        self.check(plat_art.platformer_art, example("platformer"), PLATFORMER)

    def test_the_rpgs_art(self):
        self.check(plat_art.rpg_art, example("rpg"), RPG)

    def test_rpg_portraits_differ(self):
        with tempfile.TemporaryDirectory() as tmp:
            plat_art.rpg_art(tmp)
            made = [read_png(os.path.join(tmp, "bg", f"{n}.png"))[2]
                    for n in plat_art.RPG_PICTURES]
            self.assertEqual(len({tuple(m) for m in made}), 3)

    def test_frames_differ(self):
        with tempfile.TemporaryDirectory() as tmp:
            plat_art.scroller_art(tmp)
            for rel, fw in (("sprites/hero.png", 16), ("sprites/flag.png", 8)):
                w, h, px = read_png(os.path.join(tmp, rel))
                frames = [
                    [px[y * w + f * fw + x] for y in range(h) for x in range(fw)]
                    for f in range(w // fw)
                ]
                self.assertEqual(len({tuple(f) for f in frames}), len(frames), rel)


if __name__ == "__main__":
    unittest.main()
