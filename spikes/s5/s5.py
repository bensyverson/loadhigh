#!/usr/bin/env python3
"""Spike S5 driver: `ldh budget`'s static model against gbcli's measurements
of S7's platformer and Sokoban ROMs (and S1's compiled-walk ROMs).

    python3 spikes/s5/s5.py build WORKDIR     # plat, soko, cw11, cw64 into WORKDIR
    python3 spikes/s5/s5.py static WORKDIR    # the model alone -> WORKDIR/s5-static.json
    python3 spikes/s5/s5.py measure WORKDIR   # gbcli spans -> WORKDIR/s5-measured.json
    python3 spikes/s5/s5.py report WORKDIR    # both, compared, as markdown tables

The driver makes WORKDIR/.gbcli/ itself. gbcli build leaves spikes/s5/build/;
the driver deletes it after each build.
"""
import json, os, shutil, subprocess, sys, threading

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "s7"))
import decls, games, model, wcet          # noqa: E402

GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
ISR_TAIL = 20         # S7 ▸ Method: dispatch 5, jp 4 before the handler; ret, pop af, reti after
DRAIN_M_PER_UNIT = 5.5    # 06 ▸ Interrupts: "drain ≤ B × ~5.5"
QUEUE_E, QUEUE_H = 5, 8   # 04 §7: E per entry, H per group header
BUILDS = {"plat": ("../s7/rom/plat", ["../s7/include"]), "soko": ("../s7/rom/soko", ["../s7/include"]),
          "cw11": ("../s1/rom/cw11", []), "cw64": ("../s1/rom/cw64", [])}


def build(work, name):
    src, inc = BUILDS[name]
    args = [GBCLI, "build", ".", "--src", src]
    for i in inc + ["../s1/include", "../s3/include"]:
        args += ["--include", i]
    p = subprocess.run(args + ["--out", f"{work}/{name}.gb"], cwd=HERE, capture_output=True, text=True)
    shutil.rmtree(os.path.join(HERE, "build"), ignore_errors=True)
    if p.returncode != 0:
        raise SystemExit(f"build {name} failed:\n{p.stdout}{p.stderr}")


# ---- the map, as measured ---------------------------------------------------
def read_map(path):
    secs, bank = [], None
    for line in open(path):
        s = line.strip()
        if s.endswith("bank #0:") or s.endswith("bank #1:"):
            bank = s.split()[0]
        if s.startswith("SECTION:"):
            rng, size, name = s.split(None, 3)[1], s.split("(")[1].split()[0], s.split('["')[1][:-2]
            secs.append((bank, int(rng.split("-")[0][1:], 16), int(size[1:], 16), name))
    return secs


# ---- cycles ------------------------------------------------------------------
def first_jphl(rom, label):
    pc = rom.addr(label)
    while True:
        m, mn, n, kind, t = rom.decode(pc)
        if kind == "jphl":
            return pc
        pc += n


def hram_calls(rom, label):
    pc, out = rom.addr(label), []
    for _ in range(400):
        m, mn, n, kind, t = rom.decode(pc)
        if kind == "call" and t >= 0x8000:
            out.append(t)
        pc += n
    return out


def queue_units(game):
    q = game["queue_worst_tick"]
    return QUEUE_H + sum(n + QUEUE_E for n in q)


DEAD = ("QTrap",)
SURVEY = set() if os.environ.get("S5_SURVEY") else None   # list unbounded loops, don't stop


def analyzer(rom, cfg, game, target=None, goto=False):
    loops = dict(games.RUNTIME_LOOPS)
    loops.update(cfg["loops"])
    loops = {k: v for k, v in loops.items() if k in rom.sym or "+" in k}
    indirect = {}
    for walk, sites in cfg["trails"].items():
        for pc, targets in zip(wcet.rst_sites(rom, walk), sites):
            indirect[f"${pc:04X}"] = targets
    if target:
        indirect[f"${first_jphl(rom, 'CallScene'):04X}"] = [cfg["scene"][target]]
    drain = round(queue_units(game) * DRAIN_M_PER_UNIT)
    fixed = {"DrainCore": (0, drain)}
    dma = wcet.Analyzer(rom, loops=loops, dead=DEAD).span("DMARoutine")
    for a in hram_calls(rom, "VBlankHandler"):
        fixed[f"${a:04X}"] = dma
    if not goto:
        fixed["ApplyScene"] = (0, 0)
    a = wcet.Analyzer(rom, loops=loops, fixed=fixed, indirect=indirect, dead=DEAD)
    a.missing = SURVEY
    return a


def static_cycles(work, name):
    cfg = games.GAMES[name]
    game = getattr(decls, cfg["decls"])
    rom = wcet.Rom(f"{work}/{name}.gb")
    an = analyzer(rom, cfg, game)
    out, trace = {}, {}
    for blk, entry, stop, _, _ in cfg["blocks"]:
        out[blk] = an.span(entry, stop)
        trace[blk] = an.trace(entry, "max", stop)
    lo = hi = 4                                  # RunTick's ret (PhEnd)
    for blk, a, b, target in games.PHASES:
        pa = analyzer(rom, cfg, game, target)
        out[blk] = pa.span(a, b)
        trace[blk] = pa.trace(a, "max", b)
        lo, hi = lo + out[blk][0], hi + out[blk][1]
    tick = wcet.Analyzer(rom, loops={k: v for k, v in games.RUNTIME_LOOPS.items() if k in rom.sym},
                         fixed={"RunTick": (lo, hi)}, dead=DEAD)
    out["tick (TickBegin..TickDone)"] = tick.span("TickBegin", "TickDone")
    out["VBlank handler"] = an.span("VBlankHandler", "AudioTick")
    t, v = out["tick (TickBegin..TickDone)"], out["VBlank handler"]
    out["whole tick (+ handler + 20)"] = (t[0] + v[0] + ISR_TAIL, t[1] + v[1] + ISR_TAIL)
    trace["VBlank handler"] = an.trace("VBlankHandler", "max", "AudioTick")
    # the routines the blocks call, each at its own bound (context-free)
    routines = {rom.near(e): (an.memo.get((e, "min", None)), v)
                for (e, mode, st), v in an.memo.items() if mode == "max" and st is None}
    return {"spans": out, "trace": trace, "routines": routines}


def run_big(fn, *a):
    res = {}
    threading.stack_size(1 << 29)
    def body():
        try:
            res["r"] = fn(*a)
        except Exception as e:          # surfaced on the main thread
            res["e"] = e
    th = threading.Thread(target=body)
    th.start()
    th.join()
    if "e" in res:
        raise res["e"]
    return res["r"]


def static(work):
    out = {}
    for name in ("plat", "soko"):
        cfg = games.GAMES[name]
        game = getattr(decls, cfg["decls"])
        rows, union, by_why = model.wram(game)
        rom_rows, strings = model.rom_data(game)
        walk = {}
        for sc in game["scenes"]:
            s = game["scenes"][sc]
            kinds = []
            for o in s["owners"]:
                k, n = (o, 1) if isinstance(o, str) else o
                kinds.append((game["kinds"][k]["trails"], n))
            walk[sc] = model.walk_range(s["trails"], kinds, susp=True)
        ext = {sc: {"s7 rule (owners 16-aligned, rings and maps on a page)":
                    model.union_extent(game, sc),
                    "06 table (every owner page-aligned)": model.union_extent(game, sc, 256)}
               for sc in game["scenes"]}
        out[name] = {"wram": rows, "union": union, "union_placed": ext, "frames_by_why": by_why, "oam": model.oam(game),
                     "rom_data": rom_rows, "strings": strings, "walk": walk,
                     "queue_units": queue_units(game),
                     **dict(zip(("cycles", "trace", "routines"),
                                run_big(static_cycles, work, name).values()))}
    out["cw"] = {
        "cw11": model.walk([("R", "resumed"), ("R", "null"), ("R", "null")],
                           [[("D", "call"), ("R", "resumed"), ("T", "null")]]
                           + [[("D", "call"), ("T", "zero")]] * 2),
        "cw64": model.walk([("T", "counting")] * 12,
                           [[("D", "call"), ("R", "resumed"), ("R", "resumed")]] + [[("D", "call")]] * 24),
    }
    with open(f"{work}/s5-static.json", "w") as f:
        json.dump(out, f, indent=1)
    return out


if __name__ == "__main__":
    what, work = sys.argv[1], os.path.abspath(sys.argv[2])
    os.makedirs(os.path.join(work, ".gbcli"), exist_ok=True)
    if what == "build":
        for n in BUILDS:
            build(work, n)
    elif what == "static":
        print(json.dumps(static(work), indent=1))
        if SURVEY:
            print("UNBOUNDED LOOPS:", sorted(SURVEY))
    elif what in ("measure", "report"):
        import s5measure
        s5measure.main(what, work)
