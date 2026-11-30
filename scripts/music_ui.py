"""The music app's background tiles: one tileset and one starting map, drawn from the mockup's
rules and the fonts in examples/music/fonts/.

  python3 -I -B scripts/music_ui.py write OUT_DIR     writes OUT_DIR/art/ui.pixels and OUT_DIR/ui.ldh
  python3 -I -B scripts/music_ui.py check OUT_DIR     fails if either file differs from what write makes
  python3 -I -B scripts/music_ui.py count             prints each group's tile count and the total against the budget

The band view and the creature view share one scene (project/2026-11-10-music-app-interface.md
Open 3), so one tileset holds both rolls, the note-name column, the banner's tile text and the
pattern numerals; the scene has 247 app tiles of its 256 background ids (244 drawn). Identical
tiles are one tile. `ui.ldh` is
the tileset's declaration, the starting map (the band view with no notes: everything the band
view draws that never changes) and the tables the program's draw.ldh indexes tiles by; the
checker types no `ui[k]` yet, so a `let` array of the kinds stands in for it.

The tile art follows the mockup (project/mockups/music-app.umbra) in the shades 0 to 3, lightest
to darkest: the band view's rows of sixteen 8-pixel steps, each 32 pixels tall (a note is a
4-pixel pill on one of eight pitch levels, a drum hit a 4-pixel pill); the creature view's 14
rows of 8 (a note is a 6-pixel pill); the note names'
glyphs and the voice and costume words from examples/music/fonts/labels.yaff; the song's title
and the creature names from names-14.png's shared glyph cells, and the pattern numerals from
numerals-20.png, light on the dark bar. The names are not composed as runs: Stage has 45 app
tiles for the whole name table, where the fifteen names at pen positions are 134 tiles at 14 px
or 178 at 16 px, and even the 16 px face's shared cells are 55. The tab and Back words,
made in scripts/music_screens.py, are composed at names-14.png's pen positions and cut into
8-pixel columns, so their bearings and advances are the font's, not whole cells a glyph.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import creature_art  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FONTS = os.path.join(ROOT, "examples", "music", "fonts")
ART = os.path.join(ROOT, "examples", "music", "art")
INK = (0x08, 0x18, 0x20)
TILE_BUDGET = 247   # the scene's 256 ids less the 9 the tileset starts at: the blank and the glyphs the ROM numbers

LIGHT, MID, DARK, BLACK = 0, 1, 2, 3   # the mockup's four shades, paper to ink

CREATURE_NAMES = [
    "FROGGY", "MISS AMELIA", "SOPHIA", "HUGGY", "ZOEY",
    "FLOPPY", "CINNAMON", "SNOWY", "SUNNY", "BEIJO",
    "STRIPEY", "CHOCOLATE", "JIZO", "SQUIRREL", "BREADCAT",
]
ROLES = ["LEAD", "HARMONY", "BASS", "DRUMS"]
COSTUMES = ["", "+ARP", "+ECHO", "+SWING", "+BEND", "+SYNC"]   # the kernel's Trick order
SONG_NAME = "SONG 1"
NUMBERS = "0123456789"                                         # the pattern number's digits, 1 to 12 uses 0 to 9
ROLE_X = 43         # where the role label starts in the header, in pixels: after the voice glyph's tile and a gap (the mockup's starts at 46)
COSTUME_GAP = 3     # pixels between the role and the costume

# The mockup's voice glyphs (music_mockup.py G_PULSE and the others), 8 x 8, '#' ink.
G_PULSE = ["........", ".####...", ".#..#...", ".#..#...", ".#..#..#", ".#..#..#", "##..####", "........"]
G_PULSE2 = ["........", ".##.....", ".##.....", ".##.....", ".##....#", ".##....#", "###.####", "........"]
G_WAVE = ["........", "..##....", ".#..#...", ".#..#...", "#....#.#", ".....#.#", "......#.", "........"]
G_NOISE = ["........", "#..#.#..", "..#...#.", ".#..#..#", "#.#..#..", "...#..#.", ".#.#...#", "........"]
G_PLAY = ["........", ".##.....", ".####...", ".######.", ".######.", ".####...", ".##.....", "........"]
G_ARROW = ["........", "..#.....", "..##....", "..###...", "..###...", "..##....", "..#.....", "........"]
G_Z = ["........", ".####...", "...#....", "..#.....", ".####...", "........", "........", "........"]
G_ZZ = ["........", "........", "........", "..###...", "....#...", "...#....", "..###...", "........"]
VOICES = [G_PULSE, G_PULSE2, G_WAVE, G_NOISE]


def blank(shade=LIGHT):
    return [[shade] * 8 for _ in range(8)]


def paint(tile, x0, y0, w, h, shade):
    """Fills a rectangle of an 8 x 8 tile, clipped to the tile."""
    for y in range(max(y0, 0), min(y0 + h, 8)):
        for x in range(max(x0, 0), min(x0 + w, 8)):
            tile[y][x] = shade
    return tile


def over(tile, picture, shade):
    """Draws a glyph picture's '#' pixels onto a tile."""
    for y, row in enumerate(picture):
        for x, ch in enumerate(row):
            if ch == "#":
                tile[y][x] = shade
    return tile


class Tiles:
    """The tileset as it grows: a tile is its 64 shades, and the same pixels are the same tile."""

    def __init__(self):
        self.pixels = []
        self.index = {}
        self.notes = []
        self.add(blank(), "blank")

    def add(self, tile, note):
        key = tuple(v for row in tile for v in row)
        if key not in self.index:
            self.index[key] = len(self.pixels)
            self.pixels.append(key)
            self.notes.append(note)
        return self.index[key]


# ---- the band view's roll: a cell is a step wide and an eighth of a row's 32 pixels tall -------

BG_PLAIN, BG_BEAT, BG_LIT = 0, 1, 2
BAND_CONTENTS = 17      # none; 16 note cells; a drum hit is a one-step pill on its lane, which the note cells hold

# A note cell: content 1 to 16 is 1 + kind * 4 + dim * 2 + q, where kind is body, start, end or
# single, dim a resting creature's note, and q (0 or 1) the note's 4-pixel level within the tile
# row. The band view shows eight pitch levels, so a pill four pixels tall always fits one tile.
PILL_KINDS = 4


def band_reaches():
    """The (bg, content) cells draw.ldh's band roll can ask for: every note kind at either level,
    pale or dim, on a plain or a beat cell. A drum hit is a one-step pill, so it is among them."""
    cells = set()
    for bg in range(2):
        cells.add((bg, 0))
        for q in range(2):
            for kind in range(PILL_KINDS):
                for dim in range(2):
                    cells.add((bg, 1 + kind * 4 + dim * 2 + q))
    return cells


def pill(tile, y0, h, ink, kind, ground, highlight):
    """A capsule of height h from row y0 across the tile, its ends rounded where `kind` starts or
    ends it, and a two-pixel highlight inside its left end."""
    start, end = kind in (1, 3), kind in (2, 3)
    paint(tile, 0, y0, 8, h, ink)
    if start:
        tile[y0][0] = ground
        tile[y0 + h - 1][0] = ground
        paint(tile, 1, y0 + 1, 2, 1, highlight)
    if end:
        tile[y0][7] = ground
        tile[y0 + h - 1][7] = ground
    return tile


def band_cell(bg, content):
    if 1 <= content <= 16 and (content - 1) & 2 and bg == BG_BEAT:
        bg = BG_PLAIN               # a resting creature's note loses the beat beside it, as the rule did
    tile = blank(MID if bg == BG_LIT else LIGHT)
    if bg == BG_BEAT:
        paint(tile, 0, 0, 1, 8, MID)
    if 1 <= content <= 16:
        c = content - 1
        kind, dim, q = c >> 2, (c >> 1) & 1, c & 1
        pill(tile, q * 4, 4, MID if dim else BLACK, kind, LIGHT, LIGHT if dim else MID)
    elif content >= 17:
        paint(tile, 2, 2, 4, 4, MID if content == 18 else BLACK)
    return tile


def barred(tile):
    """The same cell with the playhead's 2 px bar across its top: one tile a step, so a move is two cells."""
    out = [row[:] for row in tile]
    for y in range(2):
        for x in range(8):
            out[y][x] = DARK
    return out



# ---- the creature view's roll: a cell is a step wide and a note row tall ---------------------

CR_PLAIN, CR_TONIC, CR_LIT = 0, 1, 2
CR_PARTS = 5            # none; a note's start, body and end; a one-step note


def creature_cell(bg, beat, part):
    ground = LIGHT if bg == CR_PLAIN else MID
    tile = blank(ground)
    if part:
        kind = 1 if part == 1 else 0 if part == 2 else 2 if part == 3 else 3
        pill(tile, 1, 6, BLACK, kind, ground, MID)
    if beat:                      # after the pill, so a beat's bar runs unbroken through a note
        paint(tile, 0, 0, 1, 8, DARK)
    return tile


# ---- fonts -------------------------------------------------------------------------------------

LABEL_GLYPHS = "ABCDEFG#1234567"   # a note's octave runs 1 to 7: C1 is note 0, and the highest row is 81 semitones up
STYLES = [(DARK, LIGHT), (MID, BLACK), (LIGHT, BLACK)]   # a row's ground and ink: plain, tonic, picked


def read_yaff(path):
    """The glyphs of a .yaff as {char: rows of '@' and '.'}."""
    glyphs, key, rows = {}, None, []
    with open(path) as f:
        for line in f:
            line = line.rstrip("\n")
            if line.startswith("#") or line.startswith("name:"):
                continue
            if line and not line.startswith(" "):
                if key is not None:
                    glyphs[key] = rows
                head = line.rstrip(":")
                key = chr(int(head[2:], 16)) if head.startswith("u+") else head.strip("'")
                rows = []
            elif line.strip():
                rows.append(line.strip())
    if key is not None:
        glyphs[key] = rows
    return glyphs


def label_tile(glyphs, ch, left, ground, ink):
    tile = blank(ground)
    for y, row in enumerate(glyphs[ch]):
        for x, c in enumerate(row):
            if c == "@" and 0 <= left + x < 8:
                tile[y][left + x] = ink
    return tile


def label_run(glyphs, text, left, tiles):
    """A word of the labels font as pixels from `left`, light on the dark bar, cut into `tiles`
    tiles of 8 rows. The pen advances by each glyph's own width, as gbcli lays variable text."""
    cols = [BLACK] * (8 * tiles)
    rows = [list(cols) for _ in range(8)]
    x = left
    for ch in text:
        glyph = glyphs[ch]
        for y, row in enumerate(glyph):
            for dx, c in enumerate(row):
                if c == "@" and x + dx < 8 * tiles:
                    rows[y][x + dx] = LIGHT
        x += len(glyph[0])
    assert x <= 8 * tiles, (text, x, tiles)
    return [[row[8 * t:8 * t + 8] for row in rows] for t in range(tiles)]


def label_width(glyphs, text):
    return sum(len(glyphs[ch][0]) for ch in text)


def read_chars(stem):
    """(order, {char: (advance, pen_column)}) from the sheet's .chars.txt: the line after the
    comments is the glyph order (a space first), then one '@ advance pen_column' a glyph."""
    order, metrics = None, []
    with open(os.path.join(FONTS, stem + ".chars.txt")) as f:
        for line in f:
            line = line.rstrip("\n")
            if line.startswith("@ "):
                advance, pen = line[2:].split()
                metrics.append((float(advance), int(pen)))
            elif order is None and line.startswith(" "):
                order = line
    if order is None or len(metrics) != len(order):
        raise ValueError(f"{stem}.chars.txt: {len(metrics)} metric lines for its glyph order")
    return order, dict(zip(order, metrics))


class Face:
    """A tall face read from its sheet and metrics: its glyphs' ink around the pen, a run placed
    at the pens the advances carry, and the run cut into the 8-pixel columns the app draws."""

    def __init__(self, stem, cell):
        width, height, px = creature_art.read_png(os.path.join(FONTS, stem + ".png"))
        order, metrics = read_chars(stem)
        self.height = height
        self.rows = height // 8
        self.metrics, self.ink = {}, {}
        for i, ch in enumerate(order):
            advance, origin = metrics[ch]
            self.metrics[ch] = (advance, origin)
            self.ink[ch] = {(x - origin, y) for y in range(height) for x in range(cell)
                            if px[y * width + i * cell + x][:3] == INK}

    def place(self, text, x=0):
        """({(x, y)}, pen): the run's ink at the pen each glyph follows the last by, y down
        from the cell's top, and the pen after the last glyph."""
        pen, ink = float(x), set()
        for ch in text:
            at = math.floor(pen + 0.5)
            ink |= {(at + dx, y) for dx, y in self.ink[ch]}
            pen += self.metrics[ch][0]
        return ink, pen

    def compose(self, text, ink=LIGHT, ground=BLACK, x=0, first_col=0):
        """The run cut into 8-pixel columns from column `first_col` on, each a list of `rows`
        8-row tiles: `ink` on `ground`. Empty when the run draws nothing."""
        points, _ = self.place(text, x)
        last = max((px for px, _ in points), default=-1)
        if last < 0:
            return []
        n = -(-(last + 1) // 8)
        strip = [[ground] * (8 * n) for _ in range(self.height)]
        for px, y in points:
            strip[y][px] = ink
        return [[[row[8 * c:8 * c + 8] for row in strip[r * 8:(r + 1) * 8]]
                 for r in range(self.rows)] for c in range(first_col, n)]


def numeral_glyphs():
    """{digit: (top tile, bottom tile)}: the pattern number's digits in the 20 px face, each cut to
    one 8-pixel column and set flush right in it, so the string ends at the banner's right edge
    and its two cells hold 10 to 12. The 20 px face's digits are 7 or 8 pixels wide; the 24 px
    face's are 9 or 10."""
    face = Face("numerals-20", 16)
    out = {}
    for ch in NUMBERS:
        points = face.ink[ch]
        shift = 7 - max(x for x, _ in points)
        tiles = []
        for r in range(2):
            tiles.append([[LIGHT if (x - shift, r * 8 + y) in points else BLACK for x in range(8)]
                          for y in range(8)])
        out[ch] = tiles
    return out


def full_dot(size, shade):
    """A pattern dot filling one tile: the banner shows sixteen in two rows of six."""
    pad = (8 - size) // 2
    return paint(blank(BLACK), pad, pad, size, size, shade)


def frame_tiles(frame):
    """A 16 x 16 frame's four 8 x 8 tiles in reading order: top left, top right, bottom left,
    bottom right."""
    return [[frame[ty + y][tx:tx + 8] for y in range(8)]
            for ty in range(0, 16, 8) for tx in range(0, 16, 8)]



def build():
    t = Tiles()
    g = {}
    labels = read_yaff(os.path.join(FONTS, "labels.yaff"))

    reached = band_reaches()
    g["band"] = []
    for bg in range(2):
        for c in range(32):
            made = c < BAND_CONTENTS and (bg, c) in reached
            g["band"].append(t.add(band_cell(bg, c), f"band bg{bg} content{c}") if made else 0)
    g["creature"] = [t.add(creature_cell(bg, beat, p), f"creature bg{bg} beat{beat} part{p}") if p < CR_PARTS else 0
                     for bg in range(2) for beat in (0, 1) for p in range(8)]
    g["voice"] = [t.add(over(blank(), pic, DARK), "voice glyph") for pic in VOICES]
    for i in range(4):      # a roll's first cell shows its voice where no note is: content 28 to 31 of the plain row
        g["band"][28 + i] = g["voice"][i]
    # The playhead's 2 px bar, one tile a step: the first row's background under a DARK top two rows.
    # It is drawn over that cell's own content for the one tick the playhead is there (Ben accepted
    # the overlap), which is why one tile a background serves every step: the alternative, a barred
    # variant of every cell, was 30 tiles the scene does not have.
    g["bar_band"] = [t.add(barred(band_cell(bg, 0)), f"playhead bar band bg{bg}") for bg in (BG_PLAIN, BG_BEAT)]
    g["bar_creature"] = [t.add(barred(creature_cell(bg, beat, 0)), f"playhead bar creature bg{bg} beat{beat}")
                         for bg in (CR_PLAIN, CR_TONIC) for beat in (0, 1)]
    # The drum mode's playhead sits in a strip above the lanes: its 2 px bar is at the strip's
    # foot, beside the top lane rather than against the header.
    g["bar_bottom"] = t.add(paint(blank(), 0, 6, 8, 2, DARK), "playhead bar footer")
    g["pband"] = [g["bar_band"][(i >> 5) & 1] if i < 64 else 0 for i in range(64)]
    g["pcreature"] = [g["bar_creature"][(bg << 1) | beat] if bg < 2 else 0
                      for bg in range(2) for beat in (0, 1) for p in range(8)]
    g["head_voice"] = [t.add(over(blank(BLACK), pic, LIGHT), "header voice glyph") for pic in VOICES]
    g["cursor"] = t.add(paint(blank(), 6, 0, 2, 8, BLACK), "cursor bar")
    g["sleep"] = [t.add(over(blank(), G_Z, DARK), "z"), t.add(over(blank(), G_ZZ, DARK), "zz"),
                  t.add(paint(over(blank(), G_Z, DARK), 6, 0, 2, 8, BLACK), "z+cursor"),
                  t.add(paint(over(blank(), G_ZZ, DARK), 6, 0, 2, 8, BLACK), "zz+cursor")]
    g["label"] = [[t.add(label_tile(labels, ch, 3 if ch in "ABCDEFG" else 0, ground, ink), f"label style{s} {ch}")
                   for ch in " " + LABEL_GLYPHS] for s, (ground, ink) in enumerate(STYLES)]
    g["arrow"] = t.add(over(blank(), G_ARROW, BLACK), "arrow")
    g["dots"] = [t.add(full_dot(size, shade), f"dot{size}")
                 for size, shade in ((6, LIGHT), (4, MID), (2, MID))]   # shown, own, untouched
    mark = [[MID if ch == "#" else BLACK for ch in row] for row in ["........"] * 4 + G_PLAY + ["........"] * 4]
    g["play"] = (t.add(mark[:8], "play mark top"), t.add(mark[8:], "play mark bottom"))
    dim = [[DARK if ch == "#" else BLACK for ch in row] for row in ["........"] * 4 + G_PLAY + ["........"] * 4]
    g["play_dim"] = (t.add(dim[:8], "play mark dim top"), t.add(dim[8:], "play mark dim bottom"))
    g["markcur"] = t.add(paint(blank(BLACK), 3, 0, 2, 8, LIGHT), "play mark cursor")
    g["bar"] = t.add(blank(BLACK), "bar")
    g["ground"] = t.add(blank(LIGHT), "portrait paper")   # the blank tile: the portrait is on paper
    # The six drums' icons, from examples/music/art/drums.png (Ben's to retouch), four tiles each
    # in reading order. The lane's beat bars are the creature cells' (beat, no part), so no rule
    # tile is needed: the bars run unbroken through a lane's two rows.
    g["drum"] = [t.add(tile, f"drum {name} tile {j}")
                 for name, frame in zip(creature_art.DRUMS, creature_art.drum_frames(ART))
                 for j, tile in enumerate(frame_tiles(frame))]
    # The creature view's base octave, light on the dark header: OCT and one digit (1 to 7).
    g["oct"] = [t.add(tile, f"octave word {i}") for i, tile in enumerate(label_run(labels, "OCT", 0, 2))]
    g["octave"] = [t.add(label_run(labels, str(d), 0, 1)[0], f"base octave {d}") for d in range(1, 8)]

    # Two-row words in the 14 px face's shared glyph cells. A word at its face's pen positions
    # is cut into its own columns, and fifteen names that way are 178 tiles where the scene has
    # 45 for the whole name table (Stage is 244 of 247, 202 without names; 188 names and title
    # together refuse at 390), so a name keeps the shared cell. The 16 px face is out too: its
    # cells alone are 55.
    names = Face("names-14", 16)

    def word(s):
        out = []
        for ch in s:
            if ch == " ":
                out.append((g["bar"], g["bar"]))
                continue
            for col in names.compose(ch):
                out.append((t.add(col[0], f"name {s} top"), t.add(col[1], f"name {s} bottom")))
        return out

    g["words"] = [word(s) for s in [SONG_NAME] + CREATURE_NAMES]
    # One-row words in the labels face: the role from the header's x = ROLE_X, the costume after it.
    g["role"] = []
    for s in ROLES:
        n = -(-(ROLE_X % 8 + label_width(labels, s)) // 8)
        run = label_run(labels, s, ROLE_X % 8, n)
        g["role"].append([t.add(tile, f"role {s}") for tile in run])
    g["costume"] = []
    for s in COSTUMES:
        n = max(1, -(-(COSTUME_GAP + label_width(labels, s)) // 8))
        run = label_run(labels, s, COSTUME_GAP, n)
        g["costume"].append([t.add(tile, f"costume {s}") for tile in run])
    numerals = numeral_glyphs()
    g["numerals"] = []
    for d in NUMBERS:
        g["numerals"].append([t.add(tile, f"number {d}") for tile in numerals[d]])
    return t, g


# ---- the starting map: the band view with no notes ----------------------------------------------

def starting_map(g):
    """(legend, rows): 20 x 18 cells of the band view's fixed parts, a character each. The rows
    have no rules: a creature's last tile row is empty but for its beats, as the others."""
    legend = {".": 0, " ": 0, "#": g["bar"]}
    for beat in (0, 1):
        legend[" |"[beat]] = g["band"][beat << 5]
    for i, c in enumerate("pqwn"):
        legend[c] = g["voice"][i]
    rows = ["#" * 20] * 2
    for i in range(4):
        for ty in range(4):
            row = "...."
            for k in range(16):
                beat = 1 if k > 0 and k % 4 == 0 else 0
                if ty == 0 and k == 0:
                    row += "pqwn"[i]
                else:
                    row += " |"[beat]
            rows.append(row)
    return legend, rows


HEADER = """// Generated by scripts/music_ui.py from the mockup's rules and examples/music/fonts/; do not edit.
// One tileset holds the band view and the creature view (the scene's background tiles), so
// draw.ldh indexes it by tables: `K[id]` is a tile's kind, the other tables hold ids.
"""


def pixels_text(t):
    out = ["format gbcli-pixels 1", f"size {8 * len(t.pixels)} 8"]
    out += [f"color {i} {c}" for i, c in enumerate(["#ffffff", "#aaaaaa", "#555555", "#000000"])]
    for n, (key, note) in enumerate(zip(t.pixels, t.notes)):
        out += ["", f"# t{n:03d}: {note}", f"rows {8 * n} 0"]
        out += ["".join(str(v) for v in key[y * 8:(y + 1) * 8]) for y in range(8)]
    return "\n".join(out) + "\n"


WIDTH = 100     # `ldh fmt`'s line width: a list wraps where the next item would pass it


def wrapped(first, items, last):
    """`first` then `items` joined by ", " and wrapped as `ldh fmt` wraps a list, then `last`."""
    lines, line = [], first
    for n, item in enumerate(items):
        piece = item + ("," if n + 1 < len(items) else last)
        if len(line) + len(piece) + 1 > WIDTH and line.strip() not in ("", first.strip()):
            lines.append(line.rstrip())
            line = "  "
        line += piece + " "
    lines.append(line.rstrip())
    return "\n".join(lines)


def table(kind, name, values, note=""):
    head = f"let {name}: {kind}[{len(values)}] = [" + (f"   // {note}" if note else "")
    return head + "\n" + wrapped("  ", [str(v) for v in values], ",") + "\n]"


def flat(rows):
    return [v for row in rows for v in row]


def words_tables(g):
    """TOP and BOTTOM hold every two-row word's tiles; WORD_AT and WORD_LEN say where each word,
    the song's name first and then each creature's in the cast's order, starts and how long it is."""
    top, bottom, at, length = [], [], [], []
    for w in g["words"]:
        at.append(len(top))
        length.append(len(w))
        top += [a for a, _ in w]
        bottom += [b for _, b in w]
    return [table("u8", "TOP", top, "two-row words: each column's top tile, then"),
            table("u8", "BOTTOM", bottom, "its bottom tile"),
            table("u8", "WORD_AT", at, "where each word starts: the song's name, then each creature's, in the cast's order"),
            table("u8", "WORD_LEN", length, "and how many columns it has")]


def run_tables(name, runs, note):
    """One-row words: each run's tiles in one table, with where it starts and its length."""
    at, length = [], []
    for r in runs:
        at.append(sum(len(x) for x in runs[:len(at)]))
        length.append(len(r))
    return [table("u8", name.upper(), flat(runs), note),
            table("u8", name.upper() + "_AT", at), table("u8", name.upper() + "_LEN", length)]


def map_text(g):
    legend, rows = starting_map(g)
    chars = ", ".join(f"'{c}': t{v:03d}" for c, v in legend.items())
    return (f"map stage cell 8 ram legend {{ {chars} }} \"\"\"\n" + "\n".join(rows) + "\n\"\"\"")


def ldh_text(t, g):
    n = len(t.pixels)
    kinds = ", ".join(f"t{i:03d}" for i in range(n))
    legend_ids, start_rows = starting_map(g)
    out = [HEADER, f'tiles ui from "art/ui.pixels" ({kinds})', "",
           wrapped("let K = [", [f"ui.t{i:03d}" for i in range(n)], "]"), "",
           f"let CURSOR: u8 = {g['cursor']}                            // the picked row's 2-pixel bar, in the creature's last column",
           f"let ARROW: u8 = {g['arrow']}                             // the picked note's pointer, after its name",
           f"let PLAY: u8[2] = [{g['play'][0]}, {g['play'][1]}]                  // the banner's play mark, top and bottom: song mode",
           f"let PLAY_DIM: u8[2] = [{g['play_dim'][0]}, {g['play_dim'][1]}]                  // and pattern loop's, dim",
           f"let MARKCUR: u8 = {g['markcur']}                            // the play mark's cursor when it has the focus",
           f"let BAR: u8 = {g['bar']}                               // the banner's solid dark",
           f"let GROUND: u8 = {g['ground']}                            // the portrait's paper in the creature view",
           "",
           table("u8", "BAND", g["band"], "band view roll cell: (bg << 5) + content; bg plain, beat; contents 0 to 18, and 28 to 31 a row's voice glyph"),
           table("u8", "PBAND", g["pband"], "the first tile row's playhead: the bar over the step's background (plain, beat), 0 elsewhere"),
           table("u8", "CREATURE", g["creature"], "creature view roll cell: (bg << 4) + (beat << 3) + part; bg plain, tonic; parts 0 to 4"),
           table("u8", "PCREATURE", g["pcreature"], "the first note row's playhead: the bar over the step's background (plain, tonic, beat)"),
           table("u8", "HEAD_VOICE", g["head_voice"], "and light on the creature view's header"),
           table("u8", "SLEEP", g["sleep"], "Z, z, and each beside the cursor bar"),
           table("u8", "LABEL", flat(g["label"]), "note-name glyph: style * 16 + glyph (gap, A to G, #, 1 to 7); styles plain, tonic, picked"),
           table("u8", "OCT", g["oct"], "the word OCT, light on the dark header"),
           table("u8", "OCTAVE", g["octave"], "the base octave's digit, 1 to 7"),
           table("u8", "DOTS", g["dots"], "pattern dot: shown large, own medium, untouched small"),
           table("u8", "DRUM", g["drum"], "the six drums' icons, four tiles each in reading order: kick, snare, closed hat, open hat, tom, crash"),
           f"let DBAR: u8 = {g['bar_bottom']}                             // the drum mode's playhead: 2 px at the foot of the strip above its lanes",
           *words_tables(g),
           *run_tables("role", g["role"], "a row's role, a word of the labels face: LEAD, HARMONY, BASS, DRUMS"),
           *run_tables("costume", g["costume"], "a trick's costume, after the role, in the kernel's Trick order"),
           table("u8", "NUMERALS", flat(g["numerals"]), "pattern number: digit * 2 + (top, bottom), 0 to 9, one column each"),
           table("u8", "START", [legend_ids[c] for row in start_rows for c in row], "the starting map's tile ids, row by row: what the screen shows before the first drawing"),
           "",
           "// What the band view draws that never changes, so the first drawing writes only the song's.",
           map_text(g),
           ]
    return "\n".join(out) + "\n"


def files(out_dir):
    t, g = build()
    if len(t.pixels) > TILE_BUDGET:
        raise SystemExit(f"{len(t.pixels)} tiles; the scene has {TILE_BUDGET}")
    return {os.path.join(out_dir, "art", "ui.pixels"): pixels_text(t),
            os.path.join(out_dir, "ui.ldh"): ldh_text(t, g)}


def main(argv):
    if argv[:1] == ["count"]:
        t, g = build()
        print(len(t.pixels), "of", TILE_BUDGET)
        for note in sorted({n.split(" ")[0] for n in t.notes}):
            print(f"  {note}: {sum(1 for n in t.notes if n.split(' ')[0] == note)}")
        return 0
    if len(argv) == 2 and argv[0] in ("write", "check"):
        want = files(argv[1])
        if argv[0] == "write":
            for path, text in want.items():
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w") as f:
                    f.write(text)
            return 0
        stale = []
        for p, text in want.items():
            if not os.path.exists(p):
                stale.append(p)
                continue
            with open(p) as f:
                if f.read() != text:
                    stale.append(p)
        for path in stale:
            print(f"{path} is not what scripts/music_ui.py writes; run `write`", file=sys.stderr)
        return 1 if stale else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
