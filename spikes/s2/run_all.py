#!/usr/bin/env python3
"""Spike S2 driver: every figure in the finding, in one command.

  python3 -I spikes/s2/run_all.py WORKDIR

1. the order cases: build rom/das, rom/ev, rom/ev_swapped; trace das and
   event in the interpreter; compare each ROM through oracle.py (ev_swapped
   must diverge: it is the calibration).
2. Fourteenth round 9 (R13): rom/ev_cw is event lowered through the frozen
   table's compiled walk and must diverge (a wait entered through an emit
   resumes a tick early: the finding's table defect); rom/ev_cw_fix adds the
   proposed fix and must agree. The interpreter's cases are
   test_interp_order.py's, run here with test_interp_keys.py's.
3. R13 against the re-frozen table (spikes/patterns.md Errata 4): the
   interpreter's r13-wait, r13-for and r13-walk cases, each against a ROM
   lowered from the new rows (include/r13.inc: rom/r13_wait, r13_for,
   r13_walk), which must agree, and against the same program lowered from
   Errata 3's rows (rom/r13_*_e3) or with CW_KILL left out
   (rom/r13_walk_nokill), which must diverge: the calibrations.
4. The Nineteenth round against Errata 5: the interpreter's r19-susp,
   r19-kill and r19-press cases, each against a ROM lowered from Errata 5's
   rows (include/r19.inc: rom/r19_susp, r19_kill, r19_press), which must
   agree, and against the same program lowered from Errata 4's rows
   (rom/r19_*_e4) or with K8's freeze test left out (rom/r19_susp_nofreeze),
   which must diverge.
4b. Errata 6: the interpreter's r19-freeze (a record an emit enters ahead,
   frozen at its turn in the same tick, for a yield, a wait N and a wait
   press) against rom/r19_freeze, lowered from Errata 6's raise list until
   Errata 7 and from Errata 7's raise marks since, which must agree, and
   rom/r19_freeze_e5, lowered from Errata 5, which must diverge.
4c. Errata 7: the interpreter's r19-owner (a pooled kind's leader suspends
   others after the same emit raised a follower's slot, which the CW_SUSP
   owner test skips) and r19-self (the leader in slot 0: the emit's later
   entry of the same script on slot 1 is into a frozen owner) against
   rom/r19_owner and rom/r19_self, lowered from Errata 7, which must agree,
   and rom/r19_owner_e6 and rom/r19_self_e6, lowered from Errata 6, which
   must diverge.
4d. Errata 8: the interpreter's r19-scenes (K emits into J, ahead, in scene
   A, where L then suspends others, and in scene B, which has no suspend
   site) against rom/r19_scenes, lowered from Errata 8 (the suspension words
   program-fixed, K8's dispatch per scene through a vector), which must
   agree, and rom/r19_scenes_e7, the review's reading of Errata 7 (one
   dispatch carrying A's mark into B, the words in A's scene record), which
   must diverge.
4e. Errata 9: r19-sw (on r19-scenes: the goto lands while L's bit is set),
   r19-vec (B's dispatch enters B's own handler), r19-m (M, behind J, emits
   into it in B), r19-nest (M's emit nests one into J from scene code) and
   r19-hit (phase 4 emits into J), each against a ROM lowered from Errata 9,
   which must agree, and against a calibration that must diverge: the scene
   change without its clear of wSuspend (rom/r19_scenes_noclr), B's vector
   never written (rom/r19_vec_stale), and Errata 8's one raise per dispatch
   (rom/r19_m_e8, r19_nest_e8, r19_hit_e8).
4f. Errata 10: r19-start and r19-start2 (scene B's main emits in its first
   block, which now runs at the main's first turn) against rom/r19_start,
   which must agree; rom/r19_start_e9 (the block run in the scene change,
   as include/r19_scenes.inc did until Errata 10), which must diverge on
   r19-start2; and rom/r19_start_zero, the review's patch to that runtime.
5. Pong in the interpreter: 3,600 ticks under each of the first key scripts,
   traces written to WORKDIR/pong-*.jsonl.
The numeric cases are num.py's; R15 is r15.py's; the Pong comparison against
S1's ROM is pong_oracle.py's.
"""

import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
PY = [sys.executable, "-I", "-B"]   # -I ignores PYTHONDONTWRITEBYTECODE
# (rom, script, must diverge, why): R13 against patterns.md Errata 4; the
# script names its program too, but for those in PROGRAM_OF
R13 = (("r13_wait", "r13-wait", False, "Errata 4: K8 raise, a T record for the yield: must agree"),
       ("r13_wait_e3", "r13-wait", True, "calibration, Errata 3's walk: the wait and the yield resume early"),
       ("r13_for", "r13-for", False, "Errata 4: F1 skips a kill-pending slot: must agree"),
       ("r13_for_e3", "r13-for", True, "calibration, Errata 3's slot test visits it"),
       ("r13_walk", "r13-walk", False, "Errata 4: CW_SLOT's test and CW_KILL: must agree"),
       ("r13_walk_e3", "r13-walk", True, "calibration, Errata 3's CW_SLOT runs a killed slot"),
       ("r13_walk_nokill", "r13-walk", True, "calibration, CW_SLOT without CW_KILL runs a self-killed slot on"),
       # the Nineteenth round against patterns.md Errata 5 (include/r19.inc)
       ("r19_susp", "r19-susp", False, "Errata 5: the second walk carries every trail, K8 freeze test: must agree"),
       ("r19_susp_e4", "r19-susp", True, "calibration, Errata 4: the end from the next tick, emits enter frozen owners"),
       ("r19_susp_nofreeze", "r19-susp", True, "calibration, Errata 5's walks without K8's freeze test"),
       ("r19_kill", "r19-kill", False, "Errata 5: K8's and phase 4's slot test is F1's: must agree"),
       ("r19_kill_e4", "r19-kill", True, "calibration, Errata 4's liveness test enters a killed slot"),
       ("r19_press", "r19-press", False, "Errata 5: a T record raised for a wait press entered ahead: must agree"),
       ("r19_press_e4", "r19-press", True, "calibration, Errata 4: an R record sees the entering press"),
       # Errata 6 (include/r19.inc): a record raised and frozen in one tick
       ("r19_freeze", "r19-freeze", False, "Errata 7: the raise marks, taken back by the skipping guard: must agree"),
       ("r19_freeze_e5", "r19-freeze", True, "calibration, Errata 5: the frozen raise is never taken back"),
       # Errata 7 (include/r19.inc): a pooled kind's `suspend others` and raised slots
       ("r19_owner", "r19-owner", False, "Errata 7: the owner test's skip takes the raise back: must agree"),
       ("r19_owner_e6", "r19-owner", True, "calibration, Errata 6: the owner test skips with the raise standing"),
       ("r19_self", "r19-self", False, "Errata 7: K8's freeze test holds the entered script's own bit: must agree"),
       ("r19_self_e6", "r19-self", True, "calibration, Errata 6: the emit enters the script on a frozen slot"),
       # Errata 8 (include/r19_scenes.inc): kinds shared by a scene with a suspend site and one without
       ("r19_scenes", "r19-scenes", False, "Errata 8: program-fixed words, a per-scene dispatch: must agree"),
       ("r19_scenes_e7", "r19-scenes", True, "calibration, Errata 7 as read: A's mark writes B's field"),
       # Errata 9 (include/r19_scenes.inc): the raise follows the emitter's walk position
       ("r19_scenes", "r19-sw", False, "Errata 9: the goto lands while L's bit is set: must agree"),
       ("r19_scenes_noclr", "r19-sw", True, "calibration, the scene change leaves wSuspend set"),
       ("r19_vec", "r19-vec", False, "Errata 9: B's dispatch enters B's own `on go`: must agree"),
       ("r19_vec_stale", "r19-vec", True, "calibration, B's vector never written: B runs A's dispatch"),
       ("r19_m", "r19-m", False, "Errata 9: the raise compares the emitter's position: must agree"),
       ("r19_m_e8", "r19-m", True, "calibration, Errata 8: M, behind J, raises it"),
       ("r19_nest", "r19-nest", False, "Errata 9: a nested emit inherits the position: must agree"),
       ("r19_nest_e8", "r19-nest", True, "calibration, Errata 8: the scene's inner emit raises J"),
       ("r19_hit", "r19-hit", False, "Errata 9: phase 4's emit neither raises nor marks: must agree"),
       ("r19_hit_e8", "r19-hit", True, "calibration, Errata 8: phase 4 raises and marks"),
       # Errata 10: a scene's main's first block runs at the main's first turn
       ("r19_start", "r19-start", False, "Errata 10: main's first block at its turn: must agree"),
       ("r19_start", "r19-start2", False, "Errata 10: after K's emit in A: must agree"),
       ("r19_start_e9", "r19-start2", True, "calibration, the block run in the scene change reads K's place"),
       ("r19_start_zero", "r19-start2", False, "the review's patch to that runtime (0 first): agrees too"))
# A script run on another script's program; every other script names its own.
PROGRAM_OF = {"r19-sw": "r19-scenes", "r19-start2": "r19-start"}


def sh(*cmd):
    p = subprocess.run(list(cmd), capture_output=True, text=True,
                       env=dict(os.environ, PYTHONDONTWRITEBYTECODE="1"))
    return p.returncode, (p.stdout + p.stderr).strip()


def agrees_as_expected(rc, out, expect_div):
    """oracle.py's verdict against the expectation. A divergence counts only
    when the oracle ran and reported one: a crash also exits 1, and must not
    pass a calibration (2026-11-09: two broken layouts did)."""
    diverged = rc == 1 and re.search(r"divergences [1-9]", out) is not None
    agreed = rc == 0 and re.search(r"divergences 0\b", out) is not None
    return diverged if expect_div else agreed


def main():
    work = sys.argv[1]
    os.makedirs(work, exist_ok=True)
    failures = 0
    for name in ("das", "ev", "ev_swapped", "ev_cw", "ev_cw_fix") + tuple(rom for rom, _, _, _ in R13):
        rc, out = sh(GBCLI, "build", HERE, "--src", f"rom/{name}", "--include", "include",
                     "--include", "../s1/include", "--out", os.path.join(work, f"s2-{name}.gb"))
        if rc:
            raise SystemExit(f"build {name}: {out}")
    shutil.rmtree(os.path.join(HERE, "build"), ignore_errors=True)
    for prog, script, n in (("das", "das", 120), ("event", "event", 60)):
        rc, out = sh(*PY, os.path.join(HERE, "interp.py"), prog, script, str(n), os.path.join(work, f"{prog}.jsonl"))
        print(out)
        failures += rc != 0
    for rom, prog, expect_div in (("das", "das", False), ("ev", "event", False), ("ev_swapped", "event", True),
                                  ("ev_cw", "event", True), ("ev_cw_fix", "event", False)):
        rc, out = sh(*PY, os.path.join(HERE, "oracle.py"), os.path.join(work, f"{prog}.jsonl"),
                     os.path.join(work, f"s2-{rom}.gb"), os.path.join(HERE, "layout", f"{prog}.json"), prog, work)
        print(out)
        ok = agrees_as_expected(rc, out, expect_div)
        why = {"ev_swapped": "calibration: must diverge",
               "ev_cw": "the frozen table's walk: diverges, a defect"}.get(rom, "must agree")
        print(f"  -> {'as expected' if ok else 'UNEXPECTED'} ({why})")
        failures += not ok
    for prog, n in (("r13-wait", 60), ("r13-for", 12), ("r13-walk", 20),
                    ("r19-susp", 20), ("r19-kill", 16), ("r19-press", 24), ("r19-freeze", 20),
                    ("r19-owner", 20), ("r19-self", 20), ("r19-scenes", 22), ("r19-sw", 22),
                    ("r19-vec", 22), ("r19-m", 18), ("r19-nest", 18), ("r19-hit", 20),
                    ("r19-start", 18), ("r19-start2", 18)):
        rc, out = sh(*PY, os.path.join(HERE, "interp.py"), PROGRAM_OF.get(prog, prog), prog, str(n),
                     os.path.join(work, f"{prog}.jsonl"))
        print(out)
        failures += rc != 0
    for rom, script, expect_div, why in R13:
        rc, out = sh(*PY, os.path.join(HERE, "oracle.py"), os.path.join(work, f"{script}.jsonl"),
                     os.path.join(work, f"s2-{rom}.gb"),
                     os.path.join(HERE, "layout", f"{PROGRAM_OF.get(script, script)}.json"), script, work)
        print(out)
        ok = agrees_as_expected(rc, out, expect_div)
        print(f"  -> {'as expected' if ok else 'UNEXPECTED'} ({why})")
        failures += not ok
    for tests in ("test_interp_order.py", "test_interp_keys.py", "test_interp_r19.py"):
        rc, out = sh(*PY, "-m", "unittest", "discover", "-s", HERE, "-p", tests)
        print(f"{tests}: {out.splitlines()[-1] if out else ''}")
        failures += rc != 0
    for script in ("pong-idle", "pong-track", "pong-mash"):
        rc, out = sh(*PY, os.path.join(HERE, "interp.py"), "pong", script, "3600", os.path.join(work, f"{script}.jsonl"))
        print(out)
        failures += rc != 0
    print(f"\nrun_all: {failures} unexpected results")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
