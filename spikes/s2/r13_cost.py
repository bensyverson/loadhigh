#!/usr/bin/env python3
"""Spike S2: the measured cycle cost of patterns.md Errata 4's new rows, on
the R13 ROMs that lower them (include/r13.inc), against the per-instruction
counts the table states.

  python3 -B -I spikes/s2/r13_cost.py WORKDIR

Builds rom/r13_wait, rom/r13_for and rom/r13_walk into WORKDIR, then runs
`gbcli measure` between r13.inc's labels (which emit no code) at the tick
each path is taken:

  K8 raise after a wait    r13_wait, tick 5 (A): ScnPressA.rB..eB    26
  K8 raise after a yield   r13_wait, tick 5 (A): ScnPressA.rC..eC    31
  F1 loop, 3 slots visited r13_for, tick 4: CounterEvery.f0..f1      153
  F1 loop, 1 of 3 skipped  r13_for, tick 5 (A, a kill before it)     131
  CW_SLOT reserved         r13_walk, tick 0: Phase3.s0..s1           11
  CW_SLOT kill-pending     r13_walk, tick 10 (B, the emit's kill)    11
  CW_KILL alive            r13_walk, tick 4: MortalWalk.k1..k1e      6
  CW_KILL killed           r13_walk, tick 5 (A), slot 1: k1..Phase3.s2  9

The F1 counts: init 13, per visited slot 7 + body + 16 (the body here is
B5 6 + L3 7 + 10 = 23), per skipped slot 8 + 16, the last step's `jr nz`
not taken − 1, the end's `pop de` 3. Prints each span's M-cycles (one iteration
from the head at that tick) beside its count; exits 1 if any
differs. Deletes the spikes/s2/build/ that gbcli build leaves.
"""

import json
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
F1_BODY = 6 + 7 + 10
F1_ALL = 13 + 3 * (7 + F1_BODY + 16) - 1 + 3
F1_SKIP1 = 13 + 2 * (7 + F1_BODY + 16) + (8 + 16) - 1 + 3

# (name, rom, [(until tick, keys for the tick)], (pc label to stop at, or
# None), from label, to label, keys held on the measured copy, count)
SPANS = [
    ("K8 raise after a wait", "r13_wait", 5, None, "ScnPressA.rB", "ScnPressA.eB", "A@0", 26),
    ("K8 raise after a yield", "r13_wait", 5, None, "ScnPressA.rC", "ScnPressA.eC", "A@0", 31),
    ("F1 loop, 3 slots visited", "r13_for", 4, None, "CounterEvery.f0", "CounterEvery.f1", None, F1_ALL),
    ("F1 loop, 1 of 3 skipped", "r13_for", 5, None, "CounterEvery.f0", "CounterEvery.f1", "A@0", F1_SKIP1),
    ("CW_SLOT reserved", "r13_walk", 0, None, "Phase3.s0", "Phase3.s1", None, 11),
    ("CW_SLOT kill-pending", "r13_walk", 10, None, "Phase3.s2", "Phase3.s3", "B@0", 11),
    ("CW_KILL alive", "r13_walk", 4, None, "MortalWalk.k1", "MortalWalk.k1e", None, 6),
    ("CW_KILL killed", "r13_walk", 5, "Phase3.s1", "MortalWalk.k1", "Phase3.s2", None, 9),
]


def gbcli(work, *args):
    p = subprocess.run([GBCLI, *args, "--dir", work, "--json"], capture_output=True, text=True)
    lines = [ln for ln in p.stdout.splitlines() if ln.startswith("{")]
    out = json.loads(lines[-1]) if lines else {}
    if not out.get("ok"):
        raise SystemExit(f"gbcli {' '.join(args)}: {p.stdout}{p.stderr}")
    return out["result"]


def syms(path):
    out = {}
    with open(path) as f:
        for ln in f:
            parts = ln.split()
            if len(parts) == 2 and ":" in parts[0]:
                out[parts[1]] = int(parts[0].split(":")[1], 16)
    return out


def main():
    work = os.path.abspath(sys.argv[1])
    os.makedirs(os.path.join(work, ".gbcli"), exist_ok=True)
    roms = {}
    for name in sorted({s[1] for s in SPANS}):
        rom = os.path.join(work, f"s2c-{name}.gb")
        p = subprocess.run([GBCLI, "build", HERE, "--src", f"rom/{name}", "--include", "include",
                            "--include", "../s1/include", "--out", rom], capture_output=True, text=True)
        if p.returncode:
            raise SystemExit(f"build {name}: {p.stdout}{p.stderr}")
        roms[name] = (rom, syms(rom[:-3] + ".sym"))
    shutil.rmtree(os.path.join(HERE, "build"), ignore_errors=True)
    bad = 0
    for i, (label, name, tick, stop, frm, to, keys, count) in enumerate(SPANS):
        rom, s = roms[name]
        session = f"s2-r13cost-{i}"
        subprocess.run([GBCLI, "sessions", "rm", session, "--with-checkpoints", "--dir", work, "--json"],
                       capture_output=True)
        gbcli(work, "run", rom, "--session", session, "--frames", "1")
        gbcli(work, "run", "--session", session, "--until", f"u16[{s['wTicks']}] == {tick}", "--frames", "600")
        if stop:
            # hold the tick's key on the head too, and stop at the label
            gbcli(work, "run", "--session", session, "--keys", "A@0", "--until", f"pc == {s[stop]}",
                  "--frames", "3")
        args = ["measure", f"${s[frm]:04X}..${s[to]:04X}", "--session", session,
                "--iterations", "1", "--frames", "60"]
        if keys:
            args += ["--keys", keys]
        m = gbcli(work, *args)["measure"]["m"]
        ok = m["min"] == m["max"] == count
        bad += not ok
        print(f"{label:26} {name:9} tick {tick:2}  {frm}..{to}: M {m['min']}"
              f"{'' if m['min'] == m['max'] else '-' + str(m['max'])}  count {count}"
              f"  {'ok' if ok else 'DIFFERS'}")
    print(f"r13_cost: {bad} spans differ from their counts")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
