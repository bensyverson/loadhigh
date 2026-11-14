#!/usr/bin/env python3
"""Spike S2: the platformer's level scene, the interpreter against S7's ROM.

  python3 -I -B spikes/s2/plat_oracle.py WORKDIR [SCRIPT …]

Builds S7's base platformer ROM (spikes/s7/rom/plat, read, never edited) into
WORKDIR with gbcli, from spikes/s2/ so the objects land in spikes/s2/build/
(deleted after). For each key script (plat_scripts.py; all three by default)
it writes a 3,600-tick trace with interp.py and compares it with the ROM at
every tick boundary through S0's compare.py machinery (trace.md's protocol,
`display` read after the drain, lag from wVBlanks, the write-watch
localization of the first divergence), with one addition: layout/plat.json's
"$scoped" paths are compared only while both sides are in the named scene
(the Level scene's field and map cells do not exist in GameOver).
PLAT_SRC overrides the source directory (default ../s7/rom/plat, relative to
spikes/s2/), so a copy of S7's main.asm re-lowered from a later table can be
compared without editing S7's.

Prints, per script, what the interpreter's trace exercised, the divergence
count, the first divergence with both sides' `at` and the localized writes,
and the first tick and count of every diverging path. Exits 1 on any
divergence or tear_unallowed.

Since 2026-11-14 (rulings ▸ Eighty-second round 7) interp.py's animation
counter follows 04 §7 ▸ Animation and S7's DrawActor16 does not, so the base
run diverges on an animating actor's `frame` until S7's ROM is rebuilt with
the same counter; the calibration plat-cal-anim (S7's counter) is the one
that matches it there.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import time

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
S0 = os.path.join(os.path.dirname(HERE), "s0")
sys.path.insert(0, HERE)
sys.path.insert(1, S0)
import compare as C  # noqa: E402  (spikes/s0/compare.py)
import oracle  # noqa: E402

GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
SCRIPTS = ("plat-run", "plat-exit", "plat-mash")
TICKS = 3600


def build(work):
    out = os.path.join(work, "plat.gb")
    src = os.environ.get("PLAT_SRC", "../s7/rom/plat")   # a re-lowered copy, to check one
    p = subprocess.run([GBCLI, "build", ".", "--src", src, "--include", "../s7/include",
                        "--include", "../s1/include", "--include", "../s3/include", "--out", out],
                       cwd=HERE, capture_output=True, text=True)
    shutil.rmtree(os.path.join(HERE, "build"), ignore_errors=True)
    if p.returncode:
        raise SystemExit(f"build failed:\n{p.stdout}{p.stderr}")
    return out


def trace(work, script, prog="plat"):
    path = os.path.join(work, f"{prog}-{script}.jsonl")
    p = subprocess.run([sys.executable, "-I", "-B", os.path.join(HERE, "interp.py"), prog, script,
                        str(TICKS), path], capture_output=True, text=True)
    if p.returncode:
        raise SystemExit(f"interp failed:\n{p.stdout}{p.stderr}")
    return path


def coverage(raw, pokes):
    """What a trace exercised, from the interpreter's records (a poke's own
    effect is not counted: record k + 1 follows the pokes of tick k).
    level_starts counts GameOver -> Level; a win's `goto Level` is in wins."""
    c = dict(jumps=0, coins_taken=0, deaths=0, hurt_by_hazard=0, killed_by_walker=0, stomps=0,
             walker_kills=0, door_opens=0, wins=0, gameovers=0, level_starts=0, max_vx=0.0,
             ticks_running=0, ticks_airborne=0)
    prev = None
    for r in raw:
        poked = {p for p, _ in pokes.get(r["tick"] - 1, [])}
        h = {f"{a['kind']}{a['slot']}": a["fields"] for a in r["actors"]}
        if prev is not None:
            ph = {f"{a['kind']}{a['slot']}": a["fields"] for a in prev["actors"]}
            if r["scene"] != prev["scene"]:
                c["gameovers" if r["scene"] == "GameOver" else "level_starts"] += 1
            c["coins_taken"] += r["vars"]["coins"] == prev["vars"]["coins"] + 1 and "vars.coins" not in poked
            if "Hero0" in h and "Hero0" in ph:
                a, b = h["Hero0"], ph["Hero0"]
                c["jumps"] += a["vel.y"] == -1024 and b["vel.y"] != -1024
                c["deaths"] += a["dead"] and not b["dead"]
                c["hurt_by_hazard"] += a["body.hurt"] and not b["body.hurt"]
                c["killed_by_walker"] += a["killed"] and not b["killed"]
                c["max_vx"] = max(c["max_vx"], abs(a["vel.x"]) / 256)
                c["ticks_running"] += a["vel.x"] != 0
                c["ticks_airborne"] += not a["body.grounded"]
            for i, w in enumerate(("Walker0", "Walker1")):
                c["walker_kills"] += w in ph and w not in h and r["scene"] == prev["scene"]
                c["stomps"] += w in ph and w in h and h[w]["squashed"] and not ph[w]["squashed"] \
                    and f"actors.Walker[{i}].squashed" not in poked
            m, pm = r.get("maps", {}).get("level"), prev.get("maps", {}).get("level")
            if m and pm:
                c["door_opens"] += m["r11c19"] == 6 and pm["r11c19"] != 6
            c["wins"] += r["scene_fields"].get("won", 0) and not prev["scene_fields"].get("won", 0)
        prev = r
    return c


def compare(work, rom, script, trace_path, layout_path):
    with open(layout_path) as f:
        lay = json.load(f)
    scoped = lay.pop("$scoped", {})
    plain = os.path.join(work, "plat-layout.json")
    with open(plain, "w") as f:
        json.dump(lay, f)
    with open(trace_path) as f:
        raw = [json.loads(ln) for ln in f]
    recs = [oracle.flatten(r) for r in raw]
    run = C.Run(plain, rom, script, len(recs))
    how = {p: h for p, _, _, _, h in run.disp}
    session = "s2-" + re.sub(r"[^a-z0-9-]", "-", script.lower())
    t0 = time.monotonic()
    gb = C.Gb(session, rom, work)
    gb("run", until=run.ready, frames=600)
    prev, got = set(), []
    for k in range(len(recs) + 1):                 # one more: the last record's display
        args, prev = run.tick_args(k, prev)
        got.append(run.decode([int(x["value"]) for x in gb("run", **args)["reads"]]))
    gb.close()
    secs = time.monotonic() - t0
    n, first, per_path = 0, None, {}

    def diverge(i, path, want, have):
        nonlocal n, first
        n += 1
        per_path.setdefault(path, [i + 1, want, have, 0])[3] += 1
        if first is None:
            first = (i + 1, path, want, have)

    def scope(path):
        return next((s for p, s in scoped.items() if path == p or (p.endswith(".") and path.startswith(p))), None)

    for i, rec in enumerate(recs):
        vals, live, _, _, _ = got[i]
        disp = got[i + 1][3]
        ilive = {oracle.OWNER.match(p).group(1) for p in rec if oracle.OWNER.match(p)}
        for o, _ in run.live:
            if live[o] != (o in ilive):
                diverge(i, o + ".live", int(o in ilive), int(live[o]))
        for path, _, _, _ in run.fields:
            m = oracle.OWNER.match(path)
            if m and not (live.get(m.group(1)) and m.group(1) in ilive):
                continue
            s = scope(path)
            if s and not (rec["scene"] == s and vals["scene"] == s):
                continue
            want = rec.get(path, "<absent>")
            if vals[path] != want:
                diverge(i, path, want, vals[path])
        idisp = C.interp_display(raw[i], how)
        for p in how:
            if idisp[p] != disp[p]:
                diverge(i, "display." + p + (".empty" if how[p] == "empty" else ""), idisp[p], disp[p])
    vb = [g[4]["vblanks"] - g[0]["ticks"] for g in got]
    lag = sum(b - a for a, b in zip(vb, vb[1:]))
    tear_unallowed = max(g[4]["tear_unallowed"] for g in got)
    covered = {p for p, *_ in run.fields} | {"display." + p for p in how}
    uncovered = sorted(set().union(*[set(r) for r in recs]) - covered)
    print(f"{script}: {len(recs)} ticks, {len(run.fields)} fields + {len(run.live)} liveness tests + "
          f"{len(how)} display fields per tick, divergences {n}")
    print(f"  exercised: {coverage(raw, run.pokes)}")
    print(f"  measured: lag frames {lag}, tear_unallowed {tear_unallowed}; {len(recs) + 1} boundaries in {secs:.1f} s")
    if first:
        T, path, want, have = first
        print(f"  first divergence: record {T} (tick {T - 1}), {path}: interpreter {want}, rom {have}")
        print(f"    interpreter at {raw[T - 1]['at']}")
        print(f"    rom at {got[T - 1][2]}")
        for p, (t, w, g, c) in sorted(per_path.items(), key=lambda kv: kv[1][0])[:25]:
            print(f"    {p}: first at record {t} (interpreter {w}, rom {g}), {c} ticks")
        if not path.endswith(".live") and not path.startswith("display."):
            iseq, rseq, stops, lsecs, nw = C.localize(run, rom, work, session + "-loc", T, path, raw[T - 1])
            print(f"  localized in {lsecs:.2f} s: {nw} bytes watched, {stops} stops in tick {T - 1}")
            print(f"    interpreter's writes: {[f'{p} {ln}' for p, ln in iseq]}")
            print(f"    rom's writes:         {[f'{p} {lab}' for p, _, lab in rseq]}")
    print(f"  not compared (no layout entry): {', '.join(uncovered) or 'none'}")
    return n, tear_unallowed


def main():
    work = os.path.abspath(sys.argv[1])
    scripts = sys.argv[2:] or SCRIPTS
    os.makedirs(os.path.join(work, ".gbcli"), exist_ok=True)
    rom = build(work)
    layout = os.path.join(HERE, "layout", "plat.json")
    import plat_program
    rows = {"plat": {}}
    for prog in ["plat"] + (sorted(plat_program.calibrations()) if not sys.argv[2:] else []):
        print(f"== {prog}" + (" (the criterion's run)" if prog == "plat" else " (calibration: must diverge)"))
        for s in scripts:
            n, tu = compare(work, rom, s, trace(work, s, prog), layout)
            rows.setdefault(prog, {})[s] = n + tu
    print("divergences (field-ticks), per script:")
    for prog, by in rows.items():
        print(f"  {prog:18} " + "  ".join(f"{s} {n}" for s, n in by.items()))
    ok = not any(rows["plat"].values()) and all(sum(by.values()) for p, by in rows.items() if p != "plat")
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
