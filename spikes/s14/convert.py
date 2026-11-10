"""Turns spike S14's screens and Froggy's parts into the ROM's data, and checks screenshots.

Usage: python3 -B spikes/s14/convert.py BAND_PNG OPTIONS_PNG OUT_INC
       python3 -B spikes/s14/convert.py BAND_PNG OPTIONS_PNG --check SHOT_PNG band STEP DROPPED WHO HAT TRICK [PAL]
       python3 -B spikes/s14/convert.py BAND_PNG OPTIONS_PNG --check SHOT_PNG options [PAL]

BAND_PNG and OPTIONS_PNG are the mockup's "Band View" and "Song Options" at scale 1:
  woodcase shot project/mockups/music-app.umbra "Band View" --out band1.png --scale 1
The band view is spike S12's (its convert.py builds the background); the
selected row is Moss's, not Froggy's, so Froggy needs no overlay sprites and
his tiles are only his parts. Song Options is cut into 8 x 8 tiles snapped to
four shades; the tiles it shares with the band view keep their slots, and the
rest are streamed in over slots the band view does not use or need while
Options shows.

Froggy's row has three parts: who (froggy, mimi), hat (bare, thin, narrow,
square) and trick (plain, shades, visor), drawn as layers over each pose with
spike S12's music_mockup.py. For every 8 x 8 tile of both poses the build
stores one version per combination of the parts that draw in it.

--check compares a gbcli screenshot (scale 1) with the screen this module
predicts; PAL is a BGP value in hex (default E4) applied to the background and
to OBP0, as the ROM's fade does (OBP1 stays 0). WHO, HAT and TRICK are variant
numbers. Exits 1 if any pixel differs.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "s12"))
import convert as s12  # noqa: E402  (spike S12: the band view, its art, notes and helpers)

mm, pngio = s12.mm, s12.pngio
W, H = s12.W, s12.H
SEL = 2                     # Moss's row is selected
MUTED = {1}                 # Bun sits out, as in the mockup
FROGGY = 0                  # Froggy's row and creature index

WHO = [  # name, drawing, eye x pair, eye y, hat top (music_mockup.py's _face arguments)
    ("froggy", mm.frog, (9, 21), 13, 11),
    ("mimi", mm.cat, (11, 20), 19, 12),
]
HATS = [("bare", None), ("thin", 2), ("narrow", 4), ("square", 8)]
TRICKS = ["plain", "shades", "visor"]
POSES = ["rest", "sing"]
PARTS = [len(WHO), len(HATS), len(TRICKS)]
FROGGY_TILES = 32           # 2 poses x 16 8x8 tiles, in sprite slots 0-31
FADE_OUT = [0xA4, 0x94, 0x50, 0x00]
FADE_IN = [0x50, 0x94, 0xA4, 0xE4]
# gbcli's DMG screenshot colors, lightest first (read from its shots).
COLORS = None


def bg_slot_addr(slot):
    return 0x9000 + 16 * slot if slot < 128 else 0x8800 + 16 * (slot - 128)


# ---------------------------------------------------------------------------
# Froggy's row: a pose with its parts as layers

def layer_hat(who, hat):
    s = mm.Spr(32)
    crown = HATS[hat][1]
    if crown:
        mm.tophat(s, WHO[who][4], crown)
    return s.g


def layer_trick(who, trick):
    s = mm.Spr(32)
    _, _, xs, y, _ = WHO[who]
    if TRICKS[trick] == "shades":
        mm.shades(s, xs, y)
    elif TRICKS[trick] == "visor":
        s.rect(xs[0] - 3, y, xs[1] + 5, y + 1, 3)
        s.rect(xs[0] - 3, y + 1, xs[1] + 5, y + 2, 2)
    return s.g


def look_art(who, hat, trick, pose):
    """The 32 x 32 art (None transparent) of Froggy's row in this look and pose."""
    fn = WHO[who][1]
    g = [row[:] for row in mm.draw(fn, 32, ("sing",) if pose == "sing" else ()).g]
    for layer in (layer_trick(who, trick), layer_hat(who, hat)):
        for y in range(32):
            for x in range(32):
                if layer[y][x] is not None:
                    g[y][x] = layer[y][x]
    return g


def froggy_tile(art, t):
    """Sprite tile t (0-31) of a pose's art: pair j = t // 2 % 8 is 8 x 16 cell (j % 4, j // 4)."""
    j, sub = t // 2 % 8, t % 2
    g = [[0 if v in (None, 0) else v for v in r] for r in art]
    return s12.tile_bytes(g, (j % 4) * 8, (j // 4) * 16 + sub * 8)


def combos():
    for w in range(PARTS[0]):
        for h in range(PARTS[1]):
            for k in range(PARTS[2]):
                yield (w, h, k)


def flair_versions():
    """Per tile: (relevant parts, strides, versions) with versions in mixed radix over the relevant parts."""
    arts = {(c, p): look_art(*c, POSES[p]) for c in combos() for p in range(2)}
    out = []
    for t in range(FROGGY_TILES):
        p = t // 16
        data = {c: froggy_tile(arts[(c, p)], t) for c in combos()}
        rel = []
        for part in range(3):
            if any(data[c] != data[c[:part] + (v,) + c[part + 1:]] for c in combos() for v in range(PARTS[part])):
                rel.append(part)
        strides, n = [0, 0, 0], 1
        for part in reversed(rel):
            strides[part] = n
            n *= PARTS[part]
        vers = [None] * n
        for c in combos():
            i = sum(c[q] * strides[q] for q in range(3))
            assert vers[i] in (None, data[c]), (t, c)
            vers[i] = data[c]
        out.append((rel, strides, vers))
    return out


def calibrate_froggy():
    """Froggy, bare-headed in shades, must be spike S12's Froggy exactly, in both poses."""
    for pose in POSES:
        want = s12.load_art("froggy", pose)
        got = look_art(0, 0, TRICKS.index("shades"), pose)
        n = sum(1 for y in range(32) for x in range(32) if want[y][x] != got[y][x])
        if n:
            sys.exit(f"Froggy bare in shades differs from spikes/s12/art/froggy-{pose}.txt in {n} pixels")
    print("calibration: Froggy (bare, shades) matches spike S12's art in both poses")


# ---------------------------------------------------------------------------
# Screens: the band view as S12 draws it, and Song Options cut from the mockup

def band_screen(mock, step, dropped, look):
    """(shade grid, class grid): class 'B' background, 'O' sprite on OBP0, 'L' the overlay (OBP1)."""
    marks = s12.sleep_marks(mock)
    g = s12.banner(mock, False)
    for i in range(4):
        base = s12.draw_row(i, i == SEL, i in MUTED, False, marks)
        lit = s12.draw_row(i, i == SEL, i in MUTED, True, marks)
        for y in range(32):
            row = base[y][:]
            for x in range(s12.ROLL_X + step * 8, s12.ROLL_X + step * 8 + 8):
                row[x] = lit[y][x]
            g.append(row)
    cls = [["B"] * W for _ in range(H)]
    for i in range(4):
        playing = i not in MUTED
        pose = "sing" if playing and step in s12.sing_steps(i) else "rest"
        art = look_art(*look, pose) if i == FROGGY else s12.load_art(s12.NAMES[i], pose)
        dy = 1 if playing and dropped else 0
        for y in range(32):
            for x in range(32):
                v, yy = art[y][x], s12.ROW_Y[i] + y + dy
                if v is None or yy >= H:
                    continue
                if v:
                    g[yy][x], cls[yy][x] = v, "O"
                elif i == SEL:
                    g[yy][x], cls[yy][x] = 0, "L"
    return g, cls


def options_screen(opt):
    return [r[:] for r in opt], [["B"] * W for _ in range(H)]


def apply_palette(g, cls, pal):
    def m(p, v):
        return p >> (2 * v) & 3
    return [[0 if cls[y][x] == "L" else m(pal, g[y][x]) for x in range(W)] for y in range(H)]


def shot_shades(path):
    img = pngio.read(path)
    assert (img.width, img.height) == (W, H), "take the shot with --scale 1"
    seen = {p[:3] for p in img.pixels}
    unknown = seen - set(COLORS)
    if unknown:
        sys.exit(f"{path}: colors not in gbcli's DMG palette {COLORS}: {sorted(unknown)}")
    shade = {c: i for i, c in enumerate(COLORS)}
    return [[shade[img.at(x, y)[:3]] for x in range(W)] for y in range(H)]


def learn_colors():
    """gbcli's four DMG shot colors, lightest first (read from spike S12's shots, 2026-11-10). Fixed, so a
    faded shot, which shows fewer than four, maps by color and not by rank."""
    global COLORS
    COLORS = [(255, 255, 255), (170, 170, 170), (85, 85, 85), (0, 0, 0)]


# ---------------------------------------------------------------------------
# Building

def build_band(mock):
    """Spike S12's band-view background (its build(), without its sprites). S12's build() first checks its
    drawing against the mockup, and that check now stops: the mockup has drawn the selection as a cursor
    bar since S12 (rulings ▸ Thirty-sixth round 23). So this checks instead that S12's drawing differs from
    today's mockup only where it is known to: the title's box, the selected row's creature cell (tile
    columns 0-3 of tile rows 2-5), and Moss's crown."""
    marks = s12.sleep_marks(mock)
    expect = s12.compose(mock, marks, s12.MOCK_SEL, s12.MOCK_MUTED, s12.MOCK_STEP, False)
    for i in range(4):
        art = s12.load_art(s12.NAMES[i], "rest")
        for y in range(32):
            for x in range(32):
                if art[y][x] is not None:
                    expect[s12.ROW_Y[i] + y][x] = art[y][x]
    known = {(x // 8, y // 8) for x in range(64) for y in range(16)}
    known |= {(c, r) for c in range(4) for r in range(2, 6)}
    known |= {(1, 10), (2, 10)}
    stray = [(x, y) for y in range(H) for x in range(W) if expect[y][x] != mock[y][x] and (x // 8, y // 8) not in known]
    if stray:
        sys.exit(f"S12's band view differs from today's mockup outside the known cells: {stray[:12]}")
    n = sum(1 for y in range(H) for x in range(W) if expect[y][x] != mock[y][x])
    print(f"calibration: S12's band view differs from today's mockup in {n} pixels, all in the known cells")
    bg = s12.Tiles()
    g = s12.banner(mock, False)
    banner = [bg.add(s12.tile_bytes(g, c * 8, r * 8)) for r in range(2) for c in range(20)]
    rows = []  # S14 has no pause, so S12's paused banner's tiles are left out
    for i in range(4):
        for sel in (0, 1):
            for mute in (0, 1):
                for lit in (0, 1):
                    g = s12.draw_row(i, sel, mute, lit, marks)
                    rows.append([bg.add(s12.tile_bytes(g, c * 8, r * 8)) for r in range(4) for c in range(20)])
    return banner, rows, bg


def build(mock, opt):
    calibrate_froggy()
    banner, rows, bg = build_band(mock)
    banners = [banner]
    band_ids = {data: i for i, data in enumerate(bg.list)}

    def row_index(i, sel, mute, lit):
        return ((i * 2 + sel) * 2 + mute) * 2 + lit
    band_map = [banners[0][:20], banners[0][20:]]
    for i in range(4):
        m = rows[row_index(i, int(i == SEL), int(i in MUTED), 0)]
        band_map += [m[r * 20:(r + 1) * 20] for r in range(4)]

    # Song Options: its tiles, the band view's slots for the shared ones, the rest streamed in.
    opt_cells = [[s12.tile_bytes(opt, c * 8, r * 8) for c in range(20)] for r in range(18)]
    distinct = list(dict.fromkeys(t for row in opt_cells for t in row))
    shared = [t for t in distinct if t in band_ids]
    new = [t for t in distinct if t not in band_ids]
    used_by_opt = {band_ids[t] for t in shared}
    free = [s for s in range(len(bg.list), 256)] + [s for s in range(len(bg.list)) if s not in used_by_opt]
    assert len(new) <= len(free), (len(new), len(free))
    slot_of = {t: band_ids[t] for t in shared}
    for t, s in zip(new, free):
        slot_of[t] = s
    to_opt = [(bg_slot_addr(slot_of[t]), t) for t in new]
    overwritten = sorted(slot_of[t] for t in new if slot_of[t] < len(bg.list))
    to_band = [(bg_slot_addr(s), s) for s in overwritten]
    opt_map = [[slot_of[t] for t in row] for row in opt_cells]

    # Sprites: Froggy's 32 tiles in slots 0-31 (filled at start from his versions), then the rest.
    spr = s12.Tiles()
    for k in range(FROGGY_TILES // 2):
        spr.add(b"froggy%d" % k)      # placeholders: Froggy's pairs 0-15 are his own, never shared
    spr.add(bytes(32))                 # a blank pair
    creatures = []
    for i, name in enumerate(s12.NAMES):
        for p, pose in enumerate(POSES):
            if i == FROGGY:
                creatures.append(([p * 8 + j for j in range(8)], [None] * 8))
                continue
            art = s12.load_art(name, pose)
            base_g = [[0 if v in (None, 0) else v for v in r] for r in art]
            over_g = [[1 if v == 0 else 0 for v in r] for r in art]
            base, over = [], []
            for h in range(2):
                for c in range(4):
                    base.append(spr.add(s12.tile_bytes(base_g, c * 8, h * 16, 16)))
                    data = s12.tile_bytes(over_g, c * 8, h * 16, 16)
                    over.append(spr.add(data) if i == SEL and any(data) else None)
            creatures.append((base, over))
    assert 2 * len(spr.list) <= 128, "sprite tiles must stay in $8000-$87FF, below the background's slots 128-255"

    flair = flair_versions()
    return dict(bg=bg, rows=rows, band_map=band_map, opt_map=opt_map, to_opt=to_opt, to_band=to_band,
                new=new, shared=shared, distinct=distinct, overwritten=overwritten, spr=spr, creatures=creatures,
                flair=flair, band_ids=band_ids)


def db(values, per=16):
    return s12.db(values, per)


def emit(path, d):
    spr, bg, flair = d["spr"], d["bg"], d["flair"]
    out = ["; Made by spikes/s14/convert.py from spike S12's art and the mockup. Do not edit.\n\n"]
    out.append(f"DEF SEL_ROW EQU {SEL}\nDEF MUTED_MASK EQU {sum(1 << i for i in MUTED)}\n")
    out.append(f"DEF FROGGY_TILES EQU {FROGGY_TILES}\nDEF N_WHO EQU {PARTS[0]}\nDEF N_HAT EQU {PARTS[1]}\n"
               f"DEF N_TRICK EQU {PARTS[2]}\nDEF BG_TILE_COUNT EQU {len(bg.list)}\n")
    out.append(f"DEF TO_OPT_COUNT EQU {len(d['to_opt'])}\nDEF TO_BAND_COUNT EQU {len(d['to_band'])}\n\n")

    out.append("SECTION \"Band data\", ROM0\n\n")
    out.append(f"; Sprite pairs from 16 on (pairs 0-15 are Froggy's, from his versions): {len(spr.list) - 16} pairs\n")
    out.append("SpriteTiles::\n" + db(b"".join(spr.list[16:])) + "SpriteTiles_end::\n\n")
    out.append("; The band view's background tiles: ids 0-127 at $9000, 128-255 at $8800\nBgTiles::\n"
               + db(b"".join(bg.list)) + "BgTiles_end::\n\n")
    out.append("; The band view's map, 18 x 20, no column lit\nBandMap::\n")
    for r in d["band_map"]:
        out.append(db(r, 20))
    out.append("\n; Each row's 4 x 20 tiles by [row][selected][sitting out][lit] (spike S12)\nRowMaps::\n")
    for m in d["rows"]:
        out.append(db(m, 20))
    out.append("\n; Per creature and pose: 8 base sprite tiles, then 8 overlay tiles ($FF none)\nCreatureTiles::\n")
    for base, over in d["creatures"]:
        out.append(db([2 * b for b in base] + [0xFF if o is None else 2 * o for o in over]))
    out.append("\nSingMasks::\n")
    for i in range(4):
        out.append(f"\tdw ${sum(1 << s for s in s12.sing_steps(i)):04X}\n")
    out.append("\nVoiceEvents::\n")
    for i in range(4):
        out.append(db(s12.voice_events(i)))
    out.append("\nPeriods::\n")
    for p in range(14):
        out.append(f"\tdw {s12.period(s12.C4 + s12.SCALE[p % 7] + 12 * (p // 7))}\n")
    out.append("\nFadeOut::\n" + db(FADE_OUT) + "FadeIn::\n" + db(FADE_IN))

    out.append("\nSECTION \"Streamed screens\", ROMX\n\n")
    out.append("; Song Options' map, 18 x 20\nOptMap::\n")
    for r in d["opt_map"]:
        out.append(db(r, 20))
    out.append(f"\n; Song Options' tiles the band view lacks: {len(d['new'])}\nOptTiles::\n" + db(b"".join(d["new"])))
    out.append("\n; Into Options: (VRAM address, source) per tile\nToOpt::\n")
    for k, (addr, _) in enumerate(d["to_opt"]):
        out.append(f"\tdw ${addr:04X}, OptTiles + {16 * k}\n")
    out.append("\n; Back to the band view: the band tiles Options overwrote\nToBand::\n")
    for addr, s in d["to_band"]:
        out.append(f"\tdw ${addr:04X}, BgTiles + {16 * s}\n")

    out.append("\nSECTION \"Froggy's versions\", ROMX\n\n")
    out.append("; Per 8x8 tile of Froggy's row (pose rest 0-15, sing 16-31): its versions, then the\n"
               "; strides of who, hat and trick in versions (0: the part does not draw in this tile)\nFlairTable::\n")
    for t, (rel, strides, vers) in enumerate(flair):
        out.append(f"\tdw FlairVer{t}\n\tdb {strides[0]}, {strides[1]}, {strides[2]}\n")
    out.append("\n; Per part, the tiles whose version changes with it: a count, then the tiles\n")
    for label, part in (("PartTilesWho", 0), ("PartTilesHat", 1), ("PartTilesTrick", 2)):
        tiles = [t for t, (rel, _, _) in enumerate(flair) if part in rel]
        out.append(f"{label}::\n" + db([len(tiles)] + tiles))
    out.append("\nFlairVersions::\n")
    for t, (rel, strides, vers) in enumerate(flair):
        out.append(f"FlairVer{t}:\n" + db(b"".join(vers)))
    out.append("FlairVersions_end::\n")
    with open(path, "w") as f:
        f.write("".join(out))


def report(d):
    flair = d["flair"]
    hat, trick = 1, 2
    neither = sum(1 for rel, _, _ in flair if hat not in rel and trick not in rel)
    only_h = sum(1 for rel, _, _ in flair if hat in rel and trick not in rel)
    only_t = sum(1 for rel, _, _ in flair if trick in rel and hat not in rel)
    both = sum(1 for rel, _, _ in flair if hat in rel and trick in rel)
    nver = sum(len(v) for _, _, v in flair)
    print(f"Froggy's row: {FROGGY_TILES} tiles; touched by neither hat nor trick {neither}, hat only {only_h}, "
          f"trick only {only_t}, both {both}; who draws in {sum(1 for rel, _, _ in flair if 0 in rel)}")
    print(f"Froggy's versions: {nver} tiles, {16 * nver} bytes of ROM; table {5 * FROGGY_TILES} bytes")
    per_who = sum(len(v) // (PARTS[0] if 0 in rel else 1) for rel, _, v in flair)
    print(f"  per creature (one who): {per_who} tiles, {16 * per_who} bytes")
    for name, part in (("hat", hat), ("trick", trick), ("who", 0)):
        n = sum(1 for rel, _, _ in flair if part in rel)
        print(f"  a {name} change queues {n} tiles, {16 * n} bytes, charged {21 * n}")
    n = sum(1 for rel, _, _ in flair if hat in rel or trick in rel)
    print(f"  a hat and trick change at once queues {n} tiles, {16 * n} bytes, charged {21 * n}")
    print(f"Song Options: {len(d['distinct'])} distinct tiles, {len(d['shared'])} shared with the band view, "
          f"{len(d['new'])} new; {len(d['overwritten'])} band slots overwritten")
    print(f"  into Options: {len(d['to_opt'])} tiles ({16 * len(d['to_opt'])} bytes) and 18 map rows (360 bytes); "
          f"back: {len(d['to_band'])} tiles ({16 * len(d['to_band'])} bytes) and 18 map rows")
    print(f"sprite tiles {2 * len(d['spr'].list)} (Froggy's 32 included), band BG tiles {len(d['bg'].list)}")


def main(argv):
    learn_colors()
    mock = s12.load_mockup(argv[1])
    opt = s12.load_mockup(argv[2])
    if argv[3] == "--check":
        shot, kind, rest = argv[4], argv[5], argv[6:]
        if kind == "band":
            step, dropped, who, hat, trick = (int(v) for v in rest[:5])
            pal = int(rest[5], 16) if len(rest) > 5 else 0xE4
            g, cls = band_screen(mock, step, dropped, (who, hat, trick))
            what = f"band step {step} dropped {dropped} look {WHO[who][0]}/{HATS[hat][0]}/{TRICKS[trick]}"
        else:
            pal = int(rest[0], 16) if rest else 0xE4
            g, cls = options_screen(opt)
            what = "options"
        want = apply_palette(g, cls, pal)
        got = shot_shades(shot)
        n = s12.diff(want, got)
        print(f"{os.path.basename(shot)}: {what} palette ${pal:02X}: {n} pixels differ")
        return 1 if n else 0
    d = build(mock, opt)
    emit(argv[3], d)
    report(d)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
