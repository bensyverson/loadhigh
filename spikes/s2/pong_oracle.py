#!/usr/bin/env python3
"""Spike S2: Pong, the interpreter against S1's ROM, 3,600 ticks per key script.

  python3 -I spikes/s2/pong_oracle.py WORKDIR

Builds S1's Pong ROM from spikes/s1/ into WORKDIR (S1 is read, never edited),
adapts spikes/s1/layout.json with s1layout.py, then for each interpreter
configuration and each of the three key scripts writes a trace with interp.py
and compares it with oracle.py:

  design        --order decl          --rng design    04 as written: the criterion's run
  old-order     --order singles-first --rng design    calibration: the superseded walk wording
  old-rng       --order decl          --rng s1-lfsr   calibration: S1's superseded LFSR

The two calibration rows must diverge: each shows the oracle catches one of the
two differences the first Pong run found, now that S1's rt.inc runs 04's rand
and the design's walk is S1's. Also prints what each script exercised, from the
interpreter's design trace. Exits 1 unless the design row is 0 and both
calibration rows are nonzero.
"""

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
S1 = os.path.join(os.path.dirname(HERE), "s1")
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
PY = [sys.executable, "-I", "-B"]   # -I ignores PYTHONDONTWRITEBYTECODE
SCRIPTS = ("pong-rally", "pong-mash", "pong-score")
CONFIGS = {"design": ("decl", "design"), "old-order": ("singles-first", "design"),
           "old-rng": ("decl", "s1-lfsr")}
TICKS = 3600


def sh(*cmd, cwd=None):
    p = subprocess.run(list(cmd), capture_output=True, text=True, cwd=cwd,
                       env=dict(os.environ, PYTHONDONTWRITEBYTECODE="1"))
    return p.returncode, (p.stdout + p.stderr).strip()


def coverage(path, script):
    """What a trace exercised: serves, points each way, scene entries, paddle moves, hits."""
    sys.path.insert(0, HERE)
    import programs
    recs = [json.loads(ln) for ln in open(path)]
    c = dict(serves=0, cpu_points=0, player_points=0, you_win=0, cpu_wins=0, titles=0,
             paddle_up=0, paddle_down=0, rally_hits=0, wall_bounces=0, max_abs_vx=0,
             pokes_in_wait_until=0, pokes_elsewhere=0)
    prev = None
    for k, r in enumerate(recs):
        a = {f"{x['kind']}{x['slot']}": x["fields"] for x in r["actors"]}
        if prev is not None:
            pa = {f"{x['kind']}{x['slot']}": x["fields"] for x in prev["actors"]}
            if "Ball0" in a and "Ball0" in pa:
                c["serves"] += a["Ball0"]["moving"] and not pa["Ball0"]["moving"]
                c["rally_hits"] += a["Ball0"]["hits"] > pa["Ball0"]["hits"]
                c["wall_bounces"] += a["Ball0"]["vy"] == -pa["Ball0"]["vy"] and pa["Ball0"]["moving"] \
                    and a["Ball0"]["moving"]
                c["max_abs_vx"] = max(c["max_abs_vx"], abs(a["Ball0"]["vx"]))
            if "Paddle0" in a and "Paddle0" in pa:
                dy = a["Paddle0"]["pos.y"] - pa["Paddle0"]["pos.y"]
                c["paddle_up"] += dy < 0
                c["paddle_down"] += dy > 0
            c["cpu_points"] += r["vars"]["p2"] - prev["vars"]["p2"] == 1     # a poke of p1 jumps by more
            c["player_points"] += r["vars"]["p1"] - prev["vars"]["p1"] == 1
            if r["scene"] != prev["scene"]:
                c["titles"] += r["scene"] == "Title"
                if r["scene"] == "Result":
                    c["you_win" if r["vars"]["p1"] == 5 else "cpu_wins"] += 1
        # a poke before tick k lands on record k's state (record k is index k - 1)
        if k + 1 in programs.POKES.get(script, {}):
            ok = r["scene"] == "Play" and r["at"]["Play"]["main"] == "until" and a["Ball0"]["moving"]
            c["pokes_in_wait_until" if ok else "pokes_elsewhere"] += 1
        prev = r
    return c


def main():
    work = os.path.abspath(sys.argv[1])
    os.makedirs(os.path.join(work, ".gbcli"), exist_ok=True)
    had_build = os.path.exists(os.path.join(S1, "build"))
    rom = os.path.join(work, "pong.gb")
    rc, out = sh(GBCLI, "build", ".", "--src", "rom/pong", "--include", "include",
                 "--include", "../s3/include", "--out", rom, cwd=S1)
    if not had_build:
        sh("rm", "-r", os.path.join(S1, "build"))
    if rc:
        raise SystemExit(f"build pong: {out}")
    layout = os.path.join(work, "pong-layout.json")
    rc, out = sh(*PY, os.path.join(HERE, "s1layout.py"), os.path.join(S1, "layout.json"), rom[:-3] + ".sym", layout)
    print(out)
    if rc:
        raise SystemExit(1)
    table = {}
    for name, (order, rng) in CONFIGS.items():
        for script in SCRIPTS:
            trace = os.path.join(work, f"{name}-{script}.jsonl")
            rc, out = sh(*PY, os.path.join(HERE, "interp.py"), "pong", script, str(TICKS), trace,
                         "--order", order, "--rng", rng)
            if rc:
                raise SystemExit(out)
            rc, out = sh(*PY, os.path.join(HERE, "oracle.py"), trace, rom, layout, script, work)
            print(f"\n[{name}] {out}")
            if rc not in (0, 1):
                raise SystemExit(f"oracle failed ({rc})")
            table[name, script] = out.splitlines()[0].rsplit("divergences ", 1)[1]
    print("\ndivergences (field-ticks) over 3,600 ticks:")
    print(f"{'config':14}" + "".join(f"{s:>12}" for s in SCRIPTS))
    for name in CONFIGS:
        print(f"{name:14}" + "".join(f"{table[name, s]:>12}" for s in SCRIPTS))
    print("\nwhat each script exercised (design trace):")
    for script in SCRIPTS:
        print(script, coverage(os.path.join(work, f"design-{script}.jsonl"), script))
    ok = all(table["design", s] == "0" for s in SCRIPTS) and \
        all(table[c, s] != "0" for c in ("old-order", "old-rng") for s in SCRIPTS)
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
