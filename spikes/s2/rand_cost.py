#!/usr/bin/env python3
"""Spike S2: the cycle cost of S1's lowered `rand(0, 1)` (K12) in Pong's serve.

  python3 -I spikes/s2/rand_cost.py WORKDIR

Builds S1's Pong ROM into WORKDIR, finds the serve's K12 sequence by its bytes
(`call Rand0` / `ld b, 2` / `ld c, 0` / `call Range`), enters Play, and runs
`gbcli measure` over three spans per serve, three serves each:

  call     the call site to Range's call site: `call Rand0`, Rand0, `ret`
  range    `ld b, 2` / `ld c, 0` / `call Range`, Range, `ret`
  total    the whole K12 sequence, call site to the instruction after it

Reads S1's ROM only; deletes the spikes/s1/build/ that gbcli build leaves.
"""

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
S1 = os.path.join(os.path.dirname(HERE), "s1")
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
SESSION = "s2-randcost"


def gbcli(work, *args):
    p = subprocess.run([GBCLI, *args, "--dir", work, "--json"], capture_output=True, text=True)
    lines = [ln for ln in p.stdout.splitlines() if ln.startswith("{")]
    out = json.loads(lines[-1]) if lines else {}
    if not out.get("ok"):
        raise SystemExit(f"gbcli {' '.join(args)}: {p.stdout}{p.stderr}")
    return out["result"]


def syms(path):
    out = {}
    for ln in open(path):
        parts = ln.split()
        if len(parts) == 2 and ":" in parts[0]:
            out[parts[1]] = int(parts[0].split(":")[1], 16)
    return out


def main():
    work = os.path.abspath(sys.argv[1])
    os.makedirs(os.path.join(work, ".gbcli"), exist_ok=True)
    rom = os.path.join(work, "pong.gb")
    had_build = os.path.exists(os.path.join(S1, "build"))
    p = subprocess.run([GBCLI, "build", ".", "--src", "rom/pong", "--include", "include",
                        "--include", "../s3/include", "--out", rom], cwd=S1, capture_output=True, text=True)
    if not had_build:
        subprocess.run(["rm", "-r", os.path.join(S1, "build")])
    if p.returncode:
        raise SystemExit(f"build: {p.stdout}{p.stderr}")
    s = syms(rom[:-3] + ".sym")
    r0, rg = s["Rand0"], s["Range"]
    pat = bytes([0xCD, r0 & 0xFF, r0 >> 8, 0x06, 0x02, 0x0E, 0x00, 0xCD, rg & 0xFF, rg >> 8])
    data = open(rom, "rb").read()
    site = data.find(pat)
    if site < 0 or data.find(pat, site + 1) >= 0:
        raise SystemExit("the K12 sequence is not found exactly once")
    print(f"Rand0 ${r0:04X}, Range ${rg:04X}, K12 site ${site:04X}")
    subprocess.run([GBCLI, "sessions", "rm", SESSION, "--dir", work, "--json"], capture_output=True)
    gbcli(work, "run", rom, "--session", SESSION, "--frames", "1")
    gbcli(work, "run", "--session", SESSION, "--until", "u16[wTicks] == 5", "--frames", "2000")
    gbcli(work, "run", "--session", SESSION, "--frames", "6", "--keys", "START@1 -START@4")
    spans = {"call": (site, site + 3), "range": (site + 3, site + 10), "total": (site, site + 10)}
    for name, (a, b) in spans.items():
        m = gbcli(work, "measure", f"${a:04X}..${b:04X}", "--session", SESSION,
                  "--iterations", "3", "--frames", "3000")["measure"]["m"]
        print(f"{name:6} ${a:04X}..${b:04X}  M min {m['min']} max {m['max']} mean {m['mean']}")


if __name__ == "__main__":
    main()
