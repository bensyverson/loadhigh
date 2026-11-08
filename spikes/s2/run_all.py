#!/usr/bin/env python3
"""Spike S2 driver: every figure in the finding, in one command.

  python3 -I spikes/s2/run_all.py WORKDIR

1. the order cases: build rom/das, rom/ev, rom/ev_swapped; trace das and
   event in the interpreter; compare each ROM through oracle.py (ev_swapped
   must diverge: it is the calibration).
2. Pong in the interpreter: 3,600 ticks under each of its three key scripts,
   traces written to WORKDIR/pong-*.jsonl for the ROM comparison once S1's
   build and layout exist (oracle.py TRACE ROM LAYOUT SCRIPT WORKDIR).
The numeric cases are num.py's; R15 is r15.py's.
"""

import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
PY = [sys.executable, "-I"]


def sh(*cmd):
    p = subprocess.run(list(cmd), capture_output=True, text=True,
                       env=dict(os.environ, PYTHONDONTWRITEBYTECODE="1"))
    return p.returncode, (p.stdout + p.stderr).strip()


def main():
    work = sys.argv[1]
    os.makedirs(work, exist_ok=True)
    failures = 0
    for name in ("das", "ev", "ev_swapped"):
        rc, out = sh(GBCLI, "build", HERE, "--src", f"rom/{name}", "--out", os.path.join(work, f"s2-{name}.gb"))
        if rc:
            raise SystemExit(f"build {name}: {out}")
    for prog, script, n in (("das", "das", 120), ("event", "event", 60)):
        rc, out = sh(*PY, os.path.join(HERE, "interp.py"), prog, script, str(n), os.path.join(work, f"{prog}.jsonl"))
        print(out)
        failures += rc != 0
    for rom, prog, expect_div in (("das", "das", False), ("ev", "event", False), ("ev_swapped", "event", True)):
        rc, out = sh(*PY, os.path.join(HERE, "oracle.py"), os.path.join(work, f"{prog}.jsonl"),
                     os.path.join(work, f"s2-{rom}.gb"), os.path.join(HERE, "layout", f"{prog}.json"), prog, work)
        print(out)
        ok = (rc == 1) if expect_div else (rc == 0)
        print(f"  -> {'as expected' if ok else 'UNEXPECTED'} ({'calibration: must diverge' if expect_div else 'must agree'})")
        failures += not ok
    for script in ("pong-idle", "pong-track", "pong-mash"):
        rc, out = sh(*PY, os.path.join(HERE, "interp.py"), "pong", script, "3600", os.path.join(work, f"{script}.jsonl"))
        print(out)
        failures += rc != 0
    print(f"\nrun_all: {failures} unexpected results")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
