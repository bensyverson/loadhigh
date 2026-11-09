"""S3(b): runs 1-5 with a gbcli shot every frame, each frame checked against
the picture of one tick rendered from a model of the test's writes.

The model mirrors rom/b*/main.asm (the interpreter's view: a tick's writes
are in that tick's picture, and a `double` redraw's flip in the picture of the
tick whose drain reaches it, 04 §7). The lanes runs take theirs from the drain
model in s3lanes.py. Tiles, ColPat and Palettes are parsed from
include/harness.inc.
"""

import json
import os
import struct
import subprocess
import zlib

import s3
import s3lanes
from s3raster import REG_RUNS, drain_timing, register_check

FRAMES = 600
WARMUP = 20


# --- data parsed from the asm ------------------------------------------------

def parse_harness():
    src = open(os.path.join(s3.HERE, "include", "harness.inc")).read().splitlines()
    tiles, colpat, pals, mode = [], [], None, None
    for line in src:
        t = line.strip()
        if t.startswith("Palettes:"):
            mode = "pal"
        elif t.startswith("ColPat:"):
            mode = "col"
        elif t.startswith("Tiles:"):
            mode = "tiles"
        elif mode == "pal" and t.startswith("db"):
            pals = [int(x.strip().lstrip("$"), 16) for x in t[2:].split(",")]
            mode = None
        elif mode == "col" and t.startswith("db"):
            colpat += [int(x) for x in t[2:].split(",")]
        elif mode == "col" and not t.startswith("db"):
            mode = None
        elif mode == "tiles" and t.startswith("dw `"):
            tiles.append([int(ch) for ch in t[4:12]])
    assert len(colpat) == 32 and len(tiles) % 8 == 0
    return [tiles[i:i + 8] for i in range(0, len(tiles), 8)], colpat, pals


TILES, COLPAT, PALS = parse_harness()
OBJ_TILE, OBJ0_Y, OBJ1_Y = 12, 40, 90


def fade(pal, k):
    out = 0
    for i in range(4):
        s = (pal >> (2 * i)) & 3
        out |= max(s - k, 0) << (2 * i)
    return out


# --- per-run models: writes(t) -> list of (row, col, [tiles]); fade(t) -> k --

def base_grid():
    return [[COLPAT[(c + 3 * r) & 31] for c in range(32)] for r in range(32)]


def w_run1(t):
    v = 6 + ((t >> 5) & 1)
    out = []
    for k in range(8):
        idx = (8 * t + k) & 255
        out.append((idx >> 4, (idx & 15) * 2, [v, v]))
    return out


def rect(rows, col, v):
    return [(r, col, [v] * 20) for r in rows]


def w_run2(t):
    if t % 64 == 40:
        # statement tick: the settile, then (between ticks T and T+1) the body
        return [(5, 5, [10])] + rect(range(18), 0, 6 + ((t >> 6) & 1))
    return []


def w_run3(t):
    c, cyc = t & 31, t >> 5
    if c == 10:
        return rect(range(18), 0, 6 + (cyc & 1))       # redraw A commits (flip)
    if c == 16:
        # redraw B commits at c = 13; its flip shows when the tick-locked drain
        # reaches it, behind A's catch-up twins (rec-double-flip, 04 §7)
        return rect(range(18), 12, 8 + (cyc & 1))
    return []


def w_run3_hud(t):
    """Run 3 under a top HUD: the background sits one map row lower (K4)."""
    return [(r + 1, c, v) for (r, c, v) in w_run3(t)]


def w_run4(t):
    c = t & 63
    if c == 24:
        return [(4, 2, [10] * 16)]
    if c == 25:
        return rect(range(18), 0, 6 + ((t >> 6) & 1))
    return []


def w_run4_hud(t):
    """Run 4 into a scene with a top HUD: the background one map row lower."""
    return [(r + 1, c, v) for (r, c, v) in w_run4(t)]


def k_run4(t):
    c = t & 63
    if 9 <= c <= 24:
        return 1 + (c - 9) // 4
    if c == 25:
        return 4
    if 26 <= c <= 41:
        return 3 - (c - 26) // 4
    return 0


def w_run5(t):
    if t % 32 == 16:
        v = 10 + ((t >> 5) & 1)
        return [(r, 0, [v] * 32) for r in range(2, 10)]
    return []


RUNS = {
    "b1_group": (w_run1, None),
    "b2_cut": (w_run2, None),
    "b3_double": (w_run3, None),
    "b4_fade": (w_run4, k_run4),
    "b5_overb": (w_run5, None),
    "b3h_double_hud": (w_run3_hud, None),   # run 3 with a top HUD (leaf PrGFJK)
    # leaf GDCyO9 (R17, R18 evidence gaps):
    "b4h_fade_hud": (w_run4_hud, k_run4),   # run 4 into a scene with a top HUD
    "b3l_double_lag": (w_run3, None),       # run 3, forced lag, tick-locked
    "b3hl_double_hud_lag": (w_run3_hud, None),  # + top HUD: the lag-frame restore
    "b6_lanes": (s3lanes.MODELS[170].writes, None),   # two lanes, HUD writes, `pending`
    # probes at B = 156 (part 10's formula with the 59 M lane switch; not the design's B)
    "p_b6_lanes_b156": (s3lanes.MODELS[156].writes, None),
    "p_b6l_lanes_lag_b156": (s3lanes.MODELS[156].writes, None),   # under forced lag
}
# Each guard removed, checked against the unchanged model: each must fail.
MUTATIONS = {
    "m_b2_noflush": (w_run2, None),      # K1: no flush before the cut body
    "m_b3_notwins": (w_run3, None),      # C8: no catch-up twins
    "m_b3_lcdcshadow": (w_run3, None),   # K3: restore takes bit 3 from the shadow
    "m_b3h_splitconst": (w_run3_hud, None),  # K3: the split writes a constant LCDC
    "m_b3l_notick": (w_run3, None),      # forced lag with the per-frame drain
    "m_b3hl_norestore": (w_run3_hud, None),  # no register restore on a lag frame
    "m_p_b6_fifo_b156": (s3lanes.MODELS[156].writes, None),  # one FIFO: HUD behind the twins
}
# Runs with the top HUD: window row 0 (tile 11) on lines 0..7, objects off
# there, the background at SCY = 8.
HUD_TILE = 11
HUD_RUNS = {name: (lambda t: [HUD_TILE] * 20) for name in (
    "b3h_double_hud", "m_b3h_splitconst", "b4h_fade_hud", "b3hl_double_hud_lag",
    "m_b3hl_norestore")}
LANES_B = {"b6_lanes": 170, "p_b6_lanes_b156": 156, "p_b6l_lanes_lag_b156": 156,
           "m_p_b6_fifo_b156": 156}
HUD_RUNS.update({name: s3lanes.MODELS[b].hud_row for name, b in LANES_B.items()})
# Runs that log `pending` at each Publish (wPendLast), checked against the model.
PENDING_RUNS = {name: s3lanes.MODELS[b].pending for name, b in LANES_B.items()
                if not name.startswith("m_")}
# Runs whose drain markers are rastered: the tick lock (one drain per published
# tick, none on a lag frame) and the lanes (the double lane's end vs the deadline).
DRAIN_TIMING_RUNS = {"b3l_double_lag", "m_b3l_notick",
                     *(n for n in LANES_B if not n.startswith("m_"))}
STAT_RUNS = {"b3h_double_hud", "m_b3h_splitconst", "b4h_fade_hud", "b3hl_double_hud_lag",
             "m_b3hl_norestore", *LANES_B}


# --- rendering ---------------------------------------------------------------

def render(grid, t, k, hud=None):
    """hud: the window row's 20 tiles on lines 0..7, or None for no HUD."""
    scx = t & 255
    scy = 8 if hud else 0
    p = (t >> 3) & 3
    bgp, obp = fade(PALS[p], k), fade(PALS[p + 1], k)
    shade_bg = [(bgp >> (2 * i)) & 3 for i in range(4)]
    shade_ob = [(obp >> (2 * i)) & 3 for i in range(4)]
    img = []
    for y in range(144):
        line = bytearray(160)
        if hud and y < 8:
            for x in range(160):
                line[x] = shade_bg[TILES[hud[x >> 3]][y][x & 7]]
            img.append(line)
            continue
        by = (y + scy) & 255
        row_tiles, ty = grid[(by >> 3) & 31], by & 7
        for x in range(160):
            bx = (x + scx) & 255
            line[x] = shade_bg[TILES[row_tiles[bx >> 3]][ty][bx & 7]]
        img.append(line)
    b = t & 127
    for sx, sy in ((b + 8, OBJ0_Y), (135 - b, OBJ1_Y)):
        for dy in range(16):
            tile = TILES[OBJ_TILE + (dy >> 3)][dy & 7]
            for dx in range(8):
                ci = tile[dx]
                x = sx + dx
                if ci and 0 <= x < 160 and not (hud and sy + dy < 8):
                    img[sy + dy][x] = shade_ob[ci]
    return [bytes(r) for r in img]


# --- PNG ---------------------------------------------------------------------

def read_png(path):
    data = open(path, "rb").read()
    assert data[:8] == b"\x89PNG\r\n\x1a\n"
    pos, idat, plte = 8, b"", None
    while pos < len(data):
        n, typ = struct.unpack(">I4s", data[pos:pos + 8])
        body = data[pos + 8:pos + 8 + n]
        if typ == b"IHDR":
            w, h, depth, ctype = struct.unpack(">IIBB", body[:10])
        elif typ == b"PLTE":
            plte = [tuple(body[i:i + 3]) for i in range(0, n, 3)]
        elif typ == b"IDAT":
            idat += body
        pos += 12 + n
    assert depth == 8 or ctype in (0, 3), (depth, ctype)
    bpp = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[ctype]
    stride = w * bpp if depth == 8 else (w * depth + 7) // 8
    raw, prev, rows = zlib.decompress(idat), bytearray(stride), []
    for y in range(h):
        f, line = raw[y * (stride + 1)], bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            a = line[i - bpp] if i >= bpp else 0
            b, c = prev[i], prev[i - bpp] if i >= bpp else 0
            if f == 1:
                line[i] = (line[i] + a) & 255
            elif f == 2:
                line[i] = (line[i] + b) & 255
            elif f == 3:
                line[i] = (line[i] + (a + b) // 2) & 255
            elif f == 4:
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                pr = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
                line[i] = (line[i] + pr) & 255
        prev = line
        if depth < 8:
            per = 8 // depth
            line = [(line[x // per] >> (8 - depth * (x % per + 1))) & ((1 << depth) - 1)
                    for x in range(w)]
        if ctype == 3:
            rows.append([plte[v] for v in line])
        elif ctype == 0:
            rows.append([(v, v, v) for v in line])
        else:
            rows.append([tuple(line[i:i + 3]) for i in range(0, stride, bpp)])
    return rows


# --- the run -----------------------------------------------------------------

def capture(work, name):
    rom = s3.build(work, name)
    session = name.lower().replace("_", "-")
    if not os.environ.get("S3_REUSE"):
        s3.fresh_session(work, name, rom)
    shots = os.path.join(work, "shots", name)
    os.makedirs(shots, exist_ok=True)
    reads = ["u16[wShownTick]", "u16[wTicks]", "[wLcdOff]", "u16[wTear]",
             "u16[wTearUnallowed]", "[wOverflow]", "u16[wVBlanks]"]
    if name in STAT_RUNS:
        reads.append("[wLagFrames]")
    if name in PENDING_RUNS:
        reads += ["[wPendLast]", "u16[wTickPub]"]
    lines = [{"id": "warm", "op": "run", "args": {"frames": WARMUP}}]
    for f in range(FRAMES):
        lines.append({"id": f"f{f}", "op": "run", "args": {
            "frames": 1, "read": reads,
            "shot": {"path": os.path.join(shots, f"{f:04d}.png"), "scale": 1, "any_frame": True}}})
    batch = os.path.join(work, f"{name}.jsonl")
    with open(batch, "w") as fh:
        fh.write("\n".join(json.dumps(l) for l in lines) + "\n")
    saved = os.path.join(work, f"{name}.out.jsonl")
    if os.environ.get("S3_REUSE") and os.path.exists(saved):
        out = open(saved).read()        # re-check the last capture without re-running
    else:
        out = subprocess.run([s3.GBCLI, "batch", "-F", batch, "--session", session, "--rom",
                              rom, "--json"], cwd=work, capture_output=True, text=True).stdout
        open(saved, "w").write(out)
    resp = [json.loads(l) for l in out.splitlines() if l.startswith("{")]
    frames = []
    for r in resp:
        if not r["id"].startswith("f"):
            continue
        if not r.get("ok"):
            raise SystemExit(f"{name} {r['id']}: {r}")
        res = r["result"]
        vals = {x["expr"]: x["value"] for x in res["reads"]}
        frames.append((int(r["id"][1:]), vals, res["shot"]))
    probe = s3.gbcli(work, "read", *[f"[wProbe+{i}]" for i in range(16)], "[wProbeN]",
                     "--session", session)["result"]["reads"]
    return frames, shots, [x["value"] for x in probe]


def check(work, name):
    writes, kf = {**RUNS, **MUTATIONS}[name]
    frames, shots, probe = capture(work, name)
    last_tick = max(v["u16[wShownTick]"] for _, v, _ in frames) + 2
    grids, g = [], base_grid()
    for t in range(last_tick + 1):
        for (r, c, vals) in writes(t):
            for i, v in enumerate(vals):
                g[r][c + i] = v
        grids.append([row[:] for row in g])
    # screen colors -> shades: lightest is shade 0 (DMG); learned from tick 0's render
    lut = {}
    stats = {"match": 0, "white": 0, "other_tick": [], "mismatch": [], "white_frames": []}
    cache = {}

    hudf = HUD_RUNS.get(name)

    def expected(t, gi=None):
        key = (t, gi)
        if key not in cache:
            cache[key] = render(grids[t if gi is None else gi], t, kf(t) if kf else 0,
                                hudf(t) if hudf else None)
        return cache[key]

    for f, vals, shot in frames:
        rows = read_png(os.path.join(shots, f"{f:04d}.png"))
        if not lut:
            colors = sorted({px for r in rows for px in r}, key=lambda c: -sum(c))
            if len(colors) == 4:
                lut.update({c: i for i, c in enumerate(colors)})
        colors = {px for r in rows for px in r}
        t0 = vals["u16[wShownTick]"]
        if lut and colors <= lut.keys():
            img = [bytes(lut[px] for px in r) for r in rows]
            if img == expected(t0):
                stats["match"] += 1
                continue
        if len(colors) == 1 and (not lut or lut.get(next(iter(colors))) == 0):
            stats["white"] += 1
            stats["white_frames"].append((f, shot.get("frame"), vals["[wLcdOff]"], t0))
            continue
        if not lut:
            raise SystemExit(f"{name}: no 4-color calibration frame before frame {f}")
        if not colors <= lut.keys():
            raise SystemExit(f"{name} frame {f}: colors {colors} outside {lut}")
        hit = None
        for t in range(max(0, t0 - 3), min(last_tick, t0 + 2) + 1):
            if img == expected(t):
                hit = ("tick", t)
                break
        if hit is None:
            for gi in range(t0 - 1, max(-1, t0 - 12), -1):
                if img == expected(t0, gi):
                    hit = ("bg-lag", t0 - gi)
                    break
        if hit and hit[0] == "tick":
            stats["other_tick"].append((f, t0, hit[1]))
        else:
            diff = sum(1 for a, b in zip(img, expected(t0)) for x, y in zip(a, b) if x != y)
            stats["mismatch"].append((f, t0, hit, diff))
    last = frames[-1][1]
    # lag frames: frames whose VBlank applied no publication (shown tick unchanged)
    shown = [v["u16[wShownTick]"] for _, v, _ in frames]
    lag = sum(1 for a, b in zip(shown, shown[1:]) if a == b)
    extra = f"; frames with no new tick {lag}"
    if name in STAT_RUNS:
        extra += f", StatLagRestore entries {(frames[-1][1]['[wLagFrames]'] - frames[0][1]['[wLagFrames]']) & 255} (mod 256)"
    if name in PENDING_RUNS:
        model = PENDING_RUNS[name]
        seen = {v["u16[wTickPub]"]: v["[wPendLast]"] for _, v, _ in frames}
        bad = [(t, p, model[t]) for t, p in sorted(seen.items()) if bool(p) != model[t]]
        stats["pending_bad"] = bad
        extra += (f"; pending checked on {len(seen)} ticks ({sum(1 for p in seen.values() if p)} true),"
                  f" {len(bad)} differ from the model")
        for row in bad[:10]:
            print("  pending differs (tick, rom, model):", row)
    print(f"{name}: {len(frames)} frames; match shown tick {stats['match']}, "
          f"white {stats['white']}, other tick {len(stats['other_tick'])}, "
          f"no single-tick match {len(stats['mismatch'])}; "
          f"wTear {last['u16[wTear]']}, wTearUnallowed {last['u16[wTearUnallowed]']}, "
          f"overflow {last['[wOverflow]']}, ticks {last['u16[wTicks]']}; probes {probe}" + extra)
    for row in stats["other_tick"][:10]:
        print("  other tick (frame, shown, matched):", row)
    for row in stats["mismatch"][:20]:
        print("  mismatch (frame, shown, best, pixels differing):", row)
    if name in REG_RUNS:
        stats["registers"] = register_check(work, name, FRAMES)
    if name in DRAIN_TIMING_RUNS:
        drain_timing(work, name, FRAMES)
    wf = stats["white_frames"]
    runs, cur = [], []
    for item in wf:
        if cur and item[0] != cur[-1][0] + 1:
            runs.append(cur)
            cur = []
        cur.append(item)
    if cur:
        runs.append(cur)
    for r in runs[:12]:
        print(f"  white frames {r[0][0]}..{r[-1][0]} ({len(r)}): " +
              "; ".join(f"{fr} {lab} lcdoff={lo} shown={st}" for fr, lab, lo, st in r))
    return stats


def cmd_b(work):
    """S3_ONLY="name name ..." runs a subset."""
    os.makedirs(work, exist_ok=True)
    names = os.environ.get("S3_ONLY", "").split() or [*RUNS, *MUTATIONS]
    for name in names:
        check(work, name)
