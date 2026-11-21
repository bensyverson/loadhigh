"""Writes the adventure's two fonts (examples/adventure/adventure.ldh) from
Misaki's BDF through gbcli: `misaki.yaff`, the variable font of its message
boxes, and `pixel.yaff`, its fixed game font. Each holds exactly the
characters its list beside it names (`misaki.chars.txt`, `pixel.chars.txt`
in examples/adventure/assets/fonts/), so only the glyphs the game draws are
imported.

Run: python3 -I -B scripts/adventure_fonts.py MISAKI.bdf
with misaki_gothic.bdf from Misaki's 2021-05-05 BDF archive
(littlelimit.net), and gbcli from LDH_GBCLI or ../gbcli/target/debug/gbcli.

`misaki.yaff` is `gbcli font import MISAKI.bdf --chars misaki.chars.txt`
as gbcli writes it: kana and kanji 8 px wide, Misaki's own Latin 4 px. A
fixed font's glyphs are all 8 px, so `pixel.yaff` takes its Latin from
Misaki's full-width forms (U+FF01-U+FF5E, and U+3000 for the space), keyed
here as the ASCII they draw, and the menu cursor ▶ (U+25B6), which Misaki
(JIS X 0208) lacks, is drawn below. When the game draws a character a
font lacks, `ldh check` names it (D-FONT-MISSING-GLYPH): add it to the
font's list and run this again.
"""

import os
import re
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FONTS = os.path.join(ROOT, "examples", "adventure", "assets", "fonts")

CURSOR_CHAR = "▶"
# The menu cursor, drawn for the game font in Misaki's style: 7 rows of ink
# in an 8 x 8 cell, the last column and the top row paper.
CURSOR = [
    "........",
    ".@......",
    ".@@.....",
    ".@@@....",
    ".@@@@...",
    ".@@@....",
    ".@@.....",
    ".@......",
]

GLYPH = re.compile(r"^('(.)'|u\+([0-9A-Fa-f]{4,6})):\n((?:    .*\n){8})", re.M)


def wide(c):
    """The full-width form of an ASCII character (U+3000 for the space)."""
    if c == " ":
        return "　"
    if "!" <= c <= "~":
        return chr(ord(c) + 0xFEE0)
    return c


def import_request(chars):
    """The characters to ask gbcli's import for, to draw `chars` in the
    fixed font: each ASCII one as its full-width form, no cursor."""
    out = []
    for c in chars:
        w = wide(c)
        if c != CURSOR_CHAR and w not in out:
            out.append(w)
    return "".join(out)


def label(c):
    """A YAFF key for `c`, as gbcli writes one."""
    if c == "'" or ord(c) <= 0x20:
        return "u+%04X" % ord(c)
    return "'" + c + "'"


def glyphs(text):
    """Each glyph of a gbcli YAFF: its character and its 8 rows."""
    out = []
    for m in GLYPH.finditer(text):
        c = m.group(2) if m.group(2) is not None else chr(int(m.group(3), 16))
        rows = [r.strip() for r in m.group(4).splitlines()]
        out.append((c, rows))
    return out


def keys(text):
    return [c for c, _ in glyphs(text)]


def block(c, rows):
    return label(c) + ":\n" + "".join("    " + r + "\n" for r in rows)


def halfwidth(text, chars):
    """`text`, gbcli's import of `import_request(chars)`, as the fixed font
    of `chars`: each full-width form keyed as the ASCII `chars` draws (and
    kept too where `chars` draws it as well), then the cursor if named."""
    want = set(chars)
    head = text[: GLYPH.search(text).start()] if GLYPH.search(text) else text
    body = []
    for c, rows in glyphs(text):
        narrow = [a for a in want if a != c and wide(a) == c]
        if c in want:
            body.append(block(c, rows))
        for a in narrow:
            body.append(block(a, rows))
    if CURSOR_CHAR in want:
        body.append(block(CURSOR_CHAR, CURSOR))
    return head + "\n".join(body)


def read_chars(path):
    """A list's characters, line breaks ignored (gbcli's --chars file)."""
    with open(path, encoding="utf-8") as f:
        return "".join(f.read().split("\n"))


def gbcli():
    found = os.environ.get("LDH_GBCLI")
    if found:
        return found
    return os.path.join(os.path.dirname(ROOT), "gbcli", "target", "debug", "gbcli")


def import_font(bdf, chars, out, work):
    """gbcli's import of `chars` from `bdf`, as text; `out` is not written."""
    request = os.path.join(work, os.path.basename(out) + ".request")
    with open(request, "w", encoding="utf-8") as f:
        f.write(chars + "\n")
    target = os.path.join(work, os.path.basename(out))
    subprocess.run([gbcli(), "font", "import", bdf, "--chars", request, "--out", target],
                   check=True)
    with open(target, encoding="utf-8") as f:
        return f.read()


def main(argv):
    if len(argv) != 2:
        sys.exit(__doc__)
    bdf = os.path.abspath(argv[1])
    with tempfile.TemporaryDirectory() as work:
        misaki = import_font(bdf, read_chars(os.path.join(FONTS, "misaki.chars.txt")),
                             "misaki.yaff", work)
        pixel_chars = read_chars(os.path.join(FONTS, "pixel.chars.txt"))
        pixel = halfwidth(import_font(bdf, import_request(pixel_chars), "pixel.yaff", work),
                          pixel_chars)
    for name, text in (("misaki.yaff", misaki), ("pixel.yaff", pixel)):
        with open(os.path.join(FONTS, name), "w", encoding="utf-8") as f:
            f.write(text)
        print("wrote", os.path.join(FONTS, name))


if __name__ == "__main__":
    main(sys.argv)
