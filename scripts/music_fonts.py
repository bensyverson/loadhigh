"""Writes the music app's fonts to examples/music/fonts/ from the Google Fonts
faces its mockup uses (project/mockups/music-app.umbra/fonts/), rasterized
at the mockup's own sizes by scripts/ttf_raster.py. Nothing is scaled to fit.

  labels.yaff      Tiny5 at 8 px: 5 rows of capitals, 6 with a descender, so it
                   fits a gbcli font (glyphs 8 px tall, 1 to 8 wide).
  tall-*.png       Pixelify Sans Bold (9 and 10 rows) and Jersey 25 (12 to 20
                   rows) are taller than 8, which a .yaff cannot hold, so each
                   mockup size is a tile-art sheet: one row of glyph cells, in
                   the mockup's four shades, plus a .chars.txt listing the
                   glyphs in order and their advances and pen columns, which
                   scripts/music_ui.py lays a word out by
                   (examples/music/fonts/README.md).

Run: python3 -I -B scripts/music_fonts.py [--out DIR]
"""

import argparse
import functools
import os
import struct
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ttf_raster  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SOURCES = os.path.join(ROOT, "project", "mockups", "music-app.umbra", "fonts")
OUT = os.path.join(ROOT, "examples", "music", "fonts")

CELL = 8
# The mockup's four shades, lightest to darkest (document.pen, the dmg
# palette). Ink is the darkest and paper the lightest; the two between are
# there for an artist to shade with.
SHADES = [(0xE0, 0xF8, 0xD0), (0x88, 0xC0, 0x70), (0x34, 0x68, 0x56), (0x08, 0x18, 0x20)]
ASCII = [chr(c) for c in range(0x21, 0x7F)]
# What the app draws in the tall faces: titles, creature names and scale
# names in capitals (the mockup sets all its type in capitals), and the
# numerals' digits, key letters, + and sharp. Sheets hold these characters,
# a superset of the strings, so a new creature name needs no new sheet.
NAME_CHARS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789+-.#!?'"
NUMERAL_CHARS = "0123456789ABCDEFG+-#"

PIXELIFY = ("PixelifySans[wght].ttf", {"wght": 700})
JERSEY = ("Jersey25-Regular.ttf", {})
TINY5 = "Tiny5[BLED,JITT,ROND,wdth,wght].ttf"

# How a pixel decides it is ink, as samples per axis in the pixel (ttf_raster.rasterize).
# Pixelify's strokes, gaps and notches are 0.5 to 2 px wide at 14 and 16 px, off its own
# pixel grid, so a pixel's center alone lands in a hairline notch (B drew as G) or bridges a
# gap (H drew as N); half the pixel's area inside the outline keeps what the outline has.
# Jersey's glyphs read right from the center, and their sheets stay as drawn.
CENTER = 1
AREA = 16

# (file stem, source, settings, px per em, characters, samples): the sizes the mockup draws.
SHEETS = [
    ("names-14", *PIXELIFY, 14, NAME_CHARS, AREA),   # titles: SONG 2, PICK YOUR BAND, THE SONG, FLAIR
    ("names-16", *PIXELIFY, 16, NAME_CHARS, AREA),   # the mockup's creature and scale names; not drawn: its cells are 55 tiles, Stage has 45 for the names
    ("numerals-20", *JERSEY, 20, NUMERAL_CHARS, CENTER),  # the song-options buttons
    ("numerals-22", *JERSEY, 22, NUMERAL_CHARS, CENTER),  # the tempo
    ("numerals-24", *JERSEY, 24, NUMERAL_CHARS, CENTER),  # the pattern number
    ("numerals-32", *JERSEY, 32, NUMERAL_CHARS, CENTER),  # the options' row numbers
]


def tile_up(n):
    return -(-n // CELL) * CELL


def raster(font, ch, size, settings, samples=CENTER):
    """({(x, y)}, advance): ink with y up from the baseline. A pixel is ink
    when half of its samples x samples points are inside the outline."""
    return ttf_raster.rasterize(font, ch, size, settings, samples=samples)


def sheet(source, settings, size, chars, samples=CENTER):
    """(cell_w, cell_h, [(char, rows)]) for every printable ASCII character
    the face draws: each glyph at its true size, at its pen position, in a
    cell of whole tiles, the baseline the same row in every cell. rows are
    strings of '.' paper and '@' ink. Callers must not change the result:
    it is cached, since a sheet of area-sampled glyphs takes seconds."""
    return _sheet(source, tuple(sorted(settings.items())), size, chars, samples)[:3]


def advances(source, settings, size, chars, samples=CENTER):
    """(space advance, [(char, advance, pen_column)]) for the glyphs `sheet`
    draws, in the same order. A pen_column is the cell column the pen sits at:
    0 unless a glyph's ink starts left of its pen, which the cell shifts right
    to hold."""
    return _sheet(source, tuple(sorted(settings.items())), size, chars, samples)[3]


@functools.cache
def _sheet(source, settings, size, chars, samples):
    settings = dict(settings)
    font = ttf_raster.Font(os.path.join(SOURCES, source))
    drawn = {}
    pen = {}
    for ch in chars:
        if font.glyph_id(ch) == 0:
            continue
        ink, adv = raster(font, ch, size, settings, samples)
        if ink:
            left = min(x for x, _ in ink)
            drawn[ch] = ink
            pen[ch] = (adv, max(0, -left))
    _, space = raster(font, " ", size, settings, samples)
    top = max(y for ink in drawn.values() for _, y in ink)
    bottom = min(y for ink in drawn.values() for _, y in ink)
    right = max(x for ink in drawn.values() for x, _ in ink)
    origin = max((o for _, o in pen.values()), default=0)
    cell_w = tile_up(right + origin + 2)
    cell_h = tile_up(top - bottom + 1)
    base_row = top + (cell_h - (top - bottom + 1))  # extra rows go above
    out = []
    for ch, ink in drawn.items():
        adv, o = pen[ch]
        rows = ["".join("@" if (x - o, base_row - r) in ink else "." for x in range(cell_w))
                for r in range(cell_h)]
        out.append((ch, rows))
    metrics = [(ch, pen[ch][0], pen[ch][1]) for ch in drawn]
    return cell_w, cell_h, out, (space, metrics)


def png(width, height, pixel):
    """An RGB PNG; pixel(x, y) -> a color (r, g, b)."""
    raw = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(width))
                   for y in range(height))

    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def sheet_files(stem, source, settings, size, chars, samples=CENTER):
    """(png bytes, chars text) for one sheet: a single row, glyphs in ASCII
    order, a space first as a blank cell so cell n holds the nth character
    of the .chars.txt line. The text ends with one metric line a glyph: its
    advance in pixels and the cell column its pen sits at."""
    cell_w, cell_h, glyphs = sheet(source, settings, size, chars, samples)
    space, metrics = advances(source, settings, size, chars, samples)
    glyphs = [(" ", ["." * cell_w] * cell_h)] + glyphs
    metrics = [(" ", space, 0)] + metrics
    paper, ink = SHADES[0], SHADES[3]

    def pixel(x, y):
        return ink if glyphs[x // cell_w][1][y][x % cell_w] == "@" else paper

    chars = "".join(ch for ch, _ in glyphs)
    text = (f"# {stem}.png: {source}, {size} px per em, {cell_w} x {cell_h} px cells in one row,\n"
            f"# in this order (the first is the space). Written by scripts/music_fonts.py.\n"
            f"# Then one line a glyph, in the same order, '@' and its advance in pixels\n"
            f"# and the cell column its pen sits at (more than 0 shifts a negative bearing in).\n"
            f"{chars}\n"
            + "".join(f"@ {adv:.2f} {origin}\n" for _, adv, origin in metrics))
    return png(cell_w * len(glyphs), cell_h, pixel), text


def key(ch):
    return f"u+{ord(ch):04X}" if ch in {" ", "'", "\\"} else f"'{ch}'"


def labels_yaff():
    """Tiny5 at 8 px as a variable .yaff: caps on rows 2-6 of 8, descenders
    on row 7, each glyph its ink plus one blank column."""
    font = ttf_raster.Font(os.path.join(SOURCES, TINY5))
    head = ("# Written by scripts/music_fonts.py from Tiny5 at 8 px; now the source, edited with\n"
            "# `gbcli font edit` / `gbcli font save` (examples/music/fonts/README.md).\n"
            "name: music-labels\n\n")
    out = []
    for ch in [" "] + ASCII:
        ink, adv = raster(font, ch, 8, {})
        if not ink:
            rows = ["." * max(2, round(adv))] * CELL
        else:
            left = min(x for x, _ in ink)
            width = max(x for x, _ in ink) - left + 2
            rows = ["".join("@" if (x + left, 6 - r) in ink else "." for x in range(width))
                    for r in range(CELL)]
        out.append(key(ch) + ":\n" + "".join(f"    {r}\n" for r in rows))
    return head + "\n".join(out)


def files(out_dir=OUT):
    """{path: bytes or str} of every file the script writes."""
    result = {os.path.join(out_dir, "labels.yaff"): labels_yaff()}
    for stem, source, settings, size, chars, samples in SHEETS:
        data, chars = sheet_files(stem, source, settings, size, chars, samples)
        result[os.path.join(out_dir, stem + ".png")] = data
        result[os.path.join(out_dir, stem + ".chars.txt")] = chars
    return result


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--out", default=OUT, help="the folder to write (default examples/music/fonts)")
    args = ap.parse_args()
    os.makedirs(args.out, exist_ok=True)
    for path, data in files(args.out).items():
        with open(path, "wb" if isinstance(data, bytes) else "w") as f:
            f.write(data)
        print("wrote", path)


if __name__ == "__main__":
    main()
