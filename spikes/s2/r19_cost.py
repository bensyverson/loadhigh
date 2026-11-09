#!/usr/bin/env python3
"""Spike S2: the measured cycle cost of patterns.md Errata 5's to 9's new
and changed rows, on the Nineteenth round's ROMs that lower them
(include/r19.inc and include/r19_scenes.inc), against the per-instruction
counts the table states.

  python3 -B -I spikes/s2/r19_cost.py WORKDIR

Builds rom/r19_susp, r19_kill, r19_press, r19_freeze, r19_owner, r19_self,
r19_scenes, r19_m and r19_hit into WORKDIR, then runs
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

and Errata 6's jump into the second walk and Errata 7's raise marks (which
replaced Errata 6's list, whose spans, 50, 45 and 187, were measured on
rom/r19_freeze as Errata 6 lowered it), on rom/r19_freeze:

  K8 raise and mark after a yield              tick 5 (A): EmitGo.r0..r0e          54
  K8 raise and mark after a wait N             tick 5 (A): EmitGo.r1..r1e          49
  CW_SUSP at the statement, into the second walk: run   tick 4: Phase3.st..ste     9
  CW_SUSP at the statement, into the second walk        tick 5 (A): Phase3.st..Phase3S.g0 10
  the guard's skip path, three raises taken back        tick 5 (A): Phase3S.u1..g1e 61
  RAISE_UNMARK, the chain empty                         tick 4: Start.um..ume      8
  RAISE_UNMARK, three links                             tick 5 (A): Start.um..ume  79

and Errata 7's owner test, on rom/r19_owner and rom/r19_self:

  the owner test, another slot (low byte differs)  r19_owner, tick 6: WWalkS.ot..skip   17
  its skip path, one raise taken back              r19_owner, tick 5 (A): WWalkS.skip..done 26
  its skip path, the chain empty                   r19_owner, tick 6: WWalkS.skip..done 8
  the owner test, the issuer                       r19_self, tick 6: WWalkS.ot..run     21
  RAISE_UNMARK, two links                          r19_owner, tick 5 (A): Start.um..ume 62

and Errata 8's dispatch vector, on rom/r19_scenes (include/r19_scenes.inc):

  K8 from shared kind code, through the scene's vector  tick 3 (A): KPressA.v..EmitGoA 10

(`call wEmitGo` 6, then the vector's `jp EmitGoA` 4, where a direct call is 6.)

and Errata 9's emit position, on rom/r19_m (B from tick 4) and rom/r19_hit:

  the emitting block's store of its position    r19_m, tick 11 (A): KPressA..KPressA.v   6
  the compare before J's raise, raising          r19_m, tick 11 (A): EmitGoB.c..ce        8
  the compare, not raising (M behind J)          r19_m, tick 7 (B): EmitGoB.c..s          9
  the compare, not raising (phase 4)             r19_hit, tick 3 (B): EmitGoA.c..s        9

(`ld a, n` 2 + `ld [wEmitPos], a` 4; `ld a, [wEmitPos]` 4 + `cp n` 2 +
`jr nc` 2, or 3 taken.)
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
def TO_B_THEN(tick):
    """A head that presses Select at 3 (scene B from 4, its actors live from
    5) and runs on to the measured tick."""
    return [(None, 3), ("SELECT@0", 4), ("-SELECT@0", tick)]


# (name, rom, tick, head or None, from label, to label, keys on the measured
# copy, count); with no head given, a span after tick 5 in a ROM of
# SUSPENDING has the head press A at 5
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
    # Errata 6: the test at the statement into the second walk
    ("CW_SUSP stmt, to 2nd walk, run", "r19_freeze", 4, None, "Phase3.st", "Phase3.ste", None, 9),
    ("CW_SUSP stmt, into 2nd walk", "r19_freeze", 5, None, "Phase3.st", "Phase3S.g0", "A@0", 10),
    # Errata 7: the raise marks (Errata 6's list measured 50, 45 and 187 here)
    ("K8 raise + mark, yield", "r19_freeze", 5, None, "EmitGo.r0", "EmitGo.r0e", "A@0", 54),
    ("K8 raise + mark, wait N", "r19_freeze", 5, None, "EmitGo.r1", "EmitGo.r1e", "A@0", 49),
    ("guard skip, 3 raises taken", "r19_freeze", 5, None, "Phase3S.u1", "Phase3S.g1e", "A@0", 61),
    ("RAISE_UNMARK, empty", "r19_freeze", 4, None, "Start.um", "Start.ume", None, 8),
    ("RAISE_UNMARK, 3 links", "r19_freeze", 5, None, "Start.um", "Start.ume", "A@0", 79),
    ("owner test, another slot", "r19_owner", 6, None, "WWalkS.ot", "WWalkS.skip", None, 17),
    ("owner skip, 1 raise taken", "r19_owner", 5, None, "WWalkS.skip", "WWalkS.done", "A@0", 26),
    ("owner skip, chain empty", "r19_owner", 6, None, "WWalkS.skip", "WWalkS.done", None, 8),
    ("owner test, the issuer", "r19_self", 6, None, "WWalkS.ot", "WWalkS.run", None, 21),
    ("RAISE_UNMARK, 2 links", "r19_owner", 5, None, "Start.um", "Start.ume", "A@0", 62),
    # Errata 8: K8 reached from a kind shared by two scenes, through the vector
    ("K8 call via scene vector", "r19_scenes", 3, None, "KPressA.v", "EmitGoA", "A@0", 10),
    # Errata 9: the emitter's walk position, stored by the emitting block and
    # compared before a raise that emitters on both sides of J reach (B's
    # dispatch in r19-m; A's in r19-hit, where phase 4 emits)
    ("emit position store", "r19_m", 11, TO_B_THEN(11), "KPressA", "KPressA.v", "A@0", 6),
    ("position compare, raise", "r19_m", 11, TO_B_THEN(11), "EmitGoB.c", "EmitGoB.ce", "A@0", 8),
    ("position compare, no raise", "r19_m", 7, TO_B_THEN(7), "EmitGoB.c", "EmitGoB.s", "B@0", 9),
    ("position compare, phase 4", "r19_hit", 3, None, "EmitGoA.c", "EmitGoA.s", "B@0", 9),
]
SUSPENDING = ("r19_susp", "r19_owner", "r19_self")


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
    for i, (label, name, tick, given, frm, to, keys, count) in enumerate(SPANS):
        rom, s = roms[name]
        session = f"s2-r19cost-{i}"
        subprocess.run([GBCLI, "sessions", "rm", session, "--with-checkpoints", "--dir", work, "--json"],
                       capture_output=True)
        gbcli(work, "run", rom, "--session", session, "--frames", "1")
        # the head: the suspension's A at tick 5 (released at 6) when the span
        # is inside it, then on to the measured tick; or the span's own head
        head = given if given else [(None, tick)] if tick <= 5 or name not in SUSPENDING else \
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
        print(f"{label:31} {name:10} tick {tick:2}  {frm}..{to}: M {m['min']}"
              f"{'' if m['min'] == m['max'] else '-' + str(m['max'])}  count {count}"
              f"  {'ok' if ok else 'DIFFERS'}")
    print(f"r19_cost: {bad} spans differ from their counts")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
