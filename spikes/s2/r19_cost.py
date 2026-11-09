#!/usr/bin/env python3
"""Spike S2: the measured cycle cost of patterns.md Errata 5's and 6's new and
changed rows, on the Nineteenth round's ROMs that lower them
(include/r19.inc), against the per-instruction counts the table states.

  python3 -B -I spikes/s2/r19_cost.py WORKDIR

Builds rom/r19_susp, rom/r19_kill, rom/r19_press and rom/r19_freeze into WORKDIR, then runs
`gbcli measure` between r19.inc's labels (which emit no code) at the tick
each path is taken:

  CW_SUSP at the statement, phase 3, run       r19_susp, tick 4: Phase3.st..ste       9
  CW_SUSP at the statement, phase 3, to end    r19_susp, tick 5 (A): Phase3.st..end   10
  CW_SUSP at the statement, kind walk, run     r19_susp, tick 4: MidWalk.st..ste      8
  CW_SUSP at the statement, kind walk, leaving r19_susp, tick 5 (A): MidWalk.st..Phase3.st 11
  CW_SUSP guard (second walk), skipped         r19_susp, tick 6: Phase3S.g2..g2e      9
  CW_SUSP guard (second walk), run             r19_susp, tick 8: Phase3S.g2..g2r      8
  K8 freeze test, run                          r19_susp, tick 12 (B): EmitPing.e0..e0f 8
  K8 freeze test, skipped                      r19_susp, tick 5 (A): EmitPing.e0..e1  9
  K8 slot test, live                           r19_kill, tick 5 (A): CallerPressA.e0..e0t 9
  K8 slot test, kill-pending                   r19_kill, tick 5 (A): CallerPressA.e1..e2 10
  K8 raise after a `wait press`                r19_press, tick 5 (A): ScnPressA.r0..r0e 31

and Errata 6's raise list, on rom/r19_freeze:

  K8 raise and note after a yield              tick 5 (A): EmitGo.r0..r0e          50
  K8 raise and note after a wait N             tick 5 (A): EmitGo.r1..r1e          45
  CW_SUSP at the statement, into the second walk: run   tick 4: Phase3.st..ste     9
  CW_SUSP at the statement, into the second walk        tick 5 (A): Phase3.st..Phase3S.g0 10
  the guard's skip path, three raises taken back        tick 5 (A): Phase3S.u1..g1e 187

Tick 8's guard runs because Mid's body ended earlier in that walk (the end at
the statement); tick 6's is skipped inside the suspension. Prints each span's
M-cycles (one iteration from the head at that tick) beside its count; exits 1
if any differs. Deletes the spikes/s2/build/ that gbcli build leaves.
"""

import json
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
# (name, rom, tick, unused, from label, to label, keys on the measured
# copy, count); a r19_susp span after tick 5 has the head press A at 5
SPANS = [
    ("CW_SUSP stmt, phase 3, run", "r19_susp", 4, None, "Phase3.st", "Phase3.ste", None, 9),
    ("CW_SUSP stmt, phase 3, to end", "r19_susp", 5, None, "Phase3.st", "Phase3.end", "A@0", 10),
    ("CW_SUSP stmt, kind walk, run", "r19_susp", 4, None, "MidWalk.st", "MidWalk.ste", None, 8),
    ("CW_SUSP stmt, kind walk, leave", "r19_susp", 5, None, "MidWalk.st", "Phase3.st", "A@0", 11),
    ("CW_SUSP guard, skipped", "r19_susp", 6, None, "Phase3S.g2", "Phase3S.g2e", None, 9),
    ("CW_SUSP guard, run", "r19_susp", 8, None, "Phase3S.g2", "Phase3S.g2r", None, 8),
    ("K8 freeze test, run", "r19_susp", 12, None, "EmitPing.e0", "EmitPing.e0f", "B@0", 8),
    ("K8 freeze test, skipped", "r19_susp", 5, None, "EmitPing.e0", "EmitPing.e1", "A@0", 9),
    ("K8 slot test, live", "r19_kill", 5, None, "CallerPressA.e0", "CallerPressA.e0t", "A@0", 9),
    ("K8 slot test, kill-pending", "r19_kill", 5, None, "CallerPressA.e1", "CallerPressA.e2", "A@0", 10),
    ("K8 raise, wait press", "r19_press", 5, None, "ScnPressA.r0", "ScnPressA.r0e", "A@0", 31),
    # Errata 6: the raise list
    ("K8 raise + note, yield", "r19_freeze", 5, None, "EmitGo.r0", "EmitGo.r0e", "A@0", 50),
    ("K8 raise + note, wait N", "r19_freeze", 5, None, "EmitGo.r1", "EmitGo.r1e", "A@0", 45),
    ("CW_SUSP stmt, to 2nd walk, run", "r19_freeze", 4, None, "Phase3.st", "Phase3.ste", None, 9),
    ("CW_SUSP stmt, into 2nd walk", "r19_freeze", 5, None, "Phase3.st", "Phase3S.g0", "A@0", 10),
    ("guard skip, 3 raises undone", "r19_freeze", 5, None, "Phase3S.u1", "Phase3S.g1e", "A@0", 187),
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
        rom = os.path.join(work, f"s2r19c-{name}.gb")
        p = subprocess.run([GBCLI, "build", HERE, "--src", f"rom/{name}", "--include", "include",
                            "--include", "../s1/include", "--out", rom], capture_output=True, text=True)
        if p.returncode:
            raise SystemExit(f"build {name}: {p.stdout}{p.stderr}")
        roms[name] = (rom, syms(rom[:-3] + ".sym"))
    shutil.rmtree(os.path.join(HERE, "build"), ignore_errors=True)
    bad = 0
    for i, (label, name, tick, _, frm, to, keys, count) in enumerate(SPANS):
        rom, s = roms[name]
        session = f"s2-r19cost-{i}"
        subprocess.run([GBCLI, "sessions", "rm", session, "--with-checkpoints", "--dir", work, "--json"],
                       capture_output=True)
        gbcli(work, "run", rom, "--session", session, "--frames", "1")
        # the head: the suspension's A at tick 5 (released at 6) when the span
        # is inside it, then on to the measured tick
        head = [(None, tick)] if tick <= 5 or name != "r19_susp" else \
            [(None, 5), ("A@0", 6)] + ([("-A@0", tick)] if tick > 6 else [])
        for k, t in head:
            run = ["run", "--session", session, "--until", f"u16[{s['wTicks']}] == {t}", "--frames", "600"]
            gbcli(work, *(run + (["--keys", k] if k else [])))
        args = ["measure", f"${s[frm]:04X}..${s[to]:04X}", "--session", session,
                "--iterations", "1", "--frames", "60"]
        if keys:
            args += ["--keys", keys]
        m = gbcli(work, *args)["measure"]["m"]
        ok = m["min"] == m["max"] == count
        bad += not ok
        print(f"{label:31} {name:9} tick {tick:2}  {frm}..{to}: M {m['min']}"
              f"{'' if m['min'] == m['max'] else '-' + str(m['max'])}  count {count}"
              f"  {'ok' if ok else 'DIFFERS'}")
    print(f"r19_cost: {bad} spans differ from their counts")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
