"""Turns the band view's art, notes and mockup into the ROM's data (spike S12).

Usage: python3 -B spikes/s12/convert.py MOCKUP_PNG OUT_ASM
       python3 -B spikes/s12/convert.py MOCKUP_PNG --check SHOT_PNG STEP DROPPED [paused=1] [sel=N] [out=DIGITS]

MOCKUP_PNG is the band view rendered at scale 1:
  woodcase shot project/mockups/music-app.umbra "Band View" --out band1.png --scale 1
The banner (rows 0-15, except the title, redrawn in TITLE_FONT) and the sleep
marks are taken from it, snapped to four shades; the rows are drawn from
music_mockup.py's notes and band_view() geometry, and then checked against the
mockup: drawing the mockup's own state (Froggy selected, Bun sitting out, the
playhead on step 6, every creature at rest) must reproduce the mockup exactly,
but for the known differences it prints, or the converter stops.

--check compares a gbcli screenshot (scale 1) with the screen this module
expects at STEP; DROPPED is 1 if the playing creatures are on the low half of
a beat. The state defaults to the mockup's (row 0 selected, row 1 sitting out,
playing); sel= picks the selected row, out= the rows sitting out (out= for
none), paused=1 pauses. It prints the number of differing pixels and exits 1
if any differ.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "scripts"))
import music_mockup as mm  # noqa: E402
import pngio  # noqa: E402
from sound_periods import period  # noqa: E402

W, H = 160, 144
NAMES = ["froggy", "bun", "moss", "tusk"]
VOICES = [mm.LEAD, mm.HARM, mm.BASS, mm.DRUM]
GLYPHS = [mm.G_PULSE, mm.G_PULSE2, mm.G_WAVE, mm.G_NOISE]
DRUMS = 3
ROW_Y = [16 + 32 * i for i in range(4)]
ROLL_X = 32
MOCK_SEL, MOCK_MUTED, MOCK_STEP = 0, {1}, mm.PLAYHEAD
PLAY_MARK = (132, 4)  # the play mark's 8 x 8 cell in the banner (woodcase tree)
SCALE = [0, 2, 4, 5, 7, 9, 11]
# The mockup's title is anti-aliased Pixelify Sans, whose "2" snaps to four shades as an "8";
# the ROM draws the title in this plain 6 x 7 face instead, over the title's box.
TITLE, TITLE_AT, TITLE_BOX = "SONG 2", (4, 4), (0, 0, 64, 16)
TITLE_FONT = {
    "S": [".#####", "##....", "##....", ".####.", "....##", "....##", "#####."],
    "O": [".####.", "##..##", "##..##", "##..##", "##..##", "##..##", ".####."],
    "N": ["##..##", "###.##", "######", "##.###", "##..##", "##..##", "##..##"],
    "G": [".#####", "##....", "##....", "##.###", "##..##", "##..##", ".#####"],
    "2": [".####.", "##..##", "....##", "...##.", "..##..", ".##...", "######"],
}
C4 = 24  # sound_periods.py counts semitones from C2


def load_art(name, pose):
    with open(os.path.join(HERE, "art", f"{name}-{pose}.txt")) as f:
        rows = [line.rstrip("\n") for line in f]
    assert len(rows) == 32 and all(len(r) == 32 for r in rows), (name, pose)
    return [[None if ch == "." else int(ch) for ch in r] for r in rows]


def load_mockup(path):
    img = pngio.read(path)
    assert (img.width, img.height) == (W, H), "render the mockup with --scale 1"
    # The mockup's text is anti-aliased: snap every pixel to the nearest of the four shades.
    count = {}
    for p in img.pixels:
        count[p[:3]] = count.get(p[:3], 0) + 1
    four = sorted(sorted(count, key=lambda c: -count[c])[:4], key=lambda c: -(c[0] * 3 + c[1] * 6 + c[2]))

    def nearest(c):
        return min(range(4), key=lambda i: sum((a - b) ** 2 for a, b in zip(c, four[i])))
    shade = {c: nearest(c) for c in count}
    return [[shade[img.at(x, y)[:3]] for x in range(W)] for y in range(H)]


def shot_shades(path):
    img = pngio.read(path)
    colors = sorted({p[:3] for p in img.pixels}, key=lambda c: -(c[0] * 3 + c[1] * 6 + c[2]))
    assert len(colors) <= 4
    shade = {c: i for i, c in enumerate(colors)}
    return [[shade[img.at(x, y)[:3]] for x in range(img.width)] for y in range(img.height)]


def rect(g, x, y, w, h, sh):
    for yy in range(y, y + h):
        for xx in range(x, x + w):
            if 0 <= yy < len(g) and 0 <= xx < len(g[0]):
                g[yy][xx] = sh


def sleep_marks(mock):
    """The two Zs beside the mockup's sleeping creature, as (x, y, shade) relative to its row."""
    y0 = ROW_Y[1]
    return [(x, y, mock[y0 + y][x]) for y in range(16) for x in range(25, 32) if mock[y0 + y][x] == 2]


def draw_row(i, sel, muted, lit, marks):
    """Row i's background (no creature, no playhead unless `lit`, which lights every roll column)."""
    g = [[0] * W for _ in range(32)]
    rect(g, 0, 0, 32, 32, 1 if sel else 0)
    if lit:
        rect(g, ROLL_X, 0, 128, 32, 1)
    for yy, row in enumerate(GLYPHS[i]):
        for xx, ch in enumerate(row):
            if ch == "#":
                g[1 + yy][ROLL_X + 2 + xx] = 2
    for b in range(1, 4):
        rect(g, ROLL_X + 32 * b, 0, 1, 32, 1)
    ink = 1 if muted else 3
    for st, p, ln in VOICES[i]:
        if i == DRUMS:
            rect(g, ROLL_X + st * 8 + 2, 23 - p * 8, 4, 4, ink)
        else:
            rect(g, ROLL_X + st * 8, 2 + (13 - p) * 2, ln * 8 - 1, 2, ink)
    rect(g, ROLL_X, 31, 128, 1, 1)
    if muted:
        for x, y, sh in marks:
            g[y][x] = sh
    if sel:
        rect(g, 31, 0, 2, 32, 3)
    return g


def banner(mock, paused):
    """The mockup's banner, with the title in TITLE_FONT and, if paused, a pause mark."""
    g = [row[:] for row in mock[:16]]
    x0, y0, w, h = TITLE_BOX
    rect(g, x0, y0, w, h, mock[0][0])
    for k, ch in enumerate(TITLE):
        for yy, line in enumerate(TITLE_FONT.get(ch, [])):
            for xx, c in enumerate(line):
                if c == "#":
                    g[TITLE_AT[1] + yy][TITLE_AT[0] + 8 * k + xx] = 0
    if paused:
        x0, y0 = PLAY_MARK
        ground, ink = mock[0][0], mock[y0 + 3][x0 + 3]
        rect(g, x0, y0, 8, 8, ground)
        rect(g, x0 + 1, y0 + 1, 2, 6, ink)
        rect(g, x0 + 4, y0 + 1, 2, 6, ink)
    return g


def sing_steps(i):
    out = set()
    for st, _, ln in VOICES[i]:
        out.update(range(st, st + (1 if i == DRUMS else ln)))
    return out


def compose(mock, marks, sel, muted, step, dropped, paused=False):
    """The whole screen the ROM should show in this state."""
    g = banner(mock, paused)
    for i in range(4):
        base = draw_row(i, i == sel, i in muted, False, marks)
        lit = draw_row(i, i == sel, i in muted, True, marks)
        for y in range(32):
            row = base[y][:]
            if step is not None:
                for x in range(ROLL_X + step * 8, ROLL_X + step * 8 + 8):
                    row[x] = lit[y][x]
            g.append(row)
    for i in range(4):
        playing = i not in muted and not paused
        pose = "sing" if playing and step in sing_steps(i) else "rest"
        art = load_art(NAMES[i], pose)
        dy = 1 if playing and dropped else 0
        for y in range(32):
            for x in range(32):
                v = art[y][x]
                if v is not None and ROW_Y[i] + y + dy < H:
                    g[ROW_Y[i] + y + dy][x] = v
    return g


def diff(a, b):
    return sum(1 for y in range(H) for x in range(W) if a[y][x] != b[y][x])


def tile_bytes(g, x0, y0, h=8):
    out = []
    for y in range(y0, y0 + h):
        lo = hi = 0
        for x in range(x0, x0 + 8):
            v = g[y][x] or 0
            lo = lo << 1 | (v & 1)
            hi = hi << 1 | (v >> 1)
        out += [lo, hi]
    return bytes(out)


class Tiles:
    def __init__(self):
        self.list, self.index = [], {}

    def add(self, data):
        if data not in self.index:
            self.index[data] = len(self.list)
            self.list.append(data)
        return self.index[data]


def build(mock):
    marks = sleep_marks(mock)
    # Calibration: the mockup's own state must reproduce the mockup.
    expect = compose(mock, marks, MOCK_SEL, MOCK_MUTED, MOCK_STEP, False)
    for i in range(4):  # the mockup shows every creature at rest
        art = load_art(NAMES[i], "rest")
        for y in range(32):
            for x in range(32):
                if art[y][x] is not None:
                    expect[ROW_Y[i] + y][x] = art[y][x]
    # Known: the mockup's Moss wears a crown 10 pixels wide (x 11-20), and art/moss-*.txt, from
    # music_mockup.py's tophat(crown=8), one 8 wide (x 12-19). The ROM draws the art file.
    known = {(x, ROW_Y[2] + y) for x in (11, 20) for y in range(4)}
    for x, y in sorted(known):
        if expect[y][x] != mock[y][x]:
            print(f"known difference from the mockup at ({x}, {y}): art {expect[y][x]}, mockup {mock[y][x]}")
            expect[y][x] = mock[y][x]
    bx, by, bw, bh = TITLE_BOX  # the title's face is replaced on purpose
    for y in range(by, by + bh):
        for x in range(bx, bx + bw):
            expect[y][x] = mock[y][x]
    n = diff(expect, mock)
    if n:
        where = [(x, y, expect[y][x], mock[y][x]) for y in range(H) for x in range(W) if expect[y][x] != mock[y][x]]
        sys.exit(f"the converter's drawing differs from the mockup in {n} pixels (x, y, drawn, mockup): {where[:12]}")

    bg = Tiles()
    banners = []
    for paused in (0, 1):
        g = banner(mock, paused)
        banners.append([bg.add(tile_bytes(g, c * 8, r * 8)) for r in range(2) for c in range(20)])
    rows = []  # [row][sel][mute][lit] -> 80 tile ids, tile row major
    for i in range(4):
        for sel in (0, 1):
            for mute in (0, 1):
                for lit in (0, 1):
                    g = draw_row(i, sel, mute, lit, marks)
                    rows.append([bg.add(tile_bytes(g, c * 8, r * 8)) for r in range(4) for c in range(20)])

    spr = Tiles()
    spr.add(bytes(32))  # pair 0: blank, never shown
    creatures = []  # [creature][pose] -> (8 base pair ids, 8 overlay pair ids or None)
    for name in NAMES:
        for pose in ("rest", "sing"):
            art = load_art(name, pose)
            base_g = [[0 if v in (None, 0) else v for v in r] for r in art]
            over_g = [[1 if v == 0 else 0 for v in r] for r in art]
            base, over = [], []
            for h in range(2):
                for c in range(4):
                    base.append(spr.add(tile_bytes(base_g, c * 8, h * 16, 16)))
                    data = tile_bytes(over_g, c * 8, h * 16, 16)
                    over.append(spr.add(data) if any(data) else None)
            creatures.append((base, over))

    s_tiles, b_tiles = 2 * len(spr.list), len(bg.list)
    assert b_tiles <= 256 and s_tiles <= 256 - max(0, b_tiles - 128), (s_tiles, b_tiles)
    return banners, rows, spr, bg, creatures


def voice_events(i):
    ev = [0xFF] * 16  # $FF nothing, $FE note off, else the pitch (or the drum's lane)
    for st, p, ln in VOICES[i]:
        end = (st + ln) % 16
        if i != DRUMS and ev[end] == 0xFF:
            ev[end] = 0xFE
    for st, p, ln in VOICES[i]:
        ev[st] = p
    return ev


def db(values, per=16):
    values = list(values)
    return "".join("\tdb " + ", ".join(f"${v:02X}" for v in values[k:k + per]) + "\n"
                   for k in range(0, len(values), per))


def emit(path, banners, rows, spr, bg, creatures):
    out = ["; Made by spikes/s12/convert.py from spikes/s12/art, music_mockup.py and the mockup. Do not edit.\n",
           f"; sprite tiles {2 * len(spr.list)} (pairs {len(spr.list)}, pair 0 blank), BG tiles {len(bg.list)}\n\n",
           "SECTION \"Generated data\", ROM0\n\n"]
    out.append(f"DEF SPRITE_TILE_BYTES EQU {32 * len(spr.list)}\n")
    out.append(f"DEF BG_TILE_COUNT EQU {len(bg.list)}\n\n")
    out.append("SpriteTiles::\n" + db(b"".join(spr.list)))
    out.append(f"SpriteTiles_end::\n\n; BG tiles: ids 0-127 at $9000, 128-255 at $8800\nBgTiles::\n" + db(b"".join(bg.list)))
    out.append("BgTiles_end::\n\n; The banner, 2 x 20 tiles, playing then paused\nBannerMaps::\n")
    for b in banners:
        out.append(db(b, 20))
    out.append("\n; Each row's 4 x 20 tiles by [row][selected][sitting out][lit]; lit lights every roll column\nRowMaps::\n")
    for m in rows:
        out.append(db(m, 20))
    out.append("\n; Per creature and pose (rest, sing): 8 base pair ids then 8 overlay pair ids ($FF none);\n"
               "; a pair id times two is the 8 x 16 sprite's tile\nCreatureTiles::\n")
    for base, over in creatures:
        out.append(db([2 * b for b in base] + [0xFF if o is None else 2 * o for o in over]))
    out.append("\n; Per creature, a bit per step (step 0 in bit 0 of the low byte): singing\nSingMasks::\n")
    for i in range(4):
        m = sum(1 << s for s in sing_steps(i))
        out.append(f"\tdw ${m:04X}\n")
    out.append("\n; Per voice, a byte per step: $FF nothing, $FE note off, else the pitch (drums: the lane)\nVoiceEvents::\n")
    for i in range(4):
        out.append(db(voice_events(i)))
    out.append("\n; Periods for scale degrees 0-13 from C4 in C major (scripts/sound_periods.py); the wave\n"
               "; channel sounds an octave below a pulse channel at the same period, so bass degree 0 is C3\nPeriods::\n")
    for p in range(14):
        out.append(f"\tdw {period(C4 + SCALE[p % 7] + 12 * (p // 7))}\n")
    with open(path, "w") as f:
        f.write("".join(out))


def main(argv):
    mock = load_mockup(argv[1])
    if argv[2] == "--check":
        shot, step, dropped = argv[3], int(argv[4]), argv[5] == "1"
        opts = dict(a.split("=") for a in argv[6:])
        paused = opts.get("paused") == "1"
        sel = int(opts.get("sel", MOCK_SEL))
        muted = {int(c) for c in opts.get("out", "".join(map(str, MOCK_MUTED))) if c.isdigit()}
        want = compose(mock, sleep_marks(mock), sel, muted, step, dropped, paused)
        got = shot_shades(shot)
        n = diff(want, got)
        print(f"{os.path.basename(shot)}: step {step} dropped {int(dropped)} paused {int(paused)} sel {sel} "
              f"out {sorted(muted)}: {n} pixels differ")
        return 1 if n else 0
    banners, rows, spr, bg, creatures = build(mock)
    emit(argv[2], banners, rows, spr, bg, creatures)
    print(f"sprite tiles {2 * len(spr.list)} ({len(spr.list)} 8x16 pairs incl. one blank), BG tiles {len(bg.list)}, "
          f"overlay pairs per creature/pose {[sum(o is not None for o in c[1]) for c in creatures]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
