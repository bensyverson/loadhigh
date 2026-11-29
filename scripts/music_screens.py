"""The music app's other three screens' background tiles: a tileset, a starting map and the tables
the drawing indexes them by for each of the chooser, flair and the song's options, from the
mockup's rules, the real creatures' chooser pictures and examples/music/fonts/. The chooser and the
options start with the same 16 px SONG/BAND tab bar (the selected tab inverse), and flair with a
Back bar, all of them in the rows the old title banners used.

  python3 -I -B scripts/music_screens.py write OUT_DIR   writes OUT_DIR/art/{pick,flair,opts}.pixels and OUT_DIR/{pick,flair,opts}.ldh
  python3 -I -B scripts/music_screens.py check OUT_DIR   fails if a file differs from what write makes
  python3 -I -B scripts/music_screens.py count           prints each tileset's tiles against the 255 a scene holds

Each screen is a scene with a tileset of its own (project/design/04-semantics.md Revision 1930:
tilesets past 255 tiles in all are scoped to scenes, and a seamless change streams the new
scene's), so a tile two screens draw is made again in each. Identical tiles within one are one
tile. The starting map holds everything the screen never changes: the banner, the rules, the
dividers and the fixed words; the program's draw code writes the rest, a few cells a tick.
scripts/music_ui.py writes the band view's and the creature view's, which this reuses the
pictures of (the band's roll cells, the numerals, the voice glyphs).
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import creature_art  # noqa: E402
import music_ui as ui  # noqa: E402

ART = os.path.join(ui.ROOT, "examples", "music", "art")
BUDGET = 255            # a scene's 256 background tiles less the program's blank tile, which each tileset carries itself
LIGHT, MID, DARK, BLACK = ui.LIGHT, ui.MID, ui.DARK, ui.BLACK
KEYS = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]       # sequencer.keys
SCALES = ["MAJOR", "MINOR", "PENTA", "BLUES", "DORIAN", "PHRYGIAN", "LYDIAN",
          "MIXOLYDIAN", "AEOLIAN", "LOCRIAN", "HARMONIC MINOR"]      # sequencer.Scale's order
HATS = ["EIGHTH", "QUARTER", "HALF", "TRIANGLE", "SAW", "ROUND", "SQUARE", "HISS", "BUZZ"]
TRICKS = ["PLAIN", "ARP", "ECHO", "SWING", "BEND", "SYNC"]                        # sequencer.Trick
POOL = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789!$%&()*,-/:;<=>?@[]^`~"


def ink_run(glyphs, text, left, ground, ink, tiles=None):
    """A word of the labels face as 8-row tiles, tile-aligned from `left`, ink on ground."""
    width = left + ui.label_width(glyphs, text)
    n = tiles or max(1, -(-width // 8))
    assert width <= 8 * n, (text, width, n)
    rows = [[ground] * (8 * n) for _ in range(8)]
    x = left
    for ch in text:
        glyph = glyphs[ch]
        for y, row in enumerate(glyph):
            for dx, c in enumerate(row):
                if c == "@":
                    rows[y][x + dx] = ink
        x += len(glyph[0])
    return [[row[8 * t:8 * t + 8] for row in rows] for t in range(n)]


class Screen:
    """One screen's tileset and starting map, built by calls like the generators of music_ui."""

    def __init__(self, tag, tileset, mapname, name, cursor_x=6):
        self.tag, self.tileset, self.mapname, self.name = tag, tileset, mapname, name
        self.t = ui.Tiles()
        self.grid = [[0] * 20 for _ in range(18)]
        self.scalars = []          # (NAME, value, note)
        self.tables = []           # (NAME, values, note)
        self.labels = ui.read_yaff(os.path.join(ui.FONTS, "labels.yaff"))
        self.names = ui.sheet_glyphs("names-14", 16)
        self.bar = self.add(ui.blank(BLACK), "bar")
        self.rule = self.add(ui.paint(ui.blank(), 0, 7, 8, 1, MID), "rule")
        self.div = self.add(ui.paint(ui.blank(), 0, 0, 1, 8, DARK), "divider")
        self.divrule = self.add(ui.paint(ui.paint(ui.blank(), 0, 0, 1, 8, DARK), 0, 7, 8, 1, MID), "divider rule")
        cursor = ui.paint(ui.blank(), cursor_x, 0, 2, 8, BLACK)
        # A cursor at a row's divider carries its rule across the whole cell; one in the margin
        # stops short of the divider beside it.
        rule_w = 6 if cursor_x == 6 else 8
        self.cursor = self.add(cursor, "cursor bar")
        self.cursor_rule = self.add(ui.paint(ui.paint(ui.blank(), cursor_x, 0, 2, 8, BLACK), 0, 7, rule_w, 1, MID), "cursor bar rule")
        if tag != "O":                       # the options mark their choice by inverting it, so the mark is unused there
            self.mark = self.add(ui.paint(ui.paint(ui.blank(), 0, 1, 8, 2, BLACK), 0, 7, 8, 1, MID), "mark")
        else:
            self.mark = 0
        for name, v in [("CURSOR", self.cursor), ("CURSOR_RULE", self.cursor_rule), ("RULE", self.rule),
                        ("MARK", self.mark)]:
            if name != "MARK" or tag != "O":     # the options mark their choice by inverting it
                self.scalars.append((self.tag + "_" + name, v, ""))

    def add(self, tile, note):
        return self.t.add(tile, note)

    def put(self, x, y, id):
        self.grid[y][x] = id

    def run(self, tiles, x, y):
        for i, t in enumerate(tiles):
            self.put(x + i, y, t)

    def word(self, text, ground=LIGHT, ink=DARK, left=0):
        return [self.add(t, f"word {text}") for t in ink_run(self.labels, text, left, ground, ink)]

    def banner_word(self, text, x0, inverse=False, place=True):
        """A two-row word of the names face at pixel x0, light on the dark bar or its inverse; the
        tiles it takes, each column's top then bottom. `place` puts it in the starting map."""
        ink, ground = (DARK, LIGHT) if inverse else (LIGHT, BLACK)
        start, off = x0 // 8, x0 % 8
        cells, width = [], 0
        for ch in text:
            if ch == " ":
                width += 6
                continue
            cols = self.names[ch]
            cell = [[cols[x8 // 8][y // 8][y % 8][x8 % 8] for x8 in range(8 * len(cols))] for y in range(16)]
            inked = [c for c in range(8 * len(cols)) if any(cell[y][c] == LIGHT for y in range(16))]
            cells.append((cell, inked[0], inked[-1]))
            width += inked[-1] - inked[0] + 3
        width = width - 3 if cells else 0
        span = -(-(off + width) // 8)
        strip = [[ground] * (8 * span) for _ in range(16)]
        x = off
        for cell, left, right in cells:
            for c in range(left, right + 1):
                for y in range(16):
                    strip[y][x + c - left] = ink if cell[y][c] == LIGHT else ground
            x += right - left + 3
        ids = []
        for t in range(span):
            top = [row[8 * t:8 * t + 8] for row in strip[:8]]
            bottom = [row[8 * t:8 * t + 8] for row in strip[8:]]
            ids.append(self.add(top, f"tab {text} {'inverse' if inverse else 'plain'} {t} top"))
            ids.append(self.add(bottom, f"tab {text} {'inverse' if inverse else 'plain'} {t} bottom"))
            if place:
                self.put(start + t, 0, ids[-2])
                self.put(start + t, 1, ids[-1])
        return ids

    def tabs(self, selected):
        """The 16 px tab bar: SONG and BAND, half the bar each, the selected one inverse."""
        for x in range(20):
            for y in (0, 1):
                self.put(x, y, 0 if x // 10 == selected else self.bar)
        for i, text in enumerate(("SONG", "BAND")):
            for inverse in (False, True):
                ids = self.banner_word(text, 20 + 80 * i, inverse, place=(inverse == (i == selected)))
                self.table("TAB_" + text + ("_SEL" if inverse else ""), ids,
                           f"the {text.lower()} tab's word, each column's top then bottom")

    def back(self):
        """Flair's 16 px Back bar: its word, plain and inverse, at the left of the bar."""
        for x in range(20):
            for y in (0, 1):
                self.put(x, y, self.bar)
        for inverse in (False, True):
            ids = self.banner_word("BACK", 12, inverse, place=not inverse)
            self.table("BACK" + ("_SEL" if inverse else ""), ids,
                       "the Back bar's word, each column's top then bottom, focused or not")
        self.scalar("BACK_X", 1, "where the Back bar's word starts")

    def frame(self, dividers=True, bar_row=None, rows=4):
        """The banner's dark rows, and the four rows' rules: each row's bottom tile row, with a
        divider in its fifth column"""
        for x in range(20):
            for y in (0, 1):
                self.put(x, y, self.bar)
        for r in range(rows):
            for t in range(4):
                for x in range(20):
                    y = 2 + 4 * r + t
                    if r == bar_row and x >= 4:
                        continue
                    if x == 4 and dividers and r != bar_row:
                        self.put(x, y, self.divrule if t == 3 else self.div)
                    elif t == 3:
                        self.put(x, y, self.rule)

    def table(self, name, values, note=""):
        self.tables.append((self.tag + "_" + name, list(values), note))

    def scalar(self, name, value, note=""):
        self.scalars.append((self.tag + "_" + name, value, note))

    def words_table(self, name, texts, note, ink=DARK, left=0):
        """Tile-aligned one-row words in the labels face: every word's tiles together, where each
        starts, and how many tiles it has."""
        flat, at, length = [], [], []
        for s in texts:
            ts = self.word(s, ink=ink, left=left)
            at.append(len(flat))
            length.append(len(ts))
            flat += ts
        self.table(name, flat, note)
        self.table(name + "_AT", at)
        self.table(name + "_LEN", length)
        return length

    def numerals(self):
        """The pattern number at the banner's right, as in the band view: digit * 2 + (top,
        bottom), one column each, 0 to 9, so a two-digit number fits the banner's two cells."""
        cells = ui.numeral_glyphs()
        out = []
        for d in ui.NUMBERS:
            out += [self.add(tile, f"number {d}") for tile in cells[d]]
        self.table("NUMERALS", out, "pattern number: digit * 2 + (top, bottom), 0 to 9")
        self.scalar("BAR", self.bar, "")

    # ---- output ----------------------------------------------------------------------------

    def legend(self):
        chars, ids = {0: "."}, {}
        rows = []
        pool = iter(POOL)
        for row in self.grid:
            line = ""
            for id in row:
                if id not in chars:
                    chars[id] = next(pool)
                line += chars[id]
            rows.append(line)
        return chars, rows

    def pixels(self):
        return ui.pixels_text(self.t)

    def ldh(self):
        tag = self.tag.lower()
        n = len(self.t.pixels)
        kinds = ", ".join(f"{tag}{i:03d}" for i in range(n))
        chars, rows = self.legend()
        legend = ", ".join(f"'{c}': {tag}{id:03d}" for id, c in chars.items())
        out = [f"// Generated by scripts/music_screens.py from the mockup's rules, the chooser pictures in "
               f"examples/music/art and examples/music/fonts/; do not edit.\n"
               f"// {self.name}'s tileset, the map it starts with and the tables its drawing indexes them by.\n",
               f'tiles {self.tileset} from "art/{self.name}.pixels" ({kinds})', "",
               ui.wrapped(f"let K{self.tag} = [", [f"{self.tileset}.{tag}{i:03d}" for i in range(n)], "]"), ""]
        for name, value, note in self.scalars:
            out.append(f"let {name}: u8 = {value}" + (f"   // {note}" if note else ""))
        out.append("")
        for name, values, note in self.tables:
            out.append(ui.table("u8", name, values, note))
        out += ["", f"map {self.mapname} cell 8 ram legend {{ {legend} }} \"\"\"", *rows, '"""']
        return "\n".join(out) + "\n"


# ---- pictures ----------------------------------------------------------------------------------

def tile_of(rows, x0, y0, shade_of=lambda v: v):
    return [[shade_of(rows[y0 + y][x0 + x]) for x in range(8)] for y in range(8)]


def picture(path):
    w, h, px = creature_art.read_png(path)
    return [[creature_art.shade_of(px[y * w + x]) for x in range(w)] for y in range(h)]


def icon_tiles(s, rows, note):
    return [s.add(tile_of(rows, tx * 8, ty * 8), note) for ty in range(2) for tx in range(2)]


def canvas():
    return [[LIGHT] * 16 for _ in range(16)]


def sheet_ink(stem, cell):
    """{char: its cell's ink pixels in a tile-art sheet}, read from examples/music/fonts/."""
    width, height, px = creature_art.read_png(os.path.join(ui.FONTS, stem + ".png"))
    chars = open(os.path.join(ui.FONTS, stem + ".chars.txt")).read().splitlines()[-1]
    out = {}
    for i, ch in enumerate(chars):
        out[ch] = {(x, y) for y in range(height) for x in range(cell)
                   if px[y * width + i * cell + x][:3] == ui.INK}
    return out


def hero_block(s, ink, ch, cols, rows, pad_top, note):
    """A sheet glyph cut to a block of tiles, its ink centered across the block and `pad_top`
    pixels down, on paper; the ids, one column of rows at a time."""
    points = ink[ch]
    x0 = min(x for x, _ in points)
    y0 = min(y for _, y in points)
    left = (cols * 8 - (max(x for x, _ in points) + 1 - x0)) // 2
    assert left >= 0, (ch, cols)
    assert y0 - pad_top + rows * 8 >= max(y for _, y in points) + 1, (ch, rows)
    ids = []
    for c in range(cols):
        for r in range(rows):
            tile = ui.blank(LIGHT)
            for yy in range(8):
                for xx in range(8):
                    if (x0 + c * 8 + xx - left, y0 - pad_top + r * 8 + yy) in points:
                        tile[yy][xx] = BLACK
            ids.append(s.add(tile, f"{note} {ch} {c} {r}"))
    return ids


def rect(g, x, y, w, h, shade=BLACK):
    for yy in range(y, y + h):
        for xx in range(x, x + w):
            if 0 <= xx < 16 and 0 <= yy < 16:
                g[yy][xx] = shade
    return g


def hat_icon(kind):
    """A hat 16 pixels wide: the brim at the bottom, and a crown that is the hat's sound: a pulse's
    width is its duty (an eighth, a quarter, a half of the brim), a wave's shape its outline, and
    a noise's its height."""
    g = rect(canvas(), 1, 11, 14, 2)
    pulse = {"EIGHTH": 2, "QUARTER": 4, "HALF": 8}
    if kind in pulse:
        w = pulse[kind]
        rect(g, 8 - w // 2, 3, w, 8)
    elif kind == "TRIANGLE":
        for y in range(3, 11):
            rect(g, 8 - (y - 2), y, 2 * (y - 2), 1)
    elif kind == "SAW":
        for y in range(3, 11):
            rect(g, 3, y, y - 2, 1)
        rect(g, 3, 3, 1, 8)
    elif kind == "ROUND":
        for y, w in enumerate([4, 8, 10, 10, 12, 12, 12, 12]):
            rect(g, 8 - w // 2, 3 + y, w, 1)
    elif kind == "SQUARE":
        rect(g, 3, 3, 10, 8)
    elif kind == "HISS":
        for i in range(5):
            rect(g, 2 + 3 * i, 2 + (i & 1) * 2, 2, 9 - (i & 1) * 2)
    else:
        for i in range(5):
            rect(g, 2 + 3 * i, 7 + (i & 1), 2, 4 - (i & 1))
    return g


def trick_icon(kind):
    g = canvas()
    if kind == "PLAIN":
        rect(g, 4, 8, 8, 1, MID)
    elif kind == "ARP":                      # sunglasses
        rect(g, 1, 5, 6, 4)
        rect(g, 9, 5, 6, 4)
        rect(g, 6, 5, 4, 1)
        rect(g, 2, 6, 2, 1, MID)
        rect(g, 10, 6, 2, 1, MID)
    elif kind == "ECHO":                     # headphones
        rect(g, 4, 2, 8, 1)
        rect(g, 3, 3, 1, 6)
        rect(g, 12, 3, 1, 6)
        rect(g, 1, 8, 4, 6)
        rect(g, 11, 8, 4, 6)
    elif kind == "SWING":                    # bow tie
        for x in range(6):
            rect(g, 1 + x, 7 - (x + 1) // 2 - 1, 1, 2 * ((x + 1) // 2) + 4)
            rect(g, 14 - x, 7 - (x + 1) // 2 - 1, 1, 2 * ((x + 1) // 2) + 4)
        rect(g, 7, 6, 2, 4, DARK)
    elif kind == "BEND":                     # feather
        for i in range(10):
            rect(g, 3 + i, 12 - i, 2, 2)
        rect(g, 5, 8, 4, 1, MID)
        rect(g, 7, 6, 3, 1, MID)
    else:                                    # eye patch
        rect(g, 0, 4, 16, 1)
        rect(g, 5, 5, 6, 6)
        rect(g, 6, 4, 4, 8)
    return g


# ---- the chooser -------------------------------------------------------------------------------

CAST = creature_art.ROSTER
NAMES = ui.CREATURE_NAMES


def chooser():
    s = Screen("P", "ptiles", "chmap", "pick")
    s.frame()
    s.tabs(1)
    voices = [s.add(ui.over(ui.blank(), pic, DARK), "voice glyph") for pic in ui.VOICES]
    xs = []
    for r, role in enumerate(ui.ROLES):
        y0 = 2 + 4 * r
        s.put(5, y0, voices[r])
        ts = s.word(role, ink=BLACK, left=2)
        s.run(ts, 6, y0)
        xs.append(6 + len(ts))
    s.table("NAME_X", xs, "where each row's creature name starts: after its voice glyph and role")
    length = s.words_table("NAME", NAMES, "a creature's name in the labels face, in the cast's order", left=2)
    assert all(x + max(length[a:b]) <= 20 for x, (a, b) in zip(xs, [(0, 5), (0, 5), (5, 10), (10, 15)])), xs
    assert max(length) <= 7, length
    cands = []
    for name in CAST:
        pic = picture(os.path.join(ART, f"{name}-chooser.png"))
        cands += icon_tiles(s, pic, f"candidate {name}")
    s.table("CAND", cands, "a candidate's 16 x 16 picture: creature * 4 + (top left, top right, bottom left, bottom right)")
    return s


# ---- flair -------------------------------------------------------------------------------------

def flair():
    s = Screen("F", "ftiles", "flmap", "flair")
    s.frame(bar_row=2, rows=3)
    s.back()
    s.numerals()
    voices = [s.add(ui.over(ui.blank(), pic, DARK), "voice glyph") for pic in ui.VOICES]
    s.table("VOICE", voices, "a row's voice glyph, the bar's first cell")
    hat_len = s.words_table("HATNAME", HATS, "a hat's name, the pulse's three, the wave's four and the noise's two", left=3)
    trick_len = s.words_table("TRICKNAME", TRICKS, "a trick's name, in the kernel's Trick order", left=3)
    hat_word = s.word("HAT", ink=BLACK)
    trick_word = s.word("TRICK", ink=BLACK)
    bar_word = s.word("BAR", ink=BLACK)
    for r, word in [(0, hat_word), (1, trick_word)]:
        s.run(word, 5, 2 + 4 * r)
    s.run(bar_word, 1, 2 + 4 * 2 + 1)
    s.scalar("HAT_X", 5 + len(hat_word), "where the hat's name starts")
    s.scalar("TRICK_X", 5 + len(trick_word), "and the trick's")
    assert s.tables[-1] and 5 + len(hat_word) + max(hat_len) <= 20
    assert 5 + len(trick_word) + max(trick_len) <= 20
    hats = [t for kind in HATS for t in icon_tiles(s, hat_icon(kind), f"hat {kind}")]
    s.table("HAT", hats, "a hat's icon: hat * 4 + (top left, top right, bottom left, bottom right)")
    tricks = [t for kind in TRICKS for t in icon_tiles(s, trick_icon(kind), f"trick {kind}")]
    s.table("TRICK", tricks, "a trick's icon, likewise")
    # The bar: the band view's roll cells with no tint, drawn as the band's `bc` indexes them.
    reached = ui.band_reaches()
    band = []
    for c in range(32):
        made = c < ui.BAND_CONTENTS and (0, c) in reached
        band.append(s.add(ui.band_cell(0, c), f"band content{c}") if made else 0)
    for i in range(4):
        band[28 + i] = voices[i]
    s.table("BAND", band, "the bar's roll cell: (bg << 5) + content, as the band view's, with no tint")
    return s


# ---- song options ------------------------------------------------------------------------------

# The heroes, at 16 px: a 32 px set is 210 tiles and put ROM0's plan 48 bytes over (16,432 of
# 16,384), so the playtest's fallback is built: the pattern number's 20 px Jersey face, the slot's
# number, the key's letter, the scale's size and the tempo's three digits, all from the same ten.
HERO_DIGITS = "0123456789"      # the slot's 1 to 3, a scale's 5 to 7, and a tempo's digits
HERO_LETTERS = "ABCDEFG"


def options():
    s = Screen("O", "otiles", "opmap", "opts", cursor_x=0)
    s.frame()
    s.tabs(0)
    s.scalar("DIV", s.div, "a row's divider, where the focused row's cursor sits")
    s.scalar("DIVRULE", s.divrule, "the divider where a row's bottom rule meets it")
    song = s.word("SONG", ink=BLACK)
    s.run(song, 5, 2)
    s.scalar("SLOT_X", 5 + len(song), "where the slot's number is, in the first row's title")
    of = s.word(" OF 3", ink=BLACK)
    s.run(of, 6 + len(song), 2)
    key = s.word("KEY", ink=BLACK)
    s.run(key, 5, 6)
    s.scalar("KEY_X", 6 + len(key), "where the key's name starts, a tile past its label")
    scale = s.word("SCALE", ink=BLACK)
    s.run(scale, 5, 10)
    scale_x = 5 + len(scale)
    s.scalar("SCALE_X", scale_x, "where the scale's name starts")
    tempo = s.word("TEMPO", ink=BLACK)
    s.run(tempo, 5, 14)
    snail = s.word("SNAIL", ink=DARK)
    hare = s.word("HARE", ink=DARK)
    s.run(snail, 5, 17)
    s.run(hare, 20 - len(hare), 17)
    # Values: a one-tile word each for the picker's cells, plain and selected.
    def cell(text, selected):
        ground, ink = (BLACK, LIGHT) if selected else (LIGHT, DARK)
        left = 1 if text == "#" else 0
        return s.add(ink_run(s.labels, text, left, ground, ink, 1)[0], f"picker {text} {'on' if selected else 'off'}")
    s.table("KEYCELL", [cell("#" if "#" in k else k, sel) for sel in (False, True) for k in KEYS],
            "a key's picker cell: selected * 12 + key")
    s.table("SLOTCELL", [cell(str(n), sel) for sel in (False, True) for n in range(1, 4)],
            "a slot's picker cell: selected * 3 + slot")
    sl = s.words_table("SCALENAME", SCALES, "a scale's full name, in sequencer.Scale's order")
    assert max(sl) <= 9 and scale_x + max(sl) <= 20, (sl, scale_x)   # the longest is HARMONIC MINOR
    # The key's name is seen in its hero letter and the picker: drawn from the picker's own plain
    # cells (the letter, and the sharp's sign row beside it), so it costs no tile of its own.
    s.table("KEYNAT", [KEYS.index(k[0]) for k in KEYS],
            "a key's natural letter: the index of its plain picker cell, which the row's name is")
    s.table("KEYSHARP", [1 if "#" in k else 0 for k in KEYS], "1 for a key with a sharp sign")
    # The heroes: 16 px glyphs, each a block of one tile column of two rows.
    ink = sheet_ink("numerals-20", 16)
    hero = []
    for ch in HERO_DIGITS:
        hero += hero_block(s, ink, ch, 1, 2, 2, "hero digit")
    for ch in HERO_LETTERS:
        hero += hero_block(s, ink, ch, 1, 2, 2, "hero letter")
    s.table("HERO", hero, "a hero's 16 px glyph: glyph * 2 + (top, bottom)")
    s.table("KEYHERO", [len(HERO_DIGITS) + HERO_LETTERS.index(k[0]) for k in KEYS],
            "a key's hero letter: its glyph number in HERO")
    inn = s.add(ui.paint(ui.blank(), 1, 1, 6, 7, BLACK), "scale step in")
    out = s.add(ui.paint(ui.blank(), 1, 5, 6, 3, MID), "scale step out")
    s.scalar("STEP_IN", inn)
    s.scalar("STEP_OUT", out)
    full = s.add(ui.paint(ui.blank(), 0, 3, 8, 2, BLACK), "slider filled")
    empty = s.add(ui.paint(ui.blank(), 0, 3, 8, 2, MID), "slider empty")
    thumb = s.add(ui.paint(ui.blank(), 2, 0, 4, 8, BLACK), "slider thumb")
    s.scalar("SLIDE_FULL", full)
    s.scalar("SLIDE_EMPTY", empty)
    s.scalar("SLIDE_THUMB", thumb)
    return s


SCREENS = [chooser, flair, options]


def files(out_dir):
    out = {}
    for make in SCREENS:
        s = make()
        n = len(s.t.pixels)
        if n > BUDGET:
            raise SystemExit(f"{s.name}: {n} tiles; a scene holds {BUDGET}")
        out[os.path.join(out_dir, "art", s.name + ".pixels")] = s.pixels()
        out[os.path.join(out_dir, s.name + ".ldh")] = s.ldh()
    return out


def main(argv):
    if argv[:1] == ["count"]:
        for make in SCREENS:
            s = make()
            print(f"{s.name}: {len(s.t.pixels)} of {BUDGET}")
            for note in sorted({n.split(" ")[0] for n in s.t.notes}):
                print(f"  {note}: {sum(1 for n in s.t.notes if n.split(' ')[0] == note)}")
        return 0
    if len(argv) == 2 and argv[0] in ("write", "check"):
        want = files(argv[1])
        if argv[0] == "write":
            for path, text in want.items():
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "w") as f:
                    f.write(text)
            return 0
        stale = [p for p, text in want.items() if not os.path.exists(p) or open(p).read() != text]
        for path in stale:
            print(f"{path} is not what scripts/music_screens.py writes; run `write`", file=sys.stderr)
        return 1 if stale else 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
