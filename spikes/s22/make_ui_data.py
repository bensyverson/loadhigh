"""S24: the prototype UI's data: a 5x7 text font as 2bpp BG tiles (normal and inverse) and the pad as the default patch.

Run: python3 -B -I spikes/s22/make_ui_data.py [--out DIR]    (default spikes/s22/include)

Writes `ui-font.bin`: 64 glyphs for ASCII 32..95 (space, punctuation, digits, upper case; the rest blank), 16 bytes a tile,
ink = color 3 on paper = color 0, then the same 64 with ink and paper swapped (the cursor row). Glyphs sit in columns 1..5 and
rows 0..6 of the 8x8 tile. Writes `ui-patch.bin`: records.patch_bytes of the stretched pad (the editor's starting patch).
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import fm_instruments as fm  # noqa: E402
import make_data  # noqa: E402
import records  # noqa: E402

GLYPHS = {
    " ": ".....|.....|.....|.....|.....|.....|.....",
    "+": ".....|..#..|..#..|#####|..#..|..#..|.....",
    "-": ".....|.....|.....|#####|.....|.....|.....",
    ".": ".....|.....|.....|.....|.....|.##..|.##..",
    ":": ".....|.##..|.##..|.....|.##..|.##..|.....",
    "%": "##..#|##.#.|...#.|..#..|.#...|#.##.|#..##",
    "/": "....#|...#.|...#.|..#..|.#...|.#...|#....",
    "#": ".#.#.|.#.#.|#####|.#.#.|#####|.#.#.|.#.#.",
    ">": "#....|.#...|..#..|...#.|..#..|.#...|#....",
    "0": ".###.|#...#|#..##|#.#.#|##..#|#...#|.###.",
    "1": "..#..|.##..|..#..|..#..|..#..|..#..|.###.",
    "2": ".###.|#...#|....#|...#.|..#..|.#...|#####",
    "3": "#####|...#.|..#..|...#.|....#|#...#|.###.",
    "4": "...#.|..##.|.#.#.|#..#.|#####|...#.|...#.",
    "5": "#####|#....|####.|....#|....#|#...#|.###.",
    "6": "..##.|.#...|#....|####.|#...#|#...#|.###.",
    "7": "#####|....#|...#.|..#..|.#...|.#...|.#...",
    "8": ".###.|#...#|#...#|.###.|#...#|#...#|.###.",
    "9": ".###.|#...#|#...#|.####|....#|...#.|.##..",
    "A": ".###.|#...#|#...#|#####|#...#|#...#|#...#",
    "B": "####.|#...#|#...#|####.|#...#|#...#|####.",
    "C": ".###.|#...#|#....|#....|#....|#...#|.###.",
    "D": "####.|#...#|#...#|#...#|#...#|#...#|####.",
    "E": "#####|#....|#....|####.|#....|#....|#####",
    "F": "#####|#....|#....|####.|#....|#....|#....",
    "G": ".###.|#...#|#....|#.###|#...#|#...#|.###.",
    "H": "#...#|#...#|#...#|#####|#...#|#...#|#...#",
    "I": ".###.|..#..|..#..|..#..|..#..|..#..|.###.",
    "J": "..###|...#.|...#.|...#.|...#.|#..#.|.##..",
    "K": "#...#|#..#.|#.#..|##...|#.#..|#..#.|#...#",
    "L": "#....|#....|#....|#....|#....|#....|#####",
    "M": "#...#|##.##|#.#.#|#.#.#|#...#|#...#|#...#",
    "N": "#...#|##..#|#.#.#|#..##|#...#|#...#|#...#",
    "O": ".###.|#...#|#...#|#...#|#...#|#...#|.###.",
    "P": "####.|#...#|#...#|####.|#....|#....|#....",
    "Q": ".###.|#...#|#...#|#...#|#.#.#|#..#.|.##.#",
    "R": "####.|#...#|#...#|####.|#.#..|#..#.|#...#",
    "S": ".####|#....|#....|.###.|....#|....#|####.",
    "T": "#####|..#..|..#..|..#..|..#..|..#..|..#..",
    "U": "#...#|#...#|#...#|#...#|#...#|#...#|.###.",
    "V": "#...#|#...#|#...#|#...#|#...#|.#.#.|..#..",
    "W": "#...#|#...#|#...#|#.#.#|#.#.#|##.##|#...#",
    "X": "#...#|#...#|.#.#.|..#..|.#.#.|#...#|#...#",
    "Y": "#...#|#...#|.#.#.|..#..|..#..|..#..|..#..",
    "Z": "#####|....#|...#.|..#..|.#...|#....|#####",
}


def tile(rows: list[str], inverse: bool) -> bytes:
    out = bytearray()
    for y in range(8):
        bits = 0
        for x in range(8):
            ink = y < 7 and 1 <= x <= 5 and rows[y][x - 1] == "#"
            bits |= (ink != inverse) << (7 - x)
        out += bytes([bits, bits])          # both planes: color 3 or 0
    return bytes(out)


def main(argv: list[str]) -> int:
    out = argv[argv.index("--out") + 1] if "--out" in argv else os.path.join(HERE, "include")
    os.makedirs(out, exist_ok=True)
    blank = GLYPHS[" "].split("|")
    font = bytearray()
    for inverse in (False, True):
        for code in range(32, 96):
            font += tile(GLYPHS.get(chr(code), GLYPHS[" "]).split("|") if chr(code) in GLYPHS else blank, inverse)
    assert len(font) == 2 * 64 * 16
    with open(os.path.join(out, "ui-font.bin"), "wb") as f:
        f.write(font)
    pad = fm.stretched(fm.PRESETS["pad"], make_data.STRETCH)
    with open(os.path.join(out, "ui-patch.bin"), "wb") as f:
        f.write(records.patch_bytes(pad))
    print(f"wrote {out}/ui-font.bin ({len(font)} bytes) and ui-patch.bin (37 bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
