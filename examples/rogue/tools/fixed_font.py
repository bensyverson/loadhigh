"""Pads gbcli's starter font (variable, 2-6 px glyphs) into a fixed 8 px font.

ldh's built-in font is not shipped yet, so a game names its own. The only
ASCII font at hand is gbcli's starter, which is variable width; declared
`fixed`, it builds, but the backend then spends a tile per glyph placement
(229 object tiles here, past the 256 the sprite sheets share). Padded to
8 px, every glyph is one tile. Each glyph keeps its pixels, shifted one
column right, and gets paper to column 8.

Usage: python3 -I tools/fixed_font.py SRC.yaff assets/fonts/main.yaff
"""

import sys


def main(src: str, dst: str) -> None:
    out = []
    for line in open(src, encoding="utf-8").read().splitlines():
        body = line.strip()
        if line.startswith((" ", "\t")) and body and set(body) <= {".", "@"}:
            row = ("." + body).ljust(8, ".")[:8]
            out.append("    " + row)
        elif line.startswith("name:"):
            out.append("name: gbcli Starter, fixed 8")
        else:
            out.append(line)
    out[0:0] = [
        "# Padded to a fixed 8 px by examples/rogue/tools/fixed_font.py:",
        "# each glyph one column right, paper to column 8.",
    ]
    open(dst, "w", encoding="utf-8").write("\n".join(out) + "\n")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
