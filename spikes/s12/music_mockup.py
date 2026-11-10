"""Draws the music app's placeholder creatures and mockup screens (spike S12).

Usage: python3 -B spikes/s12/music_mockup.py screens OUTDIR   one .pen subtree per screen, as JSON,
                                                             for `woodcase add` or `woodcase replace`
       python3 -B spikes/s12/music_mockup.py sprites OUTDIR   the band's 32 x 32 creatures as text grids

Units are Game Boy pixels: each screen is 160 x 144. Shades are 0 (lightest) to 3; in a screen they
are the variables s0 to s3, and in a sprite grid a digit, with `.` for a transparent pixel.
The creatures are built from ellipses and are placeholders for drawn art.
"""
import json
import sys

SH = ["$s0", "$s1", "$s2", "$s3"]
NUM = "Jersey 25"
NAME = "Pixelify Sans"
TINY = "Tiny5"


class Spr:
    """A square pixel grid drawn with shapes given in 32-space, at scale k."""

    def __init__(self, n=32):
        self.n = n
        self.k = n / 32
        self.g = [[None] * n for _ in range(n)]

    def ell(self, cx, cy, rx, ry, sh):
        for y in range(self.n):
            for x in range(self.n):
                X, Y = (x + 0.5) / self.k, (y + 0.5) / self.k
                if ((X - cx) / rx) ** 2 + ((Y - cy) / ry) ** 2 <= 1:
                    self.g[y][x] = sh

    def tri(self, a, b, c, sh):
        def side(p, q, r):
            return (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
        for y in range(self.n):
            for x in range(self.n):
                P = ((x + 0.5) / self.k, (y + 0.5) / self.k)
                d = [side(a, b, P), side(b, c, P), side(c, a, P)]
                if all(v >= 0 for v in d) or all(v <= 0 for v in d):
                    self.g[y][x] = sh

    def rect(self, x0, y0, x1, y1, sh):
        for y in range(int(y0 * self.k), max(int(y1 * self.k), int(y0 * self.k) + 1)):
            for x in range(int(x0 * self.k), max(int(x1 * self.k), int(x0 * self.k) + 1)):
                if 0 <= x < self.n and 0 <= y < self.n:
                    self.g[y][x] = sh

    def px(self, X, Y, sh):
        x, y = int(X * self.k), int(Y * self.k)
        if 0 <= x < self.n and 0 <= y < self.n:
            self.g[y][x] = sh

    def outline(self):
        n, g = self.n, self.g
        edge = []
        for y in range(n):
            for x in range(n):
                if g[y][x] is None:
                    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                        xx, yy = x + dx, y + dy
                        if 0 <= xx < n and 0 <= yy < n and g[yy][xx] is not None:
                            edge.append((x, y))
                            break
        for x, y in edge:
            g[y][x] = 3

    def eyes(self, xs, y, shine=True):
        for X in xs:
            self.rect(X, y, X + 2, y + 3, 3)
            if shine and self.k == 1:
                self.px(X, y, 0)

    def node(self, name, x, y):
        kids = []
        for sh in range(4):
            d = []
            for yy in range(self.n):
                xx = 0
                while xx < self.n:
                    if self.g[yy][xx] == sh:
                        x0 = xx
                        while xx < self.n and self.g[yy][xx] == sh:
                            xx += 1
                        d.append(f"M{x0} {yy}h{xx - x0}v1h-{xx - x0}z")
                    else:
                        xx += 1
            if d:
                kids.append({"type": "path", "name": f"Shade {sh}", "x": 0, "y": 0, "width": self.n,
                             "height": self.n, "viewBox": [0, 0, self.n, self.n],
                             "geometry": "".join(d), "fill": SH[sh]})
        return {"type": "frame", "name": name, "layout": "none", "x": x, "y": y,
                "width": self.n, "height": self.n, "children": kids}


def shades(s, xs, y):
    s.rect(xs[0] - 2, y - 1, xs[1] + 4, y + 3, 3)
    s.rect(xs[0] + 3, y + 1, xs[1] - 1, y + 3, None if False else 3)
    s.px(xs[0] - 1, y, 1)
    s.px(xs[1], y, 1)


def tophat(s, top, crown=8):
    a, b = 16 - crown / 2, 16 + crown / 2
    s.rect(a, max(top - 6, 0), b, top, 3)
    s.rect(8, top - 1, 24, top + 1, 3)
    s.rect(a, top - 3, b, top - 2, 1)


def crown_of(costume):
    for c in costume:
        if c.startswith("hat"):
            return int(c[3:] or 8)
    return None


def bunny(s, costume=()):
    s.ell(12, 9, 2.6, 6.5, 0); s.ell(20, 9, 2.6, 6.5, 0)
    s.ell(16, 27, 6, 4, 0)
    s.ell(16, 20, 8, 6.5, 0)
    s.ell(11, 30, 2.5, 1.2, 0); s.ell(21, 30, 2.5, 1.2, 0)
    s.outline()
    s.rect(12, 5, 13, 12, 2); s.rect(20, 5, 21, 12, 2)
    s.px(10, 22, 1); s.px(11, 22, 1); s.px(21, 22, 1); s.px(22, 22, 1)
    s.px(16, 22, 2)
    _face(s, (12, 19), 19, 12, costume)


def cat(s, costume=()):
    s.tri((8, 15), (9, 7), (15, 12), 1); s.tri((24, 15), (23, 7), (17, 12), 1)
    s.ell(24, 26, 4, 2, 1)
    s.ell(16, 27, 6.5, 4, 1)
    s.ell(16, 19, 9, 6.5, 1)
    s.outline()
    s.rect(15, 13, 17, 15, 2); s.rect(12, 14, 13, 15, 2); s.rect(19, 14, 20, 15, 2)
    s.px(16, 22, 3); s.px(15, 23, 2); s.px(17, 23, 2)
    s.ell(16, 28, 3, 2.5, 0)
    _face(s, (11, 20), 19, 12, costume)


def frog(s, costume=()):
    s.ell(10, 14, 4, 4, 1); s.ell(22, 14, 4, 4, 1)
    s.ell(16, 27, 8, 4, 1)
    s.ell(16, 20, 10.5, 6, 1)
    s.ell(8, 30, 3, 1.2, 1); s.ell(24, 30, 3, 1.2, 1)
    s.outline()
    s.rect(11, 23, 22, 24, 3)
    s.px(10, 22, 3); s.px(22, 22, 3)
    s.ell(16, 28, 4.5, 2.5, 0)
    s.px(7, 21, 2); s.px(8, 21, 2); s.px(24, 21, 2); s.px(25, 21, 2)
    _face(s, (9, 21), 13, 11, costume)


def chick(s, costume=()):
    s.ell(16, 24, 8, 6.5, 0)
    s.ell(16, 16, 6.5, 6, 0)
    s.tri((15, 8), (17, 8), (16, 12), 0)
    s.outline()
    s.rect(15, 17, 18, 19, 2)
    s.ell(9, 25, 2, 3, 1); s.ell(23, 25, 2, 3, 1)
    s.px(13, 31, 2); s.px(19, 31, 2)
    _face(s, (12, 19), 14, 10, costume)


def alien(s, costume=()):
    s.rect(11, 3, 12, 8, 2); s.rect(21, 3, 22, 8, 2)
    s.ell(11.5, 3, 1.6, 1.6, 2); s.ell(21.5, 3, 1.6, 1.6, 2)
    s.ell(16, 27, 5, 4, 2)
    s.ell(16, 16, 9.5, 8.5, 1)
    s.outline()
    s.ell(12, 16, 2.6, 3.4, 3); s.ell(20, 16, 2.6, 3.4, 3)
    s.px(11, 14, 0); s.px(19, 14, 0)
    s.rect(15, 22, 18, 23, 3)
    if "shades" in costume:
        shades(s, (11, 19), 15)
    if crown_of(costume):
        tophat(s, 8, crown_of(costume))


def bear(s, costume=(), fur=2, patch=None):
    s.ell(7, 6, 3.6, 3.6, fur if patch is None else patch); s.ell(25, 6, 3.6, 3.6, fur if patch is None else patch)
    s.ell(16, 24, 13.5, 7.5, fur)
    s.ell(16, 13, 10.5, 9, fur)
    s.outline()
    s.ell(16, 25, 7.5, 5, 0 if fur else 1)
    if fur:
        s.ell(16, 14, 7.5, 5.5, 1)
    s.ell(16, 17, 4.5, 3.2, 0)
    s.rect(15, 15, 18, 17, 3); s.px(16, 18, 3)
    if patch is not None:
        s.ell(11.5, 12, 2.6, 3, patch); s.ell(21.5, 12, 2.6, 3, patch)
        s.px(11, 11, 0); s.px(21, 11, 0)
        if "shades" in costume:
            shades(s, (10, 20), 11)
        if crown_of(costume):
            tophat(s, 4, crown_of(costume))
    else:
        _face(s, (11, 19), 11, 5, costume)


def panda(s, costume=()):
    bear(s, costume, fur=0, patch=3)


def elephant(s, costume=()):
    s.ell(4.5, 13, 4, 7.5, 1); s.ell(27.5, 13, 4, 7.5, 1)
    s.ell(16, 24, 12, 7.5, 1)
    s.ell(16, 13, 9.5, 9, 1)
    s.outline()
    s.rect(4, 9, 6, 17, 2); s.rect(27, 9, 29, 17, 2)
    s.rect(13, 16, 14, 27, 3); s.rect(19, 16, 20, 27, 3)
    s.rect(14, 16, 19, 28, 1); s.rect(13, 27, 20, 28, 3)
    s.rect(14, 19, 19, 20, 2); s.rect(14, 22, 19, 23, 2); s.rect(14, 25, 19, 26, 2)
    s.rect(10, 19, 12, 21, 0); s.rect(21, 19, 23, 21, 0)
    _face(s, (10, 21), 11, 4, costume)


def hippo(s, costume=()):
    s.ell(8, 6, 2.5, 2.5, 2); s.ell(24, 6, 2.5, 2.5, 2)
    s.ell(16, 25, 13.5, 6.5, 2)
    s.ell(16, 11, 9, 6.5, 2)
    s.ell(16, 18, 12, 6, 2)
    s.outline()
    s.ell(16, 19, 10, 4, 1)
    s.rect(12, 17, 14, 19, 3); s.rect(19, 17, 21, 19, 3)
    s.rect(11, 22, 13, 24, 0); s.rect(20, 22, 22, 24, 0)
    _face(s, (11, 20), 9, 4, costume)


def ghost(s, costume=()):
    s.ell(16, 14, 11, 11, 0)
    s.rect(5, 14, 27, 27, 0)
    s.ell(8, 27, 3, 3, 0); s.ell(16, 27, 3.5, 3, 0); s.ell(24, 27, 3, 3, 0)
    s.outline()
    s.ell(16, 20, 2, 2.5, 3)
    s.px(9, 17, 1); s.px(10, 17, 1); s.px(22, 17, 1); s.px(23, 17, 1)
    _face(s, (11, 20), 12, 3, costume)


def _face(s, xs, y, top, costume):
    s.eyes(xs, y)
    if "shades" in costume:
        shades(s, xs, y)
    if crown_of(costume):
        tophat(s, top, crown_of(costume))


# The open mouth of a creature that is sounding a note: an ellipse (cx, cy, rx, ry) in 32-space.
MOUTH = {"frog": (16, 24.5, 3.5, 2.5), "bunny": (16, 23.5, 1.6, 1.6), "cat": (16, 23.5, 1.6, 1.6),
         "bear": (16, 20, 2.2, 1.6), "chick": (16, 19, 2, 2)}


def draw(fn, n=32, costume=()):
    s = Spr(n)
    fn(s, costume)
    if "sing" in costume:
        if fn.__name__ in MOUTH:
            s.ell(*MOUTH[fn.__name__], 3)
        elif fn is elephant:
            s.rect(10, 11, 12, 13, 1); s.rect(21, 11, 23, 13, 1)
    return s


def creature(fn, name, x, y, n=32, costume=()):
    return draw(fn, n, costume).node(name, x, y)


def glyph(rows, name, x, y, sh=3):
    d = []
    for yy, row in enumerate(rows):
        for xx, ch in enumerate(row):
            if ch == "#":
                d.append(f"M{xx} {yy}h1v1h-1z")
    return {"type": "path", "name": name, "x": x, "y": y, "width": 8, "height": 8,
            "viewBox": [0, 0, 8, 8], "geometry": "".join(d), "fill": SH[sh]}


G_PULSE = ["........", ".####...", ".#..#...", ".#..#...", ".#..#..#", ".#..#..#", "##..####", "........"]
G_PULSE2 = ["........", ".##.....", ".##.....", ".##.....", ".##....#", ".##....#", "###.####", "........"]
G_WAVE = ["........", "..##....", ".#..#...", ".#..#...", "#....#.#", ".....#.#", "......#.", "........"]
G_NOISE = ["........", "#..#.#..", "..#...#.", ".#..#..#", "#.#..#..", "...#..#.", ".#.#...#", "........"]
G_PLAY = ["........", ".##.....", ".####...", ".######.", ".######.", ".####...", ".##.....", "........"]
G_ARROW = ["........", "..#.....", "..##....", "..###...", "..###...", "..##....", "..#.....", "........"]


def R(name, x, y, w, h, sh, **kw):
    n = {"type": "rectangle", "name": name, "x": x, "y": y, "width": w, "height": h, "fill": SH[sh]}
    n.update(kw)
    return n


def T(name, x, y, s, size, sh, font=TINY, **kw):
    n = {"type": "text", "name": name, "x": x, "y": y, "content": s, "fontFamily": font,
         "fontSize": size, "fill": SH[sh]}
    n.update(kw)
    return n


def F(name, x, y, w, h, kids, **kw):
    n = {"type": "frame", "name": name, "layout": "none", "x": x, "y": y, "width": w, "height": h,
         "clip": True, "children": kids}
    n.update(kw)
    return n


def screen(name, kids):
    return {"type": "frame", "name": name, "layout": "none", "width": 160, "height": 144,
            "clip": True, "fill": SH[0], "children": kids}


# The song: (step, pitch 0..13, length) per creature; drums use lanes 0..2.
LEAD = [(0, 9, 2), (2, 11, 1), (3, 9, 1), (4, 7, 2), (6, 9, 2), (8, 11, 2), (10, 12, 1), (11, 11, 1), (12, 9, 3)]
HARM = [(0, 4, 4), (4, 5, 4), (8, 6, 4), (12, 4, 4)]
BASS = [(0, 0, 3), (4, 0, 1), (6, 3, 2), (8, 2, 3), (12, 0, 2), (14, 3, 2)]
DRUM = [(s, 0, 1) for s in (0, 6, 8, 14)] + [(s, 1, 1) for s in (4, 12)] + [(s, 2, 1) for s in range(2, 16, 4)]
PLAYHEAD = 6
PATTERN = "03"
BAND = [("Lead", frog, "FROGGY", G_PULSE, LEAD, ("shades",)), ("Harmony", bunny, "BUN", G_PULSE2, HARM, ()),
        ("Bass", bear, "MOSS", G_WAVE, BASS, ("hat8",)), ("Drums", elephant, "TUSK", G_NOISE, DRUM, ())]


def pattern_dots(x, y, current=2, touched=4, total=8):
    kids = []
    for i in range(total):
        if i == current:
            kids.append(R(f"Dot {i + 1}", x + i * 8, y, 6, 6, 0))
        elif i < touched:
            kids.append(R(f"Dot {i + 1}", x + i * 8 + 1, y + 1, 4, 4, 1))
        else:
            kids.append(R(f"Dot {i + 1}", x + i * 8 + 2, y + 2, 2, 2, 2))
    return kids


def band_view():
    head = [R("Bar", 0, 0, 160, 16, 3),
            T("Pattern", 3, -4, PATTERN, 24, 0, NUM),
            T("Key", 36, 1, "C MAJOR", 8, 1),
            T("Tempo", 132, 1, "120", 8, 1),
            glyph(G_PLAY, "Playing", 120, 0, 1)] + pattern_dots(36, 9)
    kids = [F("Header", 0, 0, 160, 16, head)]
    for i, (role, fn, nm, gl, notes, costume) in enumerate(BAND):
        y = 16 + 32 * i
        selected, muted = i == 0, i == 1
        row = []
        if selected:
            row.append(R("Selected", 0, 0, 32, 32, 1))
        row.append(creature(fn, nm.title(), 0, 0, costume=costume))
        roll = [R("Playhead", PLAYHEAD * 8, 0, 8, 32, 1), glyph(gl, "Voice", 2, 1, 2)]
        roll += [R(f"Beat {b}", b * 32, 0, 1, 32, 1) for b in range(1, 4)]
        for j, (st, p, ln) in enumerate(notes):
            if role == "Drums":
                roll.append(R(f"Hit {j}", st * 8 + 2, 23 - p * 8, 4, 4, 3))
            else:
                roll.append(R(f"Note {j}", st * 8, 2 + (13 - p) * 2, ln * 8 - 1, 2, 1 if muted else 3))
        roll.append(R("Rule", 0, 31, 128, 1, 1))
        if muted:
            row.append(T("Asleep", 25, 0, "Z", 8, 2))
            row.append(T("Asleep 2", 28, 6, "z", 8, 2))
        row.append(F("Roll", 32, 0, 128, 32, roll))
        if selected:
            row.append(R("Cursor", 31, 0, 2, 32, 3))
        kids.append(F(role, 0, y, 160, 32, row))
    return screen("Band View", kids)


SOLFA = ["DO", "RE", "MI", "FA", "SO", "LA", "TI"]


def creature_view():
    sel = 9
    head = [R("Portrait Ground", 0, 0, 32, 32, 1),
            creature(frog, "Froggy", 0, 0, costume=("shades",)),
            T("Name", 36, -2, "FROGGY", 16, 3, NAME, fontWeight="700"),
            glyph(G_PULSE, "Voice", 36, 18, 3),
            T("Role", 46, 19, "LEAD", 8, 2),
            T("Costume", 70, 19, "+ARP", 8, 2),
            R("Pattern Ground", 128, 0, 32, 32, 3),
            T("Pattern", 128, -4, PATTERN, 32, 0, NUM, width=32, textGrowth="fixed-width", textAlign="center"),
            R("Rule", 0, 31, 128, 1, 3)]
    kids = [F("Header", 0, 0, 160, 32, head)]
    keys, grid = [], []
    for r in range(14):
        p = 13 - r
        y = r * 8
        tonic = p % 7 == 0
        if p == sel:
            keys.append(R(f"Key {p} Ground", 0, y, 32, 8, 3))
            keys.append(glyph(G_ARROW, "Arrow", 22, y, 0))
        elif tonic:
            keys.append(R(f"Key {p} Ground", 0, y, 32, 8, 1))
        keys.append(T(f"Key {p}", 4, y - 1, SOLFA[p % 7], 8, 0 if p == sel else (3 if tonic else 2)))
        if tonic:
            grid.append(R(f"Tonic {p}", 0, y, 128, 8, 1))
    grid.append(R("Playhead", PLAYHEAD * 8, 0, 8, 112, 1))
    grid += [R(f"Beat {b}", b * 32, 0, 1, 112, 2) for b in range(1, 4)]
    grid += [R(f"Line {r}", 0, r * 8 + 7, 128, 1, 1) for r in range(14)]
    for j, (st, p, ln) in enumerate(LEAD):
        y = (13 - p) * 8
        grid.append(R(f"Note {j}", st * 8, y, ln * 8 - 1, 7, 3))
        grid.append(R(f"Note {j} Shine", st * 8 + 1, y + 1, 2, 1, 1))
    grid.append(R("Cursor", PLAYHEAD * 8 - 1, (13 - sel) * 8 - 1, 9, 9, 0, fill=None, stroke=SH[3],
                  strokeWidth=1, strokeAlignment="inner"))
    kids.append(F("Keys", 0, 32, 32, 112, keys))
    kids.append(F("Grid", 32, 32, 128, 112, grid))
    return screen("Creature View", kids)


ROSTER = [("LEAD", G_PULSE, [frog, bunny, cat, chick, alien], ["FROGGY", "BUN", "MIMI", "PIP", "ZORP"], 0),
          ("HARMONY", G_PULSE2, [bunny, cat, frog, chick, alien], ["BUN", "MIMI", "FROGGY", "PIP", "ZORP"], 0),
          ("BASS", G_WAVE, [bear, hippo, ghost, panda], ["MOSS", "HUBERT", "BOO", "DOT"], 0),
          ("DRUMS", G_NOISE, [elephant, panda, hippo, ghost], ["TUSK", "DOT", "HUBERT", "BOO"], 0)]


def chooser():
    head = [R("Bar", 0, 0, 160, 16, 3),
            T("Title", 4, -1, "PICK YOUR BAND", 14, 0, NAME, fontWeight="700"),
            T("Pattern", 136, -4, PATTERN, 24, 1, NUM)]
    kids = [F("Header", 0, 0, 160, 16, head)]
    focus_row, focus_col = 0, 2
    for i, (role, gl, fns, names, cur) in enumerate(ROSTER):
        y = 16 + 32 * i
        f = i == focus_row
        show = focus_col if f else cur
        row = []
        if f:
            row.append(R("Focus", 0, 0, 160, 32, 1))
        row.append(creature(fns[show], "Portrait", 0, 0))
        row.append(R("Divider", 32, 0, 1, 32, 3 if f else 1))
        row.append(glyph(gl, "Voice", 36, 1, 3 if f else 2))
        row.append(T("Label", 46, 2, f"{role}  {names[show]}", 8, 3 if f else 2))
        for c, fn in enumerate(fns):
            x = 38 + c * 22
            if c == show:
                row.append(R(f"Pick {c}", x - 2, 11, 20, 20, 0, stroke=SH[3], strokeWidth=1 + (1 if f else 0),
                             strokeAlignment="inner"))
            row.append(creature(fn, f"Candidate {c}", x, 13, n=16))
        row.append(R("Rule", 0, 31, 160, 1, 1))
        kids.append(F(role.title(), 0, y, 160, 32, row))
    return screen("Chooser", kids)


SCALE_STEPS = [0, 2, 4, 5, 7, 9, 11]


def options():
    head = [R("Bar", 0, 0, 160, 16, 3),
            T("Title", 4, -1, "THE SONG", 14, 0, NAME, fontWeight="700"),
            T("Pattern", 136, -4, PATTERN, 24, 1, NUM)]
    kids = [F("Header", 0, 0, 160, 16, head)]
    rows = [("SONG", "2"), ("KEY", "C"), ("SCALE", "7"), ("TEMPO", "120")]
    for i, (label, big) in enumerate(rows):
        f = i == 2
        row = []
        if f:
            row.append(R("Focus", 0, 0, 160, 32, 1))
        row.append(T("Value", 0, 1 if len(big) < 3 else 5, big, 32 if len(big) < 3 else 22, 3, NUM, width=32,
                     textGrowth="fixed-width", textAlign="center"))
        row.append(R("Divider", 32, 0, 1, 32, 3 if f else 1))
        ink = 3 if f else 2
        if label == "SONG":
            row.append(T("Label", 38, 2, "SONG  2 OF 4", 8, ink))
            for c in range(5):
                x = 38 + c * 22
                cur = c == 1
                row.append(R(f"Slot {c}", x - 2, 11, 20, 20, 3 if cur else 0, stroke=SH[3], strokeWidth=1,
                             strokeAlignment="inner"))
                row.append(T(f"Slot {c} Name", x - 2, 10, "+" if c == 4 else str(c + 1), 20, 0 if cur else (1 if c > 2 else 3),
                             NUM, width=20, textGrowth="fixed-width", textAlign="center"))
        elif label == "KEY":
            row.append(T("Label", 38, 2, "KEY  C", 8, ink))
            for c, k in enumerate("CDEFGAB"):
                x = 36 + c * 17
                cur = c == 0
                row.append(R(f"Key {k} Box", x, 11, 16, 20, 3 if cur else 0, stroke=SH[3], strokeWidth=1,
                             strokeAlignment="inner"))
                row.append(T(f"Key {k}", x, 10, k, 20, 0 if cur else 3, NUM, width=16, textGrowth="fixed-width",
                             textAlign="center"))
        elif label == "SCALE":
            row.append(T("Label", 38, 2, "SCALE", 8, ink))
            row.append(glyph(G_ARROW, "Next", 150, 14, 3))
            row.append(T("Name", 70, -3, "MAJOR", 16, 3, NAME, fontWeight="700"))
            for c in range(12):
                on = c in SCALE_STEPS
                row.append(R(f"Step {c}", 38 + c * 9, 18 if on else 24, 8, 12 if on else 6, 3 if on else 2))
        else:
            row.append(T("Label", 38, 2, "TEMPO  120", 8, ink))
            row.append(R("Track", 38, 18, 112, 6, 1))
            row.append(R("Fill", 38, 18, 60, 6, 3))
            row.append(R("Knob", 96, 14, 6, 14, 3))
            row.append(T("Slow", 38, 24, "SNAIL", 8, 2))
            row.append(T("Fast", 122, 24, "HARE", 8, 2))
        row.append(R("Rule", 0, 31, 160, 1, 1))
        kids.append(F(label.title(), 0, 16 + 32 * i, 160, 32, row))
    return screen("Song Options", kids)


def icon(kind, name, x, y, n=16):
    s = Spr(n)
    if kind == "none":
        s.rect(8, 15, 24, 17, 2)
    elif kind == "arp":
        s.rect(3, 11, 14, 20, 3); s.rect(18, 11, 29, 20, 3); s.rect(14, 12, 18, 14, 3)
        s.rect(5, 13, 8, 15, 1); s.rect(20, 13, 23, 15, 1)
    elif kind == "echo":
        s.ell(16, 16, 12, 12, 3); s.ell(16, 17, 9, 10, None); s.rect(0, 20, 32, 32, None)
        s.rect(2, 16, 9, 27, 3); s.rect(23, 16, 30, 27, 3)
    elif kind == "swing":
        s.tri((3, 8), (3, 24), (16, 16), 3); s.tri((29, 8), (29, 24), (16, 16), 3)
        s.rect(13, 12, 19, 20, 2)
    elif kind == "bend":
        s.ell(16, 15, 6, 12, 2); s.rect(15, 4, 17, 30, 3)
        s.rect(11, 10, 15, 11, 3); s.rect(17, 14, 21, 15, 3); s.rect(11, 18, 15, 19, 3)
    elif kind == "sync":
        s.rect(0, 8, 32, 10, 3); s.ell(12, 16, 7, 7, 3)
    elif kind.startswith("hat"):
        c = int(kind[3:])
        s.rect(16 - c, 6, 16 + c, 22, 3); s.rect(4, 22, 28, 26, 3); s.rect(16 - c, 16, 16 + c, 18, 1)
    return s.node(name, x, y)


def pulse_wave(name, x, y, high, sh=3):
    """Two periods of a pulse wave in a 32 x 32 cell; `high` is the high part's width out of 16."""
    kids = []
    for p in range(2):
        x0 = p * 16
        kids += [R(f"Rise {p}", x0, 9, 1, 14, sh), R(f"Top {p}", x0, 9, high, 1, sh),
                 R(f"Fall {p}", x0 + high - 1, 9, 1, 14, sh), R(f"Low {p}", x0 + high - 1, 22, 16 - high + 1, 1, sh)]
    return F(name, x, y, 32, 32, kids)


TRICKS = [("none", "NONE"), ("arp", "ARP"), ("echo", "ECHO"), ("swing", "SWING"), ("bend", "BEND"), ("sync", "SYNC")]
HATS = [("hat2", "THIN", 2), ("hat4", "NARROW", 4), ("hat8", "SQUARE", 8)]


def dressing_room():
    head = [R("Bar", 0, 0, 160, 16, 3),
            T("Title", 4, -1, "DRESS UP", 14, 0, NAME, fontWeight="700"),
            T("Pattern", 146, -4, "3", 24, 0, NUM)]
    kids = [F("Header", 0, 0, 160, 16, head)]
    focus = 2
    hat, trick = 1, 1

    def row(i, name, label, left, picks):
        f = i == focus
        r = [R("Focus", 0, 0, 160, 32, 1)] if f else []
        r += [left, R("Divider", 32, 0, 1, 32, 3 if f else 1), T("Label", 38, 2, label, 8, 3 if f else 2)]
        r += picks(f)
        r.append(R("Rule", 0, 31, 160, 1, 1))
        kids.append(F(name, 0, 16 + 32 * i, 160, 32, r))

    def box(c, x, f, w=20):
        return R(f"Pick {c}", x - 2, 11, w, 20, 0, stroke=SH[3], strokeWidth=2 if f else 1, strokeAlignment="inner")

    def who(f):
        out = []
        for c, fn in enumerate([frog, bunny, cat, chick, alien]):
            x = 38 + c * 22
            if c == 0:
                out.append(box(c, x, f))
            out.append(creature(fn, f"Candidate {c}", x, 13, n=16))
        return out

    def hats(f):
        out = []
        for c, (k, _, _) in enumerate(HATS):
            x = 38 + c * 22
            if c == hat:
                out.append(box(c, x, f))
            out.append(icon(k, f"Hat {c}", x, 13))
        return out

    def tricks(f):
        out = []
        for c, (k, _) in enumerate(TRICKS):
            x = 38 + c * 20
            if c == trick:
                out.append(box(c, x, f))
            out.append(icon(k, f"Trick {c}", x, 13))
        return out

    wear = ("shades", HATS[hat][0])
    row(0, "Who", "FROGGY", creature(frog, "Portrait", 0, 0, costume=wear), who)
    row(1, "Hat", f"HAT  {HATS[hat][1]}", pulse_wave("Wave", 0, 0, HATS[hat][2]), hats)
    row(2, "Trick", f"TRICK  {TRICKS[trick][1]}", icon(TRICKS[trick][0], "Big", 0, 0, n=32), tricks)
    roll = [R("Playhead", PLAYHEAD * 8, 0, 8, 32, 1), glyph(G_PULSE, "Voice", 2, 1, 2)]
    roll += [R(f"Beat {b}", b * 32, 0, 1, 32, 1) for b in range(1, 4)]
    for j, (st, p, ln) in enumerate(LEAD):
        for a in range(ln * 2):
            roll.append(R(f"Note {j}.{a}", st * 8 + a * 4, 2 + (13 - p - (0, 2, 4)[a % 3]) * 2 + 4, 3, 2, 3))
    kids.append(F("Bar Preview", 0, 112, 160, 32, [T("Label", 4, 11, "BAR", 8, 2), F("Roll", 32, 0, 128, 32, roll)]))
    return screen("Dressing Room", kids)


def sprites(out):
    for role, fn, name, _, _, costume in BAND:
        for pose, extra in (("rest", ()), ("sing", ("sing",))):
            g = draw(fn, 32, tuple(costume) + extra).g
            with open(f"{out}/{name.lower()}-{pose}.txt", "w") as f:
                f.write("".join("".join("." if v is None else str(v) for v in row) + "\n" for row in g))


def main(out):
    for name, fn in (("band", band_view), ("creature", creature_view), ("chooser", chooser), ("options", options), ("dressing", dressing_room)):
        with open(f"{out}/{name}.json", "w") as f:
            json.dump(fn(), f)


if __name__ == "__main__":
    {"screens": main, "sprites": sprites}[sys.argv[1]](sys.argv[2])
