#!/usr/bin/env python3
"""Spike S7 driver: builds the hand-lowered scenes, runs each for 600 ticks on
gbcli with keys that exercise the expensive paths, and measures the whole
tick and its parts.

    mkdir -p WORKDIR/.gbcli
    python3 spikes/s7/s7.py all WORKDIR          # every ROM and scenario
    python3 spikes/s7/s7.py plat WORKDIR         # one ROM's scenarios
    python3 spikes/s7/s7.py check WORKDIR        # the kernel sanity checks

Each scenario: boot to tick 8, checkpoint `start`, then from `start`:
`gbcli measure SPAN --at start --iterations N --keys K` for every span, and
`gbcli run --at start --frames 600 --keys K --frame-budget` for lag frames.
gbcli build writes object files under spikes/s7/build/; it is deleted after.
"""
import json, os, shutil, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
FRAME_M = 17556
ISR_TAIL = 20   # after AudioTick: ret 4, pop af 3, reti 4; before: dispatch 5, jp 4


def gbcli(work, *args, check=True):
    cmd = [GBCLI, *args, "--dir", work, "--json"]
    p = subprocess.run(cmd, capture_output=True, text=True)
    lines = [l for l in p.stdout.splitlines() if l.startswith("{")]
    if not lines:
        if not check:
            return {}
        raise SystemExit(f"gbcli gave no JSON: {' '.join(cmd)}\n{p.stdout}{p.stderr}")
    out = json.loads(lines[-1])
    if check and not out.get("ok"):
        raise SystemExit(f"gbcli failed: {' '.join(cmd)}\n{p.stdout}")
    return out


def build(work, name):
    p = subprocess.run([GBCLI, "build", ".", "--src", f"rom/{name}", "--include", "include",
                        "--include", "../s1/include", "--include", "../s3/include",
                        "--out", f"{work}/{name}.gb"], cwd=HERE, capture_output=True, text=True)
    shutil.rmtree(os.path.join(HERE, "build"), ignore_errors=True)
    if p.returncode != 0:
        raise SystemExit(f"build {name} failed:\n{p.stdout}{p.stderr}")
    return f"{work}/{name}.gb"


def sym(work, rom, name):
    with open(f"{work}/{rom}.sym") as f:
        for line in f:
            parts = line.split()
            if len(parts) == 2 and parts[1] == name:
                return int(parts[0].split(":")[1], 16)
    raise KeyError(name)


def session(work, rom_path, name, boot_ticks=8, pokes=()):
    gbcli(work, "sessions", "rm", name, "--with-checkpoints", check=False)
    gbcli(work, "run", rom_path, "--session", name, "--frames", "1")
    gbcli(work, "run", "--session", name, "--until", f"u16[wTicks] == {boot_ticks}",
          "--frames", "200")
    args = []
    for p in pokes:
        args += ["--poke", p]
    gbcli(work, "run", "--session", name, "--frames", "0", "--checkpoint", "start", *args,
          check=False)
    return name


def measure(work, sess, span, keys, n=600):
    r = gbcli(work, "measure", span, "--session", sess, "--at", "start", "--iterations", str(n),
              "--keys", keys, "--frames", "3000", check=False)
    if not r.get("ok"):
        return None
    return r["result"]["measure"]["m"]


def frame_budget(work, sess, keys, frames=600, reads=()):
    args = []
    for e in reads:
        args += ["--read", e]
    r = gbcli(work, "run", "--session", sess, "--at", "start", "--frames", str(frames),
              "--keys", keys, "--frame-budget", *args)["result"]
    fb = r["frame_budget"]
    act = [f["active_t"] // 4 for f in fb["frames"]]
    return {"lag": fb["lag"], "active_max": max(act), "active_mean": round(sum(act) / len(act)),
            "reads": {x["expr"]: x["value"] for x in r.get("reads", [])}}


def fmt(m):
    if m is None:
        return "n/a"
    return f"min {m['min']} max {m['max']} mean {round(m['mean'])}"


def scenario(work, rom, label, keys, spans, pokes=(), n=600, reads=()):
    rom_path = f"{work}/{rom}.gb"
    sess = session(work, rom_path, f"s7-{rom}-{label}", pokes=pokes)
    out = {"rom": rom, "scenario": label, "keys": keys, "pokes": list(pokes), "spans": {}}
    for sp in spans:
        cnt = n
        if sp == "HeroStep.pc..HeroStep.pr":    # one per press
            cnt = 15 if n == 600 else 1
        out["spans"][sp] = measure(work, sess, sp, keys, cnt)
    out["frame_budget"] = frame_budget(work, sess, keys, reads=reads)
    tick = out["spans"].get("TickBegin..TickDone")
    isr = out["spans"].get("VBlankHandler..AudioTick")
    if tick and isr:
        worst = tick["max"] + isr["max"] + ISR_TAIL
        mean = tick["mean"] + isr["mean"] + ISR_TAIL
        out["whole_tick"] = {"worst": worst, "mean": round(mean),
                             "worst_pct": round(100 * worst / FRAME_M, 1),
                             "mean_pct": round(100 * mean / FRAME_M, 1)}
    print(json.dumps(out), flush=True)
    return out


PHASES = ["TickBegin..TickDone", "VBlankHandler..AudioTick", "Ph1..Ph3", "Ph3..Ph4",
          "Ph4..Ph5", "Ph5..Ph6", "Ph6..PhEnd"]
PLAT_SPANS = PHASES + ["KernelBegin..ControlEnd", "ControlEnd..KernelEnd",
                       "TouchBegin..TouchEnd", "WalkEF..WalkEF.go",
                       "LevelCollide.pair..LevelCollide.next"]
PROFILE = ["PropsAt", "CellOf", "SolidAt", "Touch", "TouchRow", "StepBegin", "Control", "MoveX",
           "MoveY", "WalkEF", "DrawActor16", "PlatDraw16", "BoxBottom",
           "BoxRight", "BoxLeft", "BoxTop", "ColBlocks", "RowBlocks", "HeroEF", "QWrite",
           "SetTile", "TakeCoin", "GridPush", "Place", "Ahead", "Blocked", "Same", "PushableAt",
           "HeroStep", "At", "SokoSolved", "OnTarget", "Undo", "SlidePx", "DivU16U8", "DirScale",
           "DrawHud", "TextU16W3", "Face", "LiftUnder", "ScrollEF", "LiftMain"]
HERO_AT_72 = "$D012=$00,$48,$00"
LIVES_99 = "wLives=$63"
# (label, keys, pokes). The level as transcribed traps the hero at START (row
# 13's wall caps a jump at 9 px; the spikes at columns 6-7 block the floor),
# so gameplay starts on the open floor at x 72, as F1-F3 do, with lives 99 so
# that no GameOver scene change lands inside the 600 ticks.
PLAT_SCENARIOS = [
    ("run-jump", "RIGHT@1 A@10 -A@40 A@60 -A@90 -RIGHT@120 LEFT@121 A@140 -A@170 A@200 "
                 "-A@230 -LEFT@260 RIGHT@261 A@280 -A@310 A@330 -A@360 -RIGHT@400 LEFT@401 "
                 "A@420 -A@450 A@480 -A@510 -LEFT@599", [HERO_AT_72, LIVES_99]),
    ("stand", "", [LIVES_99]),
    # The kernel author's worst case: 3 x 3 cells overlapped, both axes moving
    # and snapping: a rising jump into row 7's block (x 56-103) while running
    # right, from (52, 66.5) with vel (1.5, -4); walkers alive.
    ("ceiling", "RIGHT@1 -RIGHT@20", ["$D012=$00,$34,$00,$80,$42,$00",
                                      "$D01E=$80,$01,$00,$FC", LIVES_99]),
    # The costliest pickup: the 8th coin (F6's setup) opens the door: three
    # settiles, the HUD text and an sfx in one tick, while running and falling.
    ("coin8", "RIGHT@1 -RIGHT@30", ["$D012=$00,$3C,$00,$00,$6E,$00",
                                    "$D01E=$80,$01,$00,$01", "wCoins=$07", LIVES_99]),
    # A scene change: the last life lost on the spikes, so `goto GameOver`
    # applies in phase 5 (S1's union clear), then Start back to Level.
    ("goto", "RIGHT@1 -RIGHT@40 START@200 -START@203", ["wLives=$01"]),
]


def profile(work, sess, keys, names, frames=600):
    r = gbcli(work, "run", "--session", sess, "--at", "start", "--frames", str(frames),
              "--keys", keys, "--profile")["result"]
    rows = {x["name"]: x for x in r["profile"]["routines"]}
    out = {}
    for n in names:
        if n in rows:
            x = rows[n]
            c = x["calls"] or 1
            out[n] = {"calls": x["calls"], "excl_m_per_call": round(x["exclusive_t"] / 4 / c, 1),
                      "incl_m_per_call": round(x["inclusive_t"] / 4 / c, 1)}
    return out


def run_scenarios(work, rom, scenarios, spans, reads, short=("ceiling", "coin8")):
    build(work, rom)
    res = []
    for label, keys, pokes in scenarios:
        n = 20 if label in short else 600
        r = scenario(work, rom, label, keys, spans, pokes=pokes, n=n, reads=reads)
        r["profile"] = profile(work, f"s7-{rom}-{label}", keys, PROFILE,
                               frames=600 if n == 600 else 20)
        print(json.dumps({"profile": label, **r["profile"]}), flush=True)
        res.append(r)
    return res


SOKO_SPANS = PHASES + ["HeroStep.pc..HeroStep.pr"]
# From (5, 4) on level 3: shove, shove, crate into the wall, two free moves,
# shove onto a target, a wall, three undos, a wall, free moves, two shoves, a
# crate into the wall, a wall, three undos, then more of the same.
SOKO_RUN = ("UP@10 -UP@12 UP@30 -UP@32 UP@50 -UP@52 LEFT@70 -LEFT@72 LEFT@90 -LEFT@92 "
            "LEFT@110 -LEFT@112 DOWN@130 -DOWN@132 B@150 -B@152 B@170 -B@172 B@190 -B@192 "
            "RIGHT@210 -RIGHT@212 DOWN@230 -DOWN@232 DOWN@250 -DOWN@252 LEFT@270 -LEFT@272 "
            "LEFT@290 -LEFT@292 LEFT@310 -LEFT@312 LEFT@330 -LEFT@332 UP@350 -UP@352 "
            "B@370 -B@372 B@390 -B@392 B@410 -B@412 RIGHT@450 -RIGHT@452 UP@470 -UP@472 "
            "UP@490 -UP@492 LEFT@510 -LEFT@512 LEFT@530 -LEFT@532 DOWN@550 -DOWN@552 "
            "B@570 -B@572")
# One press per push path (05's table rows), from the level's start.
SOKO_PATHS = [
    ("run600", SOKO_RUN, []),
    ("p-wall", "RIGHT@1 -RIGHT@3", []),                    # (6, 4) is a wall
    ("p-free", "LEFT@1 -LEFT@3", []),                      # (4, 4) is floor
    ("p-shove", "UP@1 -UP@3", []),                         # crate (5, 3) to (5, 2)
    # crate (5, 3) against a crate poked onto (5, 2): pushable_at walks to slot 0
    ("p-crate-crate", "UP@1 -UP@3", ["$D05E=$05,$02", "$D052=$00,$68,$00,$00,$38,$00"]),
    # crate (5, 3) against the wall at (5, 0): crate 1 poked onto (5, 1), hero (5, 2)
    ("p-crate-wall", "UP@1 -UP@3", ["$D06E=$05,$01", "$D062=$00,$68,$00,$00,$28,$00",
                                    "$D01E=$05,$02", "$D012=$00,$68,$00,$00,$38,$00"]),
    # undo of a shove: grid.at walks Hero and the crates, then two places
    ("undo-shove", "UP@1 -UP@3 B@20 -B@22", []),
]


def soko(work, rom):
    return run_scenarios(work, rom, SOKO_PATHS, SOKO_SPANS,
                         ["u16[$D001]", "u16[wTicks]", "[wOverflow]", "u16[wTearUnallowed]"],
                         short=tuple(p[0] for p in SOKO_PATHS[1:]))


SCROLL_SPANS = PHASES + ["KernelBegin..ControlEnd", "ControlEnd..KernelEnd",
                         "PlayCollide.pair..PlayCollide.next", "ScrollEF..ScrollEF.end"]
# Run right across level 1 at full speed (X2's path), jumping every 40 ticks.
SCROLL_KEYS = "RIGHT@1 " + " ".join(f"A@{t} -A@{t + 20}" for t in range(20, 600, 40))
SCROLL_SCENARIOS = [("run-right", SCROLL_KEYS, ["wLives=$63"]),
                    ("stand", "", ["wLives=$63"])]


def scroll(work, rom):
    scroll_map()
    return run_scenarios(work, rom, SCROLL_SCENARIOS, SCROLL_SPANS,
                         ["[wLives]", "u16[wCoins]", "u16[wTicks]", "[wOverflow]",
                          "u16[wTearUnallowed]", "u16[$D013]", "u16[wCamX]"])


def plat(work, rom="plat"):
    # The end state (hero pos, vel, walkers' x) shows the levers change no bit.
    return run_scenarios(work, rom, PLAT_SCENARIOS, PLAT_SPANS,
                         ["[wLives]", "[wCoins]", "u16[wTicks]", "[wOverflow]",
                          "u16[wTearUnallowed]", "u16[$D012]", "u16[$D014]", "u16[$D016]",
                          "u16[$D01E]", "u16[$D020]", "u16[$D032]", "u16[$D046]"])


SCROLL_LEVEL1 = [   # spikes/s4/scroller.ldh ▸ map level1, as written
    "{.*128}", "{.*128}", "{.*40}{o*4}{.*84}", "{.*128}", "{.*20}{=*6}{.*30}{=*8}{.*64}",
    "{.*128}", "{.*10}o.o.o{.*40}H{.*30}V{.*41}", "{.*128}", "{.*60}{o*4}{.*64}",
    "{.*30}{#*6}{.*70}{#*6}{.*16}", "{.*128}", "{.*12}w{.*30}C{.*40}w{.*30}w{.*11}D",
    "{.*127}D", "{#*20}{~*6}{#*30}{^*4}{#*30}{~*10}{#*28}", "{#*128}", "{#*128}", "{#*128}"]
SCROLL_TILES = {".": 0, "#": 1, "=": 2, "^": 3, "o": 4, "D": 5, "~": 6,
                "w": 0, "C": 0, "H": 0, "V": 0}


def scroll_map():
    """Writes rom/scroll/level1.inc (the map's tile ids, row by row) from the
    transcription's run-length rows, and returns the legend spawns."""
    import re
    rows, spawns = [], []
    for y, src in enumerate(SCROLL_LEVEL1):
        row = ""
        for m in re.finditer(r"\{(.)\*(\d+)\}|(.)", src):
            row += m.group(1) * int(m.group(2)) if m.group(1) else m.group(3)
        assert len(row) == 128, (y, len(row))
        spawns += [(c, x, y) for x, c in enumerate(row) if c in "wCHV"]
        rows.append(row)
    with open(os.path.join(HERE, "rom", "scroll", "level1.inc"), "w") as f:
        f.write("; Generated by spikes/s7/s7.py scroll_map() from spikes/s4/scroller.ldh's level1.\n")
        for row in rows:
            f.write("\tdb " + ", ".join(str(SCROLL_TILES[c]) for c in row) + "\n")
    return spawns


def check(work):
    """Kernel sanity: F1 (vx 1.5 after 12 frames of Right, never more) and F2
    (a full jump from (76, 120) rises 34 px), against the bodies' model."""
    rom = build(work, "plat")
    s = session(work, rom, "s7-check-f1", pokes=["$D012=$00,$48,$00", "$D03F=$01", "$D053=$01"])
    gbcli(work, "run", "--session", s, "--at", "start", "--frames", "1")
    t0 = gbcli(work, "read", "u16[wTicks]", "--session", s)["result"]["reads"][0]["value"]
    vx = []
    for k in range(1, 15):
        r = gbcli(work, "run", "--session", s, "--until", f"u16[wTicks] == {t0 + k}",
                  "--frames", "10", "--keys", "RIGHT@0", "--read", "u16[$D01E]")
        vx.append(r["result"]["reads"][0]["value"] / 256)
    print("F1 vel.x per tick holding Right:", vx, flush=True)
    s = session(work, rom, "s7-check-f2", pokes=["$D012=$00,$4C,$00", "$D03F=$01", "$D053=$01"])
    gbcli(work, "run", "--session", s, "--at", "start", "--frames", "1")
    t0 = gbcli(work, "read", "u16[wTicks]", "--session", s)["result"]["reads"][0]["value"]
    ys = []
    for k in range(1, 40):
        r = gbcli(work, "run", "--session", s, "--until", f"u16[wTicks] == {t0 + k}",
                  "--frames", "10", "--keys", "A@0", "--read", "[$D016]", "--read", "[$D015]")
        ys.append(r["result"]["reads"][0]["value"] + r["result"]["reads"][1]["value"] / 256)
    print("F2 pos.y per tick holding A from y 120:", ys, "rise", 120 - min(ys), flush=True)


if __name__ == "__main__":
    what, work = sys.argv[1], os.path.abspath(sys.argv[2])
    os.makedirs(os.path.join(work, ".gbcli"), exist_ok=True)
    results = []
    if what in ("check",):
        check(work)
    for rom in ("plat", "platl1", "platl2", "platl12", "platl12o"):
        if what in (rom, "all"):
            results += plat(work, rom)
    for rom in ("scroll", "scrolll12o"):
        if what in (rom, "all"):
            results += scroll(work, rom)
    for rom in ("soko", "sokot", "sokotl"):
        if what in (rom, "all"):
            results += soko(work, rom)
    if results:
        with open(os.path.join(work, f"s7-{what}.json"), "w") as f:
            json.dump(results, f, indent=1)
