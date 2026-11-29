"""The music app's creature sheets: write them from text grids, check them, show them.

Usage:
  python3 -I scripts/creature_art.py grids GRID_DIR ART_DIR
  python3 -I scripts/creature_art.py check ART_DIR
  python3 -I scripts/creature_art.py sheet ART_DIR OUT_PNG [SCALE]
  python3 -I scripts/creature_art.py assemble [--check] ART_DIR OUT_DIR

Each creature NAME has four sheets in ART_DIR, each a row of frames:
  NAME.png          32 x 32 frames: rest, sing, change (the mouth half open)
  NAME-hats.png     its family's hats as a part (04 §7 ▸ Sprite parts), in HATS order
  NAME-tricks.png   the five tricks as a part, in TRICKS order (`plain` draws nothing)
  NAME-chooser.png  one 16 x 16 frame, the chooser's picture
A part's frame is drawn over every pose: a pixel it paints replaces the
creature's, and a clear pixel leaves it.
  NAME-shifts.json  optional: whole-pixel offsets of the hats and the tricks
                    per pose, {"hats": {"rest": [0, 0], "sing": [0, -1],
                    "change": [0, 0]}, "tricks": {...}, "tricks_fixed": [2]};
                    dx is right, dy is down, a missing part or pose is [0, 0].
                    Every hat takes its pose's hats offset. A trick takes the
                    tricks offset too (it follows the head, like sunglasses)
                    unless its index in the tricks sheet is in tricks_fixed
                    (a bowtie stays put); a missing list is empty. The editor
                    writes the file when an offset is not zero or a trick is
                    fixed, and removes it when neither holds.

`grids` turns drafts into sheets: GRID_DIR holds NAME-POSE.txt,
NAME-hat-KIND.txt, NAME-trick-KIND.txt and NAME-chooser.txt, square grids of
'.' (clear) and '0' to '3' (a shade, white to black). The drafts are scratch:
the PNGs are the source of truth once written, since Ben touches them up.

Shade 0 is written transparent (alpha 0) wherever it falls, outside the
creature or in its white fur: a Game Boy sprite has three shades and
transparent, and the band view's ground behind a creature is white, so white
is drawn by the ground (music-app interface ▸ The lighter ground; gbcli help
images ▸ dmg_palette). So a part cannot paint white over the creature. Shades
1 to 3 are the DMG grays gbcli knows (#aaaaaa, #555555, #000000), so it reads
them as exactly those shades.

The band's drums have a sheet of their own, `drums.png`: one row of six 16 x 16
cells in std.sequencer's kit order, the names on `drums.chars.txt`'s last
line. It is the source the app's tiles are made from (scripts/music_ui.py),
not drawn here.

`check` fails unless every PNG in ART_DIR is a row of whole frames of its
kind's size holding only those four pixel values, every creature with
sheets has all four with the right frame counts, and the drum sheet is the
six cells its chars file names. It prints each sheet's
distinct non-blank 8 x 8 tiles (no flips) and what the build stores for the
poses the program declares (09 ▸ Sprite parts, Revision 25): per creature,
the distinct composed 8 x 16 units under every hat and trick, shifted as the
creature's NAME-shifts.json says (a fixed trick is not moved; `plain` counted as a trick variant; no
flips; a blank unit takes none; the slot and tile counts below do not use
the shifts), their sum
over the roster, and each family's sprite with its index's bytes; then each
family sprite's video-memory slots (04 §7 ▸ Sprite parts, Revision 168:
frames share a cell's slot where their base unit is the same for every
creature), the tiles each part draws in, and the band's object tiles.

`sheet` draws a contact sheet to review: a row per creature, its poses, then
each hat and trick drawn over the rest pose (shifted by its rest offset, a fixed trick not), then
the chooser picture.

`assemble` writes the sheets the music app's sprites read: a parted
sprite's sheet is its first part's variants down and its frames across, and
each later part's sheet is the first part's variants down and its own across
(09 ▸ Sprite parts). The app's first part is `who`, the creatures of a
family, so OUT_DIR gets FAMILY.png (each creature's rest, sing and change,
the poses the program declares), FAMILY-hats.png, and FAMILY-tricks.png with a clear
`plain` cell first, for the families pulse, wave and noise; the two pulse
rows share the pulse sheets. The sheets hold each part once for every pose, so
they carry no shifts: assemble refuses a bad shifts file and notes each creature
that has some. With --check it writes nothing and fails if
OUT_DIR's sheets are not what it would write, so a retouch is re-assembled.
"""

import json
import os
import struct
import sys
import zlib

FRAME = 32
CHOOSER = 16
POSES = ["rest", "sing", "change"]
# The poses the music app's sprites declare (05 ▸ What it looks like in a program), which `assemble` keeps.
SPRITE_POSES = POSES[:3]
FAMILIES = {
    "pulse": ["froggy", "big-miss-amelia", "sophia", "huggy", "zoey"],
    "wave": ["floppy", "cinnamon", "snowy", "sunny", "beijo"],
    "noise": ["stripey", "chocolate", "jizo", "squirrel", "breadcat"],
}
ROSTER = [n for names in FAMILIES.values() for n in names]
FAMILY_OF = {n: f for f, names in FAMILIES.items() for n in names}
# The orders std.sequencer's sprites declare them in (05 ▸ the program's sprites).
HATS = {
    "pulse": ["eighth", "quarter", "half"],
    "wave": ["triangle", "saw", "round", "square"],
    "noise": ["hiss", "buzz"],
}
TRICKS = ["shades", "phones", "bowtie", "feather", "patch"]
# The app's sprites and the family sheets each reads; each has its own slots.
SPRITES = {"lead": "pulse", "harmony": "pulse", "bass": "wave", "drums": "noise"}
# The band's six drums, in std.sequencer's kit order (05 ▸ The kernel, Revision 1965), one
# 16 x 16 cell each in drums.png.
DRUM_CELL = 16
DRUMS = ["kick", "snare", "closed", "open", "tom", "crash"]
DRUM_FILE = "drums.png"
DRUM_CHARS = "drums.chars.txt"
CLEAR = (255, 255, 255, 0)
SHADES = {0: CLEAR, 1: (170, 170, 170, 255), 2: (85, 85, 85, 255), 3: (0, 0, 0, 255)}
ALLOWED = set(SHADES.values())
SIGNATURE = b"\x89PNG\r\n\x1a\n"


def _chunk(kind, data):
    body = kind + data
    return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))


def write_png(path, width, height, pixels):
    """Writes an 8-bit RGBA PNG; `pixels` is a flat row-major list of (r, g, b, a)."""
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        for x in range(width):
            rows.extend(pixels[y * width + x])
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(SIGNATURE)
        f.write(_chunk(b"IHDR", header))
        f.write(_chunk(b"IDAT", zlib.compress(bytes(rows), 9)))
        f.write(_chunk(b"IEND", b""))


def _paeth(a, b, c):
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    return b if pb <= pc else c


def read_png(path):
    """Reads a non-interlaced 8-bit RGBA, RGB, gray or gray-alpha PNG, or an
    indexed one of any depth: what a pixel editor saves. Returns (w, h, pixels)."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:8] != SIGNATURE:
        raise ValueError(f"{path}: not a PNG")
    pos, idat, palette, trns, header = 8, b"", None, None, None
    while pos < len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        kind = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif kind == b"PLTE":
            palette = [tuple(body[i : i + 3]) for i in range(0, len(body), 3)]
        elif kind == b"tRNS":
            trns = body
        elif kind == b"IDAT":
            idat += body
    width, height, depth, ctype, _, _, interlace = header
    if interlace != 0 or (depth != 8 and not (ctype == 3 and depth in (1, 2, 4))):
        raise ValueError(f"{path}: unsupported PNG (depth {depth}, type {ctype})")
    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[ctype]
    stride = (width * channels * depth + 7) // 8
    step = max(1, channels * depth // 8)
    raw = zlib.decompress(idat)
    prev = bytearray(stride)
    pixels = []
    for y in range(height):
        base = y * (stride + 1)
        ftype = raw[base]
        line = bytearray(raw[base + 1 : base + 1 + stride])
        for i in range(stride):
            a = line[i - step] if i >= step else 0
            b = prev[i]
            c = prev[i - step] if i >= step else 0
            if ftype == 1:
                line[i] = (line[i] + a) & 255
            elif ftype == 2:
                line[i] = (line[i] + b) & 255
            elif ftype == 3:
                line[i] = (line[i] + ((a + b) >> 1)) & 255
            elif ftype == 4:
                line[i] = (line[i] + _paeth(a, b, c)) & 255
        prev = line
        for x in range(width):
            if depth < 8:
                shift = 8 - depth - (x * depth) % 8
                p = [(line[x * depth // 8] >> shift) & ((1 << depth) - 1)]
            else:
                p = line[x * channels : (x + 1) * channels]
            if ctype == 0:
                pixels.append((p[0], p[0], p[0], 255))
            elif ctype == 2:
                pixels.append((p[0], p[1], p[2], 255))
            elif ctype == 3:
                r, g, b = palette[p[0]]
                alpha = trns[p[0]] if trns and p[0] < len(trns) else 255
                pixels.append((r, g, b, alpha))
            elif ctype == 4:
                pixels.append((p[0], p[0], p[0], p[1]))
            else:
                pixels.append(tuple(p))
    return width, height, pixels


def shade_of(pixel):
    """The shade a checked pixel stands for (any alpha-0 pixel is shade 0)."""
    if pixel[3] == 0:
        return 0
    for shade, value in SHADES.items():
        if value == pixel:
            return shade
    raise ValueError(f"pixel {pixel} is not one of the four shades")


def read_grid(path):
    with open(path) as f:
        rows = [line.rstrip("\n") for line in f if line.strip()]
    size = len(rows)
    if size not in (FRAME, CHOOSER) or any(len(r) != size for r in rows):
        raise ValueError(f"{path}: not a square grid of {FRAME} or {CHOOSER}")
    bad = {ch for r in rows for ch in r} - set(".0123")
    if bad:
        raise ValueError(f"{path}: characters {sorted(bad)} are not '.' or 0-3")
    return [[0 if ch == "." else int(ch) for ch in r] for r in rows]


def write_frames(path, frames):
    size = len(frames[0])
    width = size * len(frames)
    pixels = [SHADES[frames[x // size][y][x % size]] for y in range(size) for x in range(width)]
    write_png(path, width, size, pixels)


def layouts(name):
    """Each of a creature's sheets: (file, frame size, the grid stems in order)."""
    family = FAMILY_OF[name]
    return [
        (f"{name}.png", FRAME, [f"{name}-{p}" for p in POSES]),
        (f"{name}-hats.png", FRAME, [f"{name}-hat-{h}" for h in HATS[family]]),
        (f"{name}-tricks.png", FRAME, [f"{name}-trick-{t}" for t in TRICKS]),
        (f"{name}-chooser.png", CHOOSER, [f"{name}-chooser"]),
    ]


def cmd_grids(grid_dir, art_dir):
    have = {os.path.splitext(e)[0] for e in os.listdir(grid_dir) if e.endswith(".txt")}
    os.makedirs(art_dir, exist_ok=True)
    for name in ROSTER:
        for file, _, stems in layouts(name):
            present = [s for s in stems if s in have]
            if not present:
                continue
            if present != stems[: len(present)]:
                raise ValueError(f"{file}: drafts {present} leave a gap in {stems}")
            write_frames(os.path.join(art_dir, file), [read_grid(os.path.join(grid_dir, s + ".txt")) for s in present])
            print(f"{file}  {len(present)} frames")


def drum_names(art_dir):
    """The drum sheet's six names, as its chars file's last line gives them."""
    with open(os.path.join(art_dir, DRUM_CHARS)) as f:
        lines = [line.strip() for line in f if line.strip() and not line.startswith("#")]
    return lines[-1].split()


def drum_frames(art_dir):
    """The six drum icons as grids of shades, left to right, refusing a sheet
    that is not six 16 x 16 cells of the four shades."""
    width, height, pixels = read_png(os.path.join(art_dir, DRUM_FILE))
    if height != DRUM_CELL or width != DRUM_CELL * len(DRUMS):
        raise ValueError(f"{DRUM_FILE}: {width} x {height} is not a row of {len(DRUMS)} x {DRUM_CELL} cells")
    strays = {p for p in pixels if p not in ALLOWED and p[3] != 0}
    if strays:
        raise ValueError(f"{DRUM_FILE}: {len(strays)} colors outside the four shades, e.g. {sorted(strays)[0]}")
    return frames_of(width, DRUM_CELL, pixels)


def frames_of(width, height, pixels):
    """A sheet's frames as grids of shades."""
    return [
        [[shade_of(pixels[y * width + f * height + x]) for x in range(height)] for y in range(height)]
        for f in range(width // height)
    ]


def tiles(grid):
    """A grid's 8 x 8 tiles in reading order, as shade tuples."""
    size = len(grid)
    return [
        tuple(grid[ty + y][tx + x] for y in range(8) for x in range(8))
        for ty in range(0, size, 8)
        for tx in range(0, size, 8)
    ]


def units(grid):
    """A grid's 8 x 16 units (a 32 x 32 frame has 8), in reading order, as shade tuples."""
    size = len(grid)
    return [
        tuple(grid[uy + y][ux + x] for y in range(16) for x in range(8))
        for uy in range(0, size, 16)
        for ux in range(0, size, 8)
    ]


def over(*layers):
    """Frames drawn in order, a later one's painted pixel replacing the one below."""
    out = [row[:] for row in layers[0]]
    for layer in layers[1:]:
        for y, row in enumerate(layer):
            for x, shade in enumerate(row):
                if shade:
                    out[y][x] = shade
    return out


PARTS = ("hats", "tricks")
FIXED = "tricks_fixed"
ZERO = (0, 0)


def parse_shifts(text, source, flair_count=None):
    """A NAME-shifts.json's text as {part: {pose: (dx, dy)}, "tricks_fixed":
    (sorted indexes)}, every part and pose present, zero where the file is
    silent, no trick fixed where it is silent. Refuses unknown keys, parts and
    poses, anything but a pair of integers, and a tricks_fixed that is not a
    list of trick indexes (below flair_count, when given)."""
    try:
        data = json.loads(text)
    except ValueError as e:
        raise ValueError(f"{source}: not JSON ({e})") from None
    if not isinstance(data, dict):
        raise ValueError(f"{source}: not an object of parts")
    shifts = {part: {pose: ZERO for pose in POSES} for part in PARTS}
    shifts[FIXED] = ()
    for part, poses in data.items():
        if part == FIXED:
            ok = isinstance(poses, list) and all(type(n) is int and n >= 0 for n in poses)
            if ok and flair_count is not None:
                ok = all(n < flair_count for n in poses)
            if not ok:
                within = f" below {flair_count}" if flair_count is not None else ""
                raise ValueError(f"{source}: {FIXED} is not a list of trick indexes{within}")
            shifts[FIXED] = tuple(sorted(set(poses)))
            continue
        if part not in PARTS:
            raise ValueError(f"{source}: unknown part {part!r}, expected one of {', '.join(PARTS)}")
        if not isinstance(poses, dict):
            raise ValueError(f"{source}: {part} is not an object of poses")
        for pose, pair in poses.items():
            if pose not in POSES:
                raise ValueError(f"{source}: unknown pose {pose!r} in {part}, expected one of {', '.join(POSES)}")
            ok = isinstance(pair, list) and len(pair) == 2 and all(type(n) is int for n in pair)
            if not ok:
                raise ValueError(f"{source}: {part} {pose} is not a pair of integers [dx, dy]")
            shifts[part][pose] = (pair[0], pair[1])
    return shifts


def read_shifts(art_dir, name):
    """A creature's shifts: all zero when it has no NAME-shifts.json."""
    path = os.path.join(art_dir, f"{name}-shifts.json")
    if not os.path.exists(path):
        return parse_shifts("{}", path)
    with open(path) as f:
        return parse_shifts(f.read(), os.path.basename(path), len(TRICKS))


def has_shifts(shifts):
    """Whether any offset is set; a tricks_fixed list alone moves nothing."""
    return any(pair != ZERO for part in PARTS for pair in shifts[part].values())


def shifted(grid, dx, dy):
    """The grid moved dx right and dy down, and how many painted pixels left
    the frame (they are dropped)."""
    if (dx, dy) == ZERO:
        return grid, 0
    size = len(grid)
    out = [[0] * size for _ in range(size)]
    lost = 0
    for y, row in enumerate(grid):
        for x, shade in enumerate(row):
            if not shade:
                continue
            nx, ny = x + dx, y + dy
            if 0 <= nx < size and 0 <= ny < size:
                out[ny][nx] = shade
            else:
                lost += 1
    return out, lost


def _look(shifts, part, pose, grid, flair=None):
    """A part's frame as it is drawn over the pose with this index; flair is
    a trick's index in its sheet, which a fixed trick is not moved by."""
    if shifts is None or (part == "tricks" and flair in shifts[FIXED]):
        return grid
    return shifted(grid, *shifts[part][POSES[pose]])[0]


class Store:
    """What the build stores for a parted sprite (09 ▸ Sprite parts, Revisions 25 and 26)."""

    def __init__(self, units, slots, entries):
        self.units, self.slots, self.entries = units, slots, entries
        self.unit_bytes = 32 * units
        width = 1 if units <= 255 else 2  # one value is left for "blank"
        self.index_bytes = width * entries + 3 * slots


def store(rows, hats, tricks, shifts=None):
    """The distinct composed units and the index of a sprite whose parts are
    who (one row of pose frames per variant), hat and trick (per who
    variant, the trick's `plain` first): every pose under every look, each
    unit kept once; a slot (`slots`) has one entry for each combination of
    the variants of the parts that draw in it, since the cells that share
    it have the same. `shifts`, one per row (see `parse_shifts`), moves
    each hat and trick by its pose's offset before it is drawn."""
    kept = set()
    for p in range(len(rows[0])):
        composed = [
            units(over(row[p], _look(sh, "hats", p, h), _look(sh, "tricks", p, t, k - 1)))
            for row, hs, ts, sh in zip(rows, hats, tricks, shifts or [None] * len(rows))
            for h in hs
            for k, t in enumerate(ts)
        ]
        for i in range(len(composed[0])):
            kept |= {c[i] for c in composed if any(c[i])}
    counts = slots(rows, hats, tricks)
    hat, trick = _draws(hats), _draws(tricks)
    entries = sum(
        n * len(rows) * (len(hats[0]) if hat[i] else 1) * (len(tricks[0]) if trick[i] else 1)
        for i, n in enumerate(counts)
    )
    return Store(len(kept), sum(counts), entries)


def print_lost(name, look, shifts):
    """Warns of each part frame that has a painted pixel shifted out of its frame."""
    _, hats, tricks = look
    for part, frames in (("hats", hats), ("tricks", tricks[1:])):
        for i, grid in enumerate(frames):
            if part == "tricks" and i in shifts[FIXED]:
                continue
            for pose in POSES:
                lost = shifted(grid, *shifts[part][pose])[1]
                if lost:
                    print(f"WARN {name}: {part} frame {i} loses {lost} pixel{'s' if lost > 1 else ''} shifted out in {pose}")


def cmd_check(art_dir):
    failures = 0
    files = {e for e in os.listdir(art_dir) if e.endswith(".png")}
    known, looks, shifts = set(), {}, {}
    for name in ROSTER:
        sheets = {}
        for file, size, stems in layouts(name):
            known.add(file)
            if file not in files:
                continue
            width, height, pixels = read_png(os.path.join(art_dir, file))
            problems = []
            if height != size or width % size:
                problems.append(f"size {width} x {height} is not a row of {size} x {size} frames")
            elif width // size != len(stems):
                problems.append(f"{width // size} frames, not {len(stems)}")
            strays = {p for p in pixels if p not in ALLOWED and p[3] != 0}
            if strays:
                problems.append(f"{len(strays)} colors outside the four shades, e.g. {sorted(strays)[0]}")
            if problems:
                failures += 1
                print(f"FAIL {file}: {'; '.join(problems)}")
                continue
            sheets[file] = frames_of(width, height, pixels)
            distinct = {t for f in sheets[file] for t in tiles(f) if any(t)}
            print(f"ok   {file}: {width // size} frames, {len(distinct)} distinct tiles")
        if not sheets:
            continue
        missing = [file for file, _, _ in layouts(name) if file not in sheets]
        if missing:
            failures += 1
            print(f"FAIL {name}: no good {', '.join(missing)}")
            continue
        poses = sheets[f"{name}.png"][: len(SPRITE_POSES)]
        plain = [[0] * FRAME for _ in range(FRAME)]
        looks[name] = (poses, sheets[f"{name}-hats.png"], [plain] + sheets[f"{name}-tricks.png"])
        try:
            shifts[name] = read_shifts(art_dir, name)
        except ValueError as e:
            failures += 1
            print(f"FAIL {e}")
            shifts[name] = None
            continue
        if has_shifts(shifts[name]):
            print(f"ok   {name}-shifts.json")
            print_lost(name, looks[name], shifts[name])
        s = store(*([part] for part in looks[name]), [shifts[name]])
        print(f"     {name}: {s.units} distinct 8 x 16 units ({s.unit_bytes} bytes) in its {len(SPRITE_POSES)} poses")
    if len(looks) == len(ROSTER) and all(shifts.values()):
        each = sum(store(*([part] for part in looks[n]), [shifts[n]]).units for n in ROSTER)
        print(f"all {len(ROSTER)} creatures: {each} distinct 8 x 16 units, {32 * each} bytes")
        for family, names in FAMILIES.items():
            s = store(*([looks[n][k] for n in names] for k in range(3)), [shifts[n] for n in names])
            print(f"{family} sprite: {s.units} units, {s.unit_bytes} bytes; "
                  f"index {s.slots} slots, {s.entries} entries, {s.index_bytes} bytes")
        band = 0
        for family, names in FAMILIES.items():
            parts = [[looks[n][k] for n in names] for k in range(3)]
            n, t = sum(slots(*parts)), sprite_part_tiles(*parts)
            band += 2 * n * list(SPRITES.values()).count(family)
            print(f"{family} sprite slots: {n}, {2 * n} tiles "
                  f"(who {t['who']}, hat {t['hat']}, trick {t['trick']})")
        sprites = ", ".join(f"{s} {f}" for s, f in SPRITES.items())
        print(f"band ({sprites}): {band} tiles of the 128 objects have to themselves")
    known.add(DRUM_FILE)
    if DRUM_FILE not in files:
        failures += 1
        print(f"FAIL {DRUM_FILE}: the drums' sheet is missing")
    else:
        try:
            names = drum_names(art_dir)
            if names != DRUMS:
                raise ValueError(f"{DRUM_CHARS}: {names}, not the kit's {DRUMS}")
            frames = drum_frames(art_dir)
        except (OSError, ValueError) as e:
            failures += 1
            print(f"FAIL {e}")
        else:
            distinct = {t for f in frames for t in tiles(f) if any(t)}
            print(f"ok   {DRUM_FILE}: {len(frames)} drums, {len(distinct)} distinct tiles")
    for file in sorted(files - known):
        failures += 1
        print(f"FAIL {file}: not a sheet of any creature in the roster")
    for file in sorted(e for e in os.listdir(art_dir) if e.endswith("-shifts.json")):
        if file[: -len("-shifts.json")] not in ROSTER:
            failures += 1
            print(f"FAIL {file}: not a creature in the roster")
    if failures:
        print(f"{failures} failures")
        return 1
    return 0

# A 3 x 5 face for the contact sheet's captions, capitals, digits and '-'.
GLYPHS = {
    "A": "010101111101101", "B": "110101110101110", "C": "011100100100011",
    "D": "110101101101110", "E": "111100110100111", "F": "111100110100100",
    "G": "011100101101011", "H": "101101111101101", "I": "111010010010111",
    "J": "001001001101010", "K": "101101110101101", "L": "100100100100111",
    "M": "101111111101101", "N": "110101101101101", "O": "010101101101010",
    "P": "110101110100100", "Q": "010101101110011", "R": "110101110101101",
    "S": "011100010001110", "T": "111010010010010", "U": "101101101101111",
    "V": "101101101101010", "W": "101101111111101", "X": "101101010101101",
    "Y": "101101010010010", "Z": "111001010100111", "-": "000000111000000",
    " ": "000000000000000",
}


def cmd_sheet(art_dir, out_png, scale=3):
    rows = []
    for name in ROSTER:
        path = os.path.join(art_dir, f"{name}.png")
        if not os.path.exists(path):
            continue
        poses = frames_of(*read_png(path))
        cells = list(poses)
        shifts = read_shifts(art_dir, name)
        for part in ("hats", "tricks"):
            path = os.path.join(art_dir, f"{name}-{part}.png")
            if os.path.exists(path):
                for index, frame in enumerate(frames_of(*read_png(path))):
                    frame = _look(shifts, part, 0, frame, index)
                    cells.append([[p or r for p, r in zip(prow, rrow)] for prow, rrow in zip(frame, poses[0])])
        path = os.path.join(art_dir, f"{name}-chooser.png")
        if os.path.exists(path):
            cells.append(frames_of(*read_png(path))[0])
        rows.append((name, cells))
    try:
        rows.append(("drums", drum_frames(art_dir)))
    except (OSError, ValueError):
        pass
    gap, caption = 6, 16
    cell = FRAME * scale + gap
    columns = max(len(cells) for _, cells in rows)
    width = gap + columns * cell
    height = gap + len(rows) * (FRAME * scale + caption + gap)
    canvas = [(255, 255, 255, 255)] * (width * height)

    def dot(x, y, color):
        if 0 <= x < width and 0 <= y < height:
            canvas[y * width + x] = color

    for r, (name, cells) in enumerate(rows):
        y0 = gap + r * (FRAME * scale + caption + gap)
        for i, grid in enumerate(cells):
            x0 = gap + i * cell
            for y, line in enumerate(grid):
                for x, shade in enumerate(line):
                    color = (255, 255, 255, 255) if shade == 0 else SHADES[shade]
                    for sy in range(scale):
                        for sx in range(scale):
                            dot(x0 + x * scale + sx, y0 + y * scale + sy, color)
            size = len(grid) * scale
            for x in range(size):  # a hairline under each cell marks its edge
                dot(x0 + x, y0 + size, (220, 220, 220, 255))
        ty = y0 + FRAME * scale + 4
        for c, ch in enumerate(name.upper()):
            for b, bit in enumerate(GLYPHS.get(ch, GLYPHS[" "])):
                if bit == "1":
                    for sy in range(2):
                        for sx in range(2):
                            dot(gap + c * 8 + (b % 3) * 2 + sx, ty + (b // 3) * 2 + sy, (0, 0, 0, 255))
    write_png(out_png, width, height, canvas)
    print(f"wrote {out_png} ({width} x {height})")


def family_sheets(art_dir):
    """Each family's three sheets as `assemble` writes them: {file: rows of frames}."""
    sheets = {}
    for family, names in FAMILIES.items():
        poses, hats, tricks = [], [], []
        for name in names:
            poses.append(frames_of(*read_png(os.path.join(art_dir, f"{name}.png")))[: len(SPRITE_POSES)])
            hats.append(frames_of(*read_png(os.path.join(art_dir, f"{name}-hats.png"))))
            plain = [[0] * FRAME for _ in range(FRAME)]
            tricks.append([plain] + frames_of(*read_png(os.path.join(art_dir, f"{name}-tricks.png"))))
        sheets[f"{family}.png"] = poses
        sheets[f"{family}-hats.png"] = hats
        sheets[f"{family}-tricks.png"] = tricks
    return sheets


def write_rows(path, rows):
    """Writes rows of 32 x 32 frames as one sheet: the rows down, the frames across."""
    width, height = FRAME * len(rows[0]), FRAME * len(rows)
    pixels = [SHADES[rows[y // FRAME][x // FRAME][y % FRAME][x % FRAME]] for y in range(height) for x in range(width)]
    write_png(path, width, height, pixels)


def read_rows(path):
    width, height, pixels = read_png(path)
    return [frames_of(width, FRAME, pixels[r * FRAME * width : (r + 1) * FRAME * width]) for r in range(height // FRAME)]


def _slot_classes(rows, hats, tricks):
    """For each unit position, the slots its frames take (04 §7 ▸ Sprite
    parts, Revision 168): frames share a slot where their base unit there is
    the same for every variant of the first part (`rows`), since the later
    parts draw alike over every frame; a cell no look paints takes none.
    Each slot is the tuple of its base units, one a first-part variant."""
    later = [a or b for a, b in zip(_draws(hats), _draws(tricks))]
    out = []
    for i, drawn in enumerate(later):
        bases = [tuple(units(row[p])[i] for row in rows) for p in range(len(rows[0]))]
        out.append(sorted({b for b in bases if drawn or any(any(u) for u in b)}))
    return out


def _draws(rows):
    """For each unit position, whether any frame of `rows` paints there."""
    frames = [f for row in rows for f in row]
    return [any(group) for group in zip(*[[any(u) for u in units(f)] for f in frames])]


def slots(rows, hats, tricks):
    """How many video-memory slots (two tiles each) each unit position takes."""
    return [len(c) for c in _slot_classes(rows, hats, tricks)]


def sprite_part_tiles(rows, hats, tricks):
    """Two tiles for each slot a part draws in (a later part draws in a unit
    when any of its variants paints a pixel there, and the first part in
    every slot, since each of its variants has its own drawing of the later
    parts; a unit streams whole): the most an assignment of that part puts
    in the stream (question 484 (a))."""
    classes = _slot_classes(rows, hats, tricks)

    def over(part):
        return 2 * sum(len(c) for c, d in zip(classes, _draws(part)) if d)
    return {
        "who": 2 * sum(len(c) for c in classes),
        "hat": over(hats),
        "trick": over(tricks),
    }


def part_tiles(art_dir):
    """`sprite_part_tiles` for each family's sprite."""
    return {f: sprite_part_tiles(*parts) for f, parts in _families(family_sheets(art_dir)).items()}


def band_tiles(art_dir):
    """The object tiles the app's four sprites take, two a slot."""
    families = _families(family_sheets(art_dir))
    return sum(2 * sum(slots(*families[f])) for f in SPRITES.values())


def _families(sheets):
    return {f: (sheets[f"{f}.png"], sheets[f"{f}-hats.png"], sheets[f"{f}-tricks.png"]) for f in FAMILIES}


def cmd_assemble(art_dir, out_dir):
    for name in ROSTER:
        if has_shifts(read_shifts(art_dir, name)):
            print(f"NOTE {name}: shifts are not in the assembled sheets (a part's frames are the same over every pose)")
    os.makedirs(out_dir, exist_ok=True)
    for file, rows in family_sheets(art_dir).items():
        write_rows(os.path.join(out_dir, file), rows)
        print(f"{file}  {len(rows)} creatures x {len(rows[0])} frames")
    for family, counts in part_tiles(art_dir).items():
        print(f"{family}: who draws in {counts['who']} tiles, a hat in {counts['hat']}, a trick in {counts['trick']}")


def cmd_assemble_check(art_dir, out_dir):
    stale = 0
    for file, rows in family_sheets(art_dir).items():
        path = os.path.join(out_dir, file)
        if not os.path.exists(path) or read_rows(path) != rows:
            stale += 1
            print(f"STALE {path}: not what `assemble {art_dir} {out_dir}` writes")
    return 1 if stale else 0


def main(argv):
    if len(argv) == 3 and argv[0] == "assemble":
        cmd_assemble(argv[1], argv[2])
        return 0
    if len(argv) == 4 and argv[:2] == ["assemble", "--check"]:
        return cmd_assemble_check(argv[2], argv[3])
    if len(argv) == 3 and argv[0] == "grids":
        cmd_grids(argv[1], argv[2])
        return 0
    if len(argv) == 2 and argv[0] == "check":
        return cmd_check(argv[1])
    if len(argv) in (3, 4) and argv[0] == "sheet":
        cmd_sheet(argv[1], argv[2], int(argv[3]) if len(argv) == 4 else 3)
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
