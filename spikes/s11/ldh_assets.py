"""The ldh side of S11: count tiles and build the dedup map from the PNGs, then
compare with what `gbcli build` wrote (standard library only).

    python3 -I ldh_assets.py counts PROJECT
    python3 -I ldh_assets.py meta PROJECT OUT.asm [--drop-flips]
    python3 -I ldh_assets.py shotcheck PROJECT SHOT.png [--drop-flips]

`counts` reads assets/ (the PNGs) and build/images/ (images.inc, images.asm,
*.2bpp, *.tilemap), computes ldh's own numbers from the PNGs and prints one
row per comparison; it exits 1 when any row disagrees. `meta` emits the
metasprite table ldh would emit for the sprite sheet, from ldh's own dedup
map. `shotcheck` renders what that table should draw and compares a gbcli
screenshot of the ROM against it.

Prototype simplifications, all of them gbcli's to settle: the shade of a PNG
color is the nearest of the four DMG grays (the real rules are gbcli's: a
declared palette, known palettes, stretching); opaque white in a sprite sheet
is refused (gbcli gives opaque pixels indices 1-3, 0 is transparent).
"""

import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pngio  # noqa: E402

GRAYS = [255, 170, 85, 0]  # shade 0..3
X_FLIP, Y_FLIP = 0x20, 0x40


def shade_of(pixel):
    """DMG shade 0-3 of an opaque pixel (nearest gray by red channel)."""
    return min(range(4), key=lambda s: abs(GRAYS[s] - pixel[0]))


# ---- planning from the PNG --------------------------------------------------


def bg_plan(png):
    """Unique tiles of a background two ways: exact (a DMG cannot flip a
    background tile) and with x/y flips folded (what a GBC-only ROM may do)."""
    w, h = png.width // 8, png.height // 8
    exact, folded, cells = {}, {}, []
    for ty in range(h):
        for tx in range(w):
            rows = tuple(
                tuple(shade_of(png.at(tx * 8 + x, ty * 8 + y)) for x in range(8))
                for y in range(8)
            )
            exact.setdefault(rows, len(exact))
            cells.append(exact[rows])
            variants = [
                rows,
                tuple(r[::-1] for r in rows),
                rows[::-1],
                tuple(r[::-1] for r in rows[::-1]),
            ]
            folded.setdefault(min(variants), len(folded))
    return {"width": w, "height": h, "exact": len(exact), "folded": len(folded),
            "cells": cells, "tiles": list(exact)}


def _flips(rows):
    fx = tuple(r[::-1] for r in rows)
    fy = rows[::-1]
    fxy = tuple(r[::-1] for r in fy)
    return [(X_FLIP, fx), (Y_FLIP, fy), (X_FLIP | Y_FLIP, fxy)]


def sheet_plan(png, frame_w, frame_h):
    """8x16 units, deduplicated with flips, first drawn orientation kept.

    The same tie-break gbcli uses (first orientation seen wins; for a
    symmetric unit the order is x, y, xy), so ldh and gbcli number units alike.
    """
    kept, known, frames = [], {}, []
    for fy in range(0, png.height, frame_h):
        for fx in range(0, png.width, frame_w):
            objects = []
            for oy in range(0, frame_h, 16):
                for ox in range(0, frame_w, 8):
                    rows = []
                    for y in range(16):
                        row = []
                        for x in range(8):
                            p = png.at(fx + ox + x, fy + oy + y)
                            if p[3] == 0:
                                row.append(0)
                            else:
                                s = shade_of(p)
                                if s == 0:
                                    raise ValueError("opaque white in a sprite sheet")
                                row.append(s)
                        rows.append(tuple(row))
                    rows = tuple(rows)
                    if not any(any(r) for r in rows):
                        continue
                    if rows not in known:
                        kept.append(rows)
                        known[rows] = (len(kept) - 1, 0)
                        for flip, variant in _flips(rows):
                            known.setdefault(variant, (len(kept) - 1, flip))
                    unit, flip = known[rows]
                    objects.append((oy, ox, unit * 2, flip))
            frames.append(objects)
    return {"kept": kept, "frames": frames, "tiles": len(kept) * 2,
            "frame": (frame_w, frame_h)}


# ---- reading gbcli's build output ---------------------------------------------


def read_inc(project):
    text = open(os.path.join(project, "build/images/images.inc")).read()
    return {m.group(1): int(m.group(2)) for m in
            re.finditer(r"^DEF (\w+) EQU (\d+)", text, re.M)} | {
        m.group(1): int(m.group(2).replace("_", ""), 2) for m in
        re.finditer(r"^DEF (\w+_OBP|\w+_BGP) EQU %([01_]+)", text, re.M)}


def read_frames(project, label):
    """gbcli's frame lists: [[(y, x, tile, attr)]] from images.asm."""
    text = open(os.path.join(project, "build/images/images.asm")).read()
    frames = []
    for m in re.finditer(rf"^{label}Frame(\d+)::\n\tdb (\d+)\n((?:\tdb [^\n]*\n)*)", text, re.M):
        objs = []
        for line in m.group(3).strip().splitlines():
            y, x, t, a = [v.strip() for v in line.strip()[3:].split(",")]
            objs.append((int(y), int(x), int(t), int(a.replace("$", "0x"), 16) if "$" in a else int(a)))
        assert len(objs) == int(m.group(2))
        frames.append((int(m.group(1)), objs))
    return [objs for _, objs in sorted(frames)]


def decode_tile(data, off, shades=None):
    """8 rows of 8 color indices from 16 bytes of 2bpp; `shades` maps index->shade."""
    rows = []
    for y in range(8):
        lo, hi = data[off + 2 * y], data[off + 2 * y + 1]
        row = tuple(((lo >> (7 - x)) & 1) | (((hi >> (7 - x)) & 1) << 1) for x in range(8))
        rows.append(tuple(shades[i] for i in row) if shades else row)
    return tuple(rows)


def obp_shades(obp):
    """Index 0 stays transparent (0); 1-3 map through OBP to a shade."""
    return [0] + [(obp >> (2 * i)) & 3 for i in (1, 2, 3)]


# ---- comparison ---------------------------------------------------------------


class Report:
    def __init__(self):
        self.failed = 0

    def row(self, what, ldh, gbcli, note=""):
        ok = ldh == gbcli
        self.failed += not ok
        print(f"{'ok  ' if ok else 'DIFF'} {what}: ldh={ldh} gbcli={gbcli} {note}".rstrip())


def sheet_files(project, kind):
    d = os.path.join(project, "assets", kind)
    return sorted(f for f in os.listdir(d) if f.endswith(".png")) if os.path.isdir(d) else []


def label_of(filename):
    return filename.split(".")[0].capitalize(), filename.split(".")[0].upper()


def counts(project):
    inc = read_inc(project)
    rep = Report()
    for f in sheet_files(project, "bg"):
        label, const = label_of(f)
        plan = bg_plan(pngio.read(os.path.join(project, "assets/bg", f)))
        base = os.path.join(project, "build/images/bg", f[:-4])
        tiles = open(base + ".2bpp", "rb").read()
        tmap = open(base + ".tilemap", "rb").read()
        rep.row(f"bg {f} tiles (DMG, exact)", plan["exact"], inc[f"{const}_TILES"], "images.inc")
        rep.row(f"bg {f} tiles (.2bpp bytes / 16)", plan["exact"], len(tiles) // 16)
        rep.row(f"bg {f} map cells", plan["width"] * plan["height"], len(tmap))
        # The map must draw the PNG: decode each cell through the tilemap.
        off = [i for i, c in enumerate(tmap)
               if decode_tile(tiles, c * 16) != plan["tiles"][plan["cells"][i]]]
        rep.row(f"bg {f} cells whose decoded tile differs from the PNG", 0, len(off))
        print(f"info bg {f}: with flips folded (GBC-only rule) ldh would keep {plan['folded']} "
              f"tiles; gbcli kept {inc[f'{const}_TILES']}")
    for f in sheet_files(project, "sprites"):
        label, const = label_of(f)
        m = re.match(r"(\w+)\.(\d+)x(\d+)\.png$", f)
        fw, fh = (int(m.group(2)), int(m.group(3))) if m else (None, None)
        png = pngio.read(os.path.join(project, "assets/sprites", f))
        plan = sheet_plan(png, fw or png.width, fh or png.height)
        tiles = open(os.path.join(project, "build/images/sprites", f"{f.split('.')[0]}.2bpp"), "rb").read()
        shades = obp_shades(inc[f"{const}_OBP"])
        rep.row(f"sprites {f} tiles (flip dedup)", plan["tiles"], inc[f"{const}_TILES"], "images.inc")
        rep.row(f"sprites {f} tiles (.2bpp bytes / 16)", plan["tiles"], len(tiles) // 16)
        rep.row(f"sprites {f} frames", len(plan["frames"]), inc[f"{const}_FRAMES"])
        theirs = read_frames(project, label)
        rep.row(f"sprites {f} dedup map (frame lists)", plan["frames"], theirs)
        naive = sum(len(fr) for fr in plan["frames"]) * 2
        print(f"info sprites {f}: without flip dedup the sheet needs up to {naive} tiles")
        # Data check: draw every object of every frame from gbcli's tiles + lists
        # and compare with the PNG, so the lists are right and not just equal.
        bad = 0
        for i, objs in enumerate(theirs):
            fx, fy = (i % (png.width // plan["frame"][0])) * plan["frame"][0], \
                     (i // (png.width // plan["frame"][0])) * plan["frame"][1]
            for (y, x, tile, attr) in objs:
                got = render_object(tiles, tile, attr, shades)
                want = tuple(tuple(0 if png.at(fx + x + xx, fy + y + yy)[3] == 0
                                   else shade_of(png.at(fx + x + xx, fy + y + yy))
                                   for xx in range(8)) for yy in range(16))
                bad += got != want
        rep.row(f"sprites {f} objects whose drawn pixels differ from the PNG", 0, bad)
    return rep.failed


def render_object(tiles, tile, attr, shades):
    """16 rows of 8 shades (0 = transparent) of an 8x16 object, flips applied."""
    top = decode_tile(tiles, tile * 16, shades)
    bot = decode_tile(tiles, (tile + 1) * 16, shades)
    rows = list(top + bot)
    if attr & Y_FLIP:
        rows = rows[::-1]
    if attr & X_FLIP:
        rows = [r[::-1] for r in rows]
    return tuple(rows)


# ---- the metasprite table and the screenshot ----------------------------------

ORIGIN_X, ORIGIN_Y, STRIDE = 16, 40, 24  # frame f is drawn at (16 + 24 f, 40)


def ldh_sheet(project, name="hero"):
    f = next(x for x in sheet_files(project, "sprites") if x.startswith(name + "."))
    m = re.match(r"(\w+)\.(\d+)x(\d+)\.png$", f)
    png = pngio.read(os.path.join(project, "assets/sprites", f))
    return png, sheet_plan(png, int(m.group(2)), int(m.group(3)))


def meta_asm(plan, drop_flips=False):
    out = ["; Emitted by ldh's S11 prototype from its own dedup map.",
           'SECTION "ldh metasprite table", ROM0', "LdhMeta::",
           f"\tdb {len(plan['frames'])}"]
    for i, objs in enumerate(plan["frames"]):
        out.append(f"\tdb {len(objs)} ; frame {i}")
        for (y, x, tile, flip) in objs:
            out.append(f"\tdb {y}, {x}, {tile}, ${0 if drop_flips else flip:02X}")
    return "\n".join(out) + "\n"


def expected_shot(plan, obp, drop_flips=False):
    """160x144 grid of shades: white, with every frame drawn through the table."""
    grid = [[0] * 160 for _ in range(144)]
    shades = obp_shades(obp)
    for i, objs in enumerate(plan["frames"]):
        for (y, x, tile, flip) in objs:
            # draw from ldh's kept units (not gbcli's bytes): unit = tile // 2
            rows = list(plan["kept"][tile // 2])
            f = 0 if drop_flips else flip
            if f & Y_FLIP:
                rows = rows[::-1]
            if f & X_FLIP:
                rows = [r[::-1] for r in rows]
            for yy in range(16):
                for xx in range(8):
                    v = rows[yy][xx]
                    if v:
                        grid[ORIGIN_Y + y + yy][ORIGIN_X + STRIDE * i + x + xx] = v
    return grid


def shotcheck(project, shot, drop_flips):
    png, plan = ldh_sheet(project)
    inc = read_inc(project)
    want = expected_shot(plan, inc["HERO_OBP"], drop_flips)
    img = pngio.read(shot)
    assert (img.width, img.height) == (160, 144), (img.width, img.height)
    colors = sorted({p for p in img.pixels})
    # Map the screenshot's colors to shades by lightness rank (checked: 4 colors).
    by_light = sorted(colors, key=lambda p: -sum(p[:3]))
    shade_of_color = {c: i for i, c in enumerate(by_light)}
    diff = 0
    for y in range(144):
        for x in range(160):
            diff += shade_of_color[img.at(x, y)] != want[y][x]
    print(f"screenshot colors: {len(colors)} {by_light}")
    print(f"pixels differing from ldh's expected picture: {diff} of {160 * 144}")
    return diff


if __name__ == "__main__":
    cmd = sys.argv[1]
    drop = "--drop-flips" in sys.argv
    if cmd == "counts":
        sys.exit(1 if counts(sys.argv[2]) else 0)
    if cmd == "meta":
        _, plan = ldh_sheet(sys.argv[2])
        open(sys.argv[3], "w").write(meta_asm(plan, drop))
    elif cmd == "shotcheck":
        sys.exit(1 if shotcheck(sys.argv[2], sys.argv[3], drop) else 0)
    else:
        sys.exit(f"unknown command {cmd}")
