"""S3(d): the line-7 HUD split under load (rom/d_split, include/d_split.inc).

Each ROM is built as the project spikes/s3/music with rom/<name> as a second
--src, so gbcli converts the template song and links hUGEDriver beside it.
Checks, per design part 10 ▸ S3(d):
  - the split's WX and LCDC writes (SplitWX, SplitLCDC) land at
    ticks_into_line >= 530 on line 7 or < 160 on line 8, in every frame;
  - the HUD's bottom edge (the first line that is not window) is the same
    line in every one of 600 per-frame shots;
  - every shot equals the model's picture of the tick it shows (no
    corrupted frame);
  - the driver's sound writes, as (frame offset, register, value) from its
    first tick, equal those of gbcli's own template ROM playing the same song
    (no audio dropout).
Two mutations must fail: m_d_late (the split one line late) and
m_d_bankorder (MBC register before wCurBank: BankSpin must count errors).
"""

import json
import os
import shutil
import subprocess

import s3
import s3b
from s3cd import FRAMES, WARMUP, by_frame

MUSIC = os.path.join(s3.HERE, "music")
D_ROMS = ("d_split", "m_d_late", "m_d_bankorder")
HUD_TILE, LATE_TILE, HUD_OBJ_X = 11, 9, 80
D_BOUND, D_NEXT = 530, 160
TICKS_PER_FRAME = 154 * s3.TICKS_PER_LINE      # 140,448
SPLIT_LINE = 7
TILES, PALS = s3b.TILES, s3b.PALS


def build_music(work, name):
    out = os.path.join(work, "build", f"{name}.gb")
    p = subprocess.run([s3.GBCLI, "build", MUSIC, "--src", "src", "--src", f"../rom/{name}",
                        "--include", "include", "--include", "../include", "--out", out],
                       capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(f"build {name} failed:\n{p.stdout}{p.stderr}")
    return out


def d_writes(t):
    v = 6 + (t & 1)
    return [(r, 0, [v] * 16) for r in range(2, 9)] + [(9, 0, [v] * 19)]


def shades(t):
    p = (t >> 3) & 3
    return ([(PALS[p] >> (2 * i)) & 3 for i in range(4)],
            [(PALS[p + 1] >> (2 * i)) & 3 for i in range(4)])


def window_line(y, sb):
    tile = HUD_TILE if y < 8 else LATE_TILE
    return bytes(sb[TILES[tile][y & 7][x & 7]] for x in range(160))


def render_hud(grid, t):
    """Window row 0 (HUD_TILE) on lines 0..7 with objects off; below, the
    background at SCX = t and three objects (the third only from line 8)."""
    sb, so = shades(t)
    scx = t & 255
    img = []
    for y in range(144):
        if y < 8:
            img.append(bytearray(window_line(y, sb)))
            continue
        row, line = grid[(y >> 3) & 31], bytearray(160)
        for x in range(160):
            bx = (x + scx) & 255
            line[x] = sb[TILES[row[bx >> 3]][y & 7][bx & 7]]
        img.append(line)
    b = t & 127
    for sx, sy in ((b + 8, s3b.OBJ0_Y), (135 - b, s3b.OBJ1_Y), (HUD_OBJ_X, 0)):
        for dy in range(16):
            if sy + dy < 8:
                continue
            tile = TILES[s3b.OBJ_TILE + (dy >> 3)][dy & 7]
            for dx in range(8):
                if tile[dx] and 0 <= sx + dx < 160:
                    img[sy + dy][sx + dx] = so[tile[dx]]
    return [bytes(r) for r in img]


def capture_shots(work, name, rom, reads):
    session = name.replace("_", "-") + "-shots"
    s3.gbcli(work, "sessions", "rm", session, check=False)
    shots = os.path.join(work, "shots", name)
    os.makedirs(shots, exist_ok=True)
    lines = [{"id": "warm", "op": "run", "args": {"frames": WARMUP}}]
    for f in range(FRAMES):
        lines.append({"id": f"f{f}", "op": "run", "args": {
            "frames": 1, "read": reads,
            "shot": {"path": os.path.join(shots, f"{f:04d}.png"), "scale": 1, "any_frame": True}}})
    batch = os.path.join(work, f"{name}.jsonl")
    with open(batch, "w") as fh:
        fh.write("\n".join(json.dumps(l) for l in lines) + "\n")
    out = subprocess.run([s3.GBCLI, "batch", "-F", batch, "--session", session, "--rom", rom,
                          "--json"], cwd=work, capture_output=True, text=True).stdout
    frames = []
    for r in (json.loads(l) for l in out.splitlines() if l.startswith("{")):
        if not r["id"].startswith("f"):
            continue
        if not r.get("ok"):
            raise SystemExit(f"{name} {r['id']}: {r}")
        frames.append((int(r["id"][1:]), {x["expr"]: x["value"] for x in r["result"]["reads"]}))
    return frames, shots


def check_shots(frames, shots):
    lut, cache = {}, {}
    st = {"match": 0, "mismatch": [], "edges": {}, "other": 0}
    for f, vals in frames:
        rows = s3b.read_png(os.path.join(shots, f"{f:04d}.png"))
        colors = {px for r in rows for px in r}
        if not lut and len(colors) == 4:
            lut.update({c: i for i, c in enumerate(sorted(colors, key=lambda c: -sum(c)))})
        if not lut or not colors <= lut.keys():
            st["other"] += 1
            continue
        img = [bytes(lut[px] for px in r) for r in rows]
        t = vals["u16[wShownTick]"]
        if t not in cache:
            g = s3b.base_grid()
            for (r, c, vs) in d_writes(t):
                for i, v in enumerate(vs):
                    g[r][c + i] = v
            cache[t] = render_hud(g, t)
        sb, _ = shades(t)
        edge = next((y for y in range(24) if img[y] != window_line(y, sb)), 24)
        st["edges"][edge] = st["edges"].get(edge, 0) + 1
        if img == cache[t]:
            st["match"] += 1
        else:
            exp = cache[t]
            diff = sum(1 for a, b in zip(img, exp) for x, y in zip(a, b) if x != y)
            st["mismatch"].append((f, t, diff, next(y for y in range(144) if img[y] != exp[y])))
    return st


def audio_writes(log):
    """Sound writes from the driver's first tick (the first NR10 write) on,
    as (frame offset, address, value)."""
    i0 = next(i for i, w in enumerate(log) if w["addr"] == 0xFF10)
    e0 = log[i0]["elapsed"]
    return [(round((w["elapsed"] - e0) / TICKS_PER_FRAME), w["addr"], w["value"]) for w in log[i0:]]


def reference_audio(work, frames):
    """gbcli's own template (`gbcli new`), unmodified, playing the same song."""
    tpl = os.path.join(work, "tpl")
    if not os.path.isdir(tpl):
        subprocess.run([s3.GBCLI, "new", tpl], capture_output=True, text=True, check=True)
    p = subprocess.run([s3.GBCLI, "build", tpl], capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(f"template build failed:\n{p.stdout}{p.stderr}")
    rom = os.path.join(tpl, "build", "tpl.gb")
    s3.gbcli(work, "sessions", "rm", "tpl-ref", check=False)
    out = s3.gbcli(work, "run", rom, "--session", "tpl-ref", "--frames", str(frames), "--audio-log")
    return out["result"]["audio"]["log"]


def cmd_d(work):
    os.makedirs(work, exist_ok=True)
    ref = audio_writes(reference_audio(work, WARMUP + FRAMES + 60))
    reads = ["u16[wShownTick]", "u16[wTicks]", "[wLagFrames]", "u16[wBankErr]", "u16[wSpins]",
             "u16[wAudioTicks]", "u16[wTearUnallowed]", "[wOverflow]"]
    for name in D_ROMS:
        rom = build_music(work, name)
        sym = s3.symbols(rom)
        s = name.replace("_", "-")
        s3.gbcli(work, "sessions", "rm", s, check=False)
        out = s3.gbcli(work, "run", rom, "--session", s, "--frames", str(WARMUP + FRAMES),
                       "--raster", "--audio-log")["result"]
        rows = out["raster"]["rows"]
        fr = by_frame(rows)
        # the last FRAMES frames with raster rows (the boot ROM's frames have none)
        last_frames = sorted(fr)[-FRAMES:]
        first = last_frames[0]
        late, split_frames, pos = [], 0, {"rWX": set(), "rLCDC": set()}
        kept = []
        for f in last_frames:
            kept += fr[f]
            got = {}
            for r in fr[f]:
                for w in r["writes"]:
                    if (w["pc"] == sym["SplitWX"] and w["reg"] == "rWX") or \
                       (w["pc"] == sym["SplitLCDC"] and w["reg"] == "rLCDC"):
                        got[w["reg"]] = (r["line"], w["ticks_into_line"])
            if len(got) == 2:
                split_frames += 1
            for reg, (line, tick) in got.items():
                pos[reg].add((line, tick))
                ok = tick is not None and ((line == SPLIT_LINE and tick >= D_BOUND) or
                                           (line == SPLIT_LINE + 1 and tick < D_NEXT))
                if not ok:
                    late.append((f - first, reg, line, tick))
        d_end, d_end_un = s3.marker_positions(kept, sym["DrainDone"])
        d_start, _ = s3.marker_positions(kept, sym["DrainStart"])
        stops = sum(1 for r in kept for w in r["writes"]
                    if w["reg"] == "rSB" and w["pc"] == sym["DrainStopMark"])
        mine = audio_writes(out["audio"]["log"])
        n = WARMUP + FRAMES - 40
        a, b = [x for x in mine if x[0] < n], [x for x in ref if x[0] < n]
        div = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), None)
        if div is None and len(a) != len(b):
            div = min(len(a), len(b))
        am = s3.gbcli(work, "measure", "AudioTickCall..AudioTickDone", "--session", s,
                      "--iterations", "600")["result"]["measure"]["m"]
        frames, shots = capture_shots(work, name, rom, reads)
        st = check_shots(frames, shots)
        last = frames[-1][1]
        fmt = lambda xs: f"{min(xs):.0f}..{max(xs):.0f}" if xs else "-"
        print(f"{name}: split writes in {split_frames} of {FRAMES} frames; rWX at (line, tick) "
              f"{sorted(pos['rWX'])[:4]}, rLCDC at {sorted(pos['rLCDC'])[:4]}; outside >= {D_BOUND} "
              f"on line 7 | < {D_NEXT} on line 8: {len(late)}")
        for row in late[:3]:
            print("  outside (frame, reg, line, tick):", row)
        print(f"  {len(frames)} shots: HUD bottom edge (first non-window line) -> frames "
              f"{dict(sorted(st['edges'].items()))}; equal the shown tick's model {st['match']}, "
              f"differ {len(st['mismatch'])}, not 4-color {st['other']}")
        for row in st["mismatch"][:5]:
            print("  differ (frame, shown tick, pixels, first line):", row)
        print(f"  drain start {fmt(d_start)} M, end {fmt(d_end)} M after VBlank "
              f"({len(d_end)} placed, {len(d_end_un)} on unplaced line 153; deadline {s3.DEADLINE_M}), "
              f"budget stops {stops}")
        print(f"  audio: {len(a)} driver writes in {n} frames vs the template's {len(b)}: "
              + ("identical (frame, register, value) sequence" if div is None else
                 f"first divergence at write {div}: {a[div] if div < len(a) else '-'} vs "
                 f"{b[div] if div < len(b) else '-'}"))
        print(f"  audio tick (AudioTickCall..AudioTickDone, 600 iterations, preemption by the "
              f"split included): {am['min']}..{am['max']} M, mean {am['mean']:.0f}")
        print("  " + ", ".join(f"{k}={v}" for k, v in last.items()))
    shutil.rmtree(os.path.join(MUSIC, "build"), ignore_errors=True)
