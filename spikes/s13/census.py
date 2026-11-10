"""Counts the background tiles the music app's five screens need at once (spike S13).

Usage: python3 -B spikes/s13/census.py [WORKDIR]

The app is one scene whose screens are modes (05-kernel-sequencer.md, Timing), so every
screen's background tiles are in video memory together, and the background reaches 256.
This renders the five mockup screens at scale 1 with woodcase (into WORKDIR, a temporary
directory by default), cuts them into 8 x 8 tiles, and counts the different ones, with:

- the cells where a 32 x 32 creature stands left out, since those are sprites (S12);
- each piano roll left out and replaced by every tile an edited roll can need, generated
  here from the mockup's own drawing rules (music_mockup.py band_view and creature_view),
  once with the playhead drawn as lit tiles and once without (a playhead drawn some
  other way, such as a sprite behind the background).

The mockup's text is anti-aliased stand-in fonts snapped to four shades, and each screen
is in one state, so the counts for text are for these words only.
"""
import os
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.join(HERE, "..", "..")
sys.path.insert(0, os.path.join(HERE, "..", "s12"))
import convert  # noqa: E402  (spike S12: load_mockup, tile_bytes)

MOCKUP = os.path.join(REPO, "project", "mockups", "music-app.umbra")
SCREENS = ["Band View", "Creature View", "Chooser", "Song Options", "Flair"]
# (x0, y0, x1, y1) in pixels: creature cells (sprites) and rolls (generated below).
SPRITES = {"Band View": [(0, 16, 32, 144)], "Creature View": [(0, 0, 32, 32)],
           "Chooser": [(0, 16, 32, 144)], "Song Options": [], "Flair": [(0, 16, 32, 48)]}
ROLLS = {"Band View": [(32, 16, 160, 144)], "Creature View": [(32, 32, 160, 144)]}


def blank(shade=0):
    return [[shade] * 8 for _ in range(8)]


def rect(g, x, y, w, h, shade):
    for yy in range(max(y, 0), min(y + h, 8)):
        for xx in range(max(x, 0), min(x + w, 8)):
            g[yy][xx] = shade


def key(g):
    return convert.tile_bytes(g, 0, 0)


def band_cells(lit_tiles):
    """Every tile a band-view roll cell can be. A cell is one step wide and a quarter row tall."""
    out = set()
    for r in range(4):
        melodic = [(p, kind) for p in range(14) if 8 * r <= 2 + (13 - p) * 2 < 8 * r + 8
                   for kind in ("body", "end")]
        drums = [p for p in range(3) if 23 - p * 8 < 8 * r + 8 and 23 - p * 8 + 4 > 8 * r]
        contents = [None] + [("note",) + m for m in melodic] + [("hit", p) for p in drums]
        for lit in ((0, 1) if lit_tiles else (0,)):
            for rule in (0, 1):
                for content in contents:
                    for ink in ((3, 1) if content else (3,)):
                        g = blank(1 if lit else 0)
                        if rule:
                            rect(g, 0, 0, 1, 8, 1)
                        if content and content[0] == "note":
                            _, p, kind = content
                            rect(g, 0, 2 + (13 - p) * 2 - 8 * r, 7 if kind == "end" else 8, 2, ink)
                        elif content:
                            rect(g, 2, 23 - content[1] * 8 - 8 * r, 4, 4, ink)
                        if r == 3:
                            rect(g, 0, 7, 8, 1, 1)
                        out.add(key(g))
    return out


def grid_cells(lit_tiles):
    """Every tile a creature-view roll cell can be. A cell is one step of one note row."""
    out = set()
    for tonic in (0, 1):
        for lit in ((0, 1) if lit_tiles else (0,)):
            for rule in (0, 1):
                for note in (None, "start", "body", "end", "single"):
                    g = blank(1 if tonic or lit else 0)
                    if rule:
                        rect(g, 0, 0, 1, 8, 2)
                    rect(g, 0, 7, 8, 1, 1)
                    if note:
                        rect(g, 0, 0, 7 if note in ("end", "single") else 8, 7, 3)
                        if note in ("start", "single"):
                            rect(g, 1, 1, 2, 1, 1)
                    out.add(key(g))
    return out


def inside(boxes, x, y):
    return any(x0 <= x < x1 and y0 <= y < y1 for x0, y0, x1, y1 in boxes)


def screen_tiles(work, name):
    """The screen's tiles outside its sprites and rolls, and the tiles of its rolls as mocked."""
    png = os.path.join(work, name.replace(" ", "-") + ".png")
    subprocess.run(["woodcase", "shot", MOCKUP, name, "--out", png, "--scale", "1"],
                   check=True, capture_output=True)
    g = convert.load_mockup(png)
    cells = [(x, y) for y in range(0, 144, 8) for x in range(0, 160, 8)]
    skip = SPRITES[name] + ROLLS.get(name, [])
    return ({convert.tile_bytes(g, x, y) for x, y in cells if not inside(skip, x, y)},
            [convert.tile_bytes(g, x, y) for x, y in cells if inside(ROLLS.get(name, []), x, y)])


def main(argv):
    with tempfile.TemporaryDirectory() as tmp:
        work = argv[1] if len(argv) > 1 else tmp
        both = {name: screen_tiles(work, name) for name in SCREENS}
    per = {name: both[name][0] for name in SCREENS}
    # Calibration: the generated sets must hold the mockup's own roll cells. Those they miss
    # should be only what the rules leave out: the voice glyphs and the cursor bar's second
    # column (band view), and the cursor's box (creature view).
    for name, cells in (("Band View", band_cells(True)), ("Creature View", grid_cells(True))):
        mocked = both[name][1]
        missed = [t for t in mocked if t not in cells]
        print(f"calibration, {name}: {len(mocked)} roll cells mocked, {len(set(mocked))} different, "
              f"{len(missed)} cells ({len(set(missed))} different) not in the generated set")
    fixed = set().union(*per.values())
    print("background tiles outside the rolls and the 32 x 32 creature cells, mockup states:")
    for name in SCREENS:
        print(f"  {name:14} {len(per[name]):4}")
    print(f"  {'all five':14} {len(fixed):4}  (shared tiles counted once)")
    pair = per["Band View"] | per["Creature View"]
    print(f"  {'the two views':14} {len(pair):4}  (band view and creature view)")
    for lit in (True, False):
        band, grid = band_cells(lit), grid_cells(lit)
        how = "lit tiles" if lit else "no lit tiles"
        print(f"rolls, playhead as {how}: band view {len(band)}, creature view {len(grid)}, "
              f"both {len(band | grid)}; "
              f"with the two views {len(pair | band | grid)}, with all five screens "
              f"{len(fixed | band | grid)}, of 256")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
