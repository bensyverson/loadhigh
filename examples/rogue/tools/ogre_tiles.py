"""Appends the ogre's poses to the land tileset as 16x16 cells.

The ogre is drawn at half size (24x24, art/ogre_<pose>.24.pixels) because it
reads best as chunky 2x2 pixels. gbcli's pixel text has no scaling or
slicing, so this doubles each pose to 48x48, cuts it into its 3x3 cells,
row by row, and writes them after the land tileset's own kinds, in the order
rogue.ldh's `tiles land` names them (oi0-oi8, os0-os8).

Usage: python3 -I tools/ogre_tiles.py art/land.pixels build/art/land.pixels
(run from examples/rogue; tools/art.sh does it).
"""

import sys

POSES = ["idle", "swing"]
SHADE = {"#ffffff": "0", "#aaaaaa": "1", "#555555": "2", "#000000": "3"}


def read_pose(path: str) -> list[str]:
    legend: dict[str, str] = {}
    rows: list[str] = []
    in_rows = False
    for line in open(path, encoding="utf-8").read().splitlines():
        words = line.split()
        if words[:1] == ["color"]:
            legend[words[1]] = SHADE[words[2].lower()]
        elif words[:1] == ["rows"]:
            in_rows = True
        elif in_rows and line.strip():
            rows.append("".join(legend[c] for c in line.strip()))
        elif in_rows:
            in_rows = False
    assert len(rows) == 24 and all(len(r) == 24 for r in rows), path
    big = []
    for r in rows:
        wide = "".join(c * 2 for c in r)
        big += [wide, wide]
    return big


def main(src: str, dst: str) -> None:
    lines = open(src, encoding="utf-8").read().splitlines()
    width = 0
    out = []
    for line in lines:
        if line.startswith("size "):
            _, w, h = line.split()
            width = int(w)
            out.append(f"size {width + 16 * 9 * len(POSES)} {h}")
        else:
            out.append(line)
    x = width
    for pose in POSES:
        big = read_pose(f"art/ogre_{pose}.24.pixels")
        for cell in range(9):
            cy, cx = divmod(cell, 3)
            out.append("")
            out.append(f"rows {x} 0   # ogre {pose} cell {cell}")
            for row in big[cy * 16:(cy + 1) * 16]:
                out.append(row[cx * 16:(cx + 1) * 16])
            x += 16
    out.append("")
    open(dst, "w", encoding="utf-8").write("\n".join(out))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
