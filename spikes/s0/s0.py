#!/usr/bin/env python3
"""Spike S0 (job Cq2plK): build, trace, compare, calibrate, R16 and R21.

  python3 -I spikes/s0/s0.py all WORKDIR      # every step below, in order
  python3 -I spikes/s0/s0.py STEP WORKDIR     # doctor | build | compare | r16 | power

doctor   gbcli's `doctor` op over the protocol; prints its checks.
build    three ROMs by the `build` op over the protocol (one `gbcli batch`):
         s0 (spikes/s0/rom unchanged), seed1 and seed2, each a copy of
         rom/main.asm with one ROM-side edit (SEEDS; asserted to apply once).
compare  interp.py traces s0.ldh (programs.S0) under the three registered key
         scripts and the post-hoc s0-mash2, 600 ticks each; compare.py compares each with each ROM; the table
         and every seeded run's report are checked against the answers
         pre-registered in project/2026-11-07-spike-s0-e2e.md (EXPECT).
r16      the RGBDS error classes: each of R16_CASES is one edit to a copy of
         main.asm, built over the protocol; prints each diagnostic, whether
         it names a file:line or only a section, and the s0.ldh line it maps
         to through main.asm's statement labels and section names.
power    R21's power_cycle: 300 ticks of s0-track, `power_cycle`, then the
         boundary protocol from power-on for 120 ticks, compared with a fresh
         interpreter run.

Makes WORKDIR/.gbcli/ first. Deletes the spikes/s0/build/ a build leaves.
Exits 1 if any check fails. GBCLI overrides the binary.
"""

import json
import os
import re
import shutil
import subprocess
import sys
import time

sys.dont_write_bytecode = True       # -I ignores PYTHONDONTWRITEBYTECODE; keep spikes/ free of __pycache__
HERE = os.path.dirname(os.path.abspath(__file__))
S2 = os.path.join(os.path.dirname(HERE), "s2")
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
PY = [sys.executable, "-I"]
# The three pre-registered scripts, then s0-mash2, added after the first run
# (finding ▸ Up and Down at once) and registered before the ROM ran it.
SCRIPTS = ("s0-idle", "s0-track", "s0-mash", "s0-mash2")
TICKS = 600
INCLUDES = ["include", "../s1/include", "../s3/include"]

# ROM-side seeds: (old, new) on rom/main.asm, each found exactly once.
SEEDS = {
    "seed1": [("\tS5 B_VX, 3              ; vx = 3", "\tS5 B_VX, 4              ; vx = 3 (seeded: 4)")],
    "seed2": [("\tCW_T B_T                ; on hit Paddle (line 15)\n\tCW_D Ball_every_L16     ; every frame (line 16)",
               "\tCW_D Ball_every_L16     ; every frame (line 16)\n\tCW_T B_T                ; on hit Paddle (line 15; seeded: swapped)")],
}
# Pre-registered (finding ▸ Pre-registration): (record, field, interpreter, rom), or None for no divergence.
EXPECT = {
    ("s0", s): None for s in SCRIPTS} | {
    ("seed1", "s0-idle"): None, ("seed1", "s0-track"): (66, "actors.Ball[0].vx", "3", "4"),
    ("seed1", "s0-mash"): (78, "actors.Ball[0].vx", "3", "4"),
    ("seed2", "s0-idle"): None, ("seed2", "s0-track"): (74, "actors.Ball[0].pos.x", "9728", "9984"),
    ("seed2", "s0-mash"): (86, "actors.Ball[0].pos.x", "6656", "6912"),
    ("seed1", "s0-mash2"): (66, "actors.Ball[0].vx", "3", "4"),
    ("seed2", "s0-mash2"): (74, "actors.Ball[0].pos.x", "9728", "9984"),
}

# R16: one error class each, seeded into a copy of main.asm: (name, old, new).
R16_CASES = [
    ("symbol already defined", "DEF B_VY EQU 15", "DEF B_VY EQU 15\nDEF B_VX EQU 14"),
    ("syntax error", "\tld bc, $9800 + 1", "\tld bc, $9800 + "),
    ("ldh operand not in $FF00-$FFFF (in a macro)", "\tL2 wMisses", "\tL4 wMisses"),
    ("macro argument missing", "\tC9F 0, 152, 0", "\tC9F 0, 152"),
    ("value truncated (warning)", "\tS5 B_VX, $FE", "\tS5 B_VX, $1FE"),
    ("undefined symbol", "\tjp .L26                 ; T1", "\tjp .L36                 ; T1"),
    ("jr target out of range (link)", "\tjr z, .L9\n\tA1 5\n\tC9F 1, 8, 0",
     "\tjr z, Phase3_Play\n\tA1 5\n\tC9F 1, 8, 0"),
    ("section's fixed address out of range (link)", "WRAMX[UNION_BASE]", "WRAM0[UNION_BASE]"),
    ("section overflows its region (link)", "BallTpl:\n", "BallTpl:\n\tds $4000\n"),
]


def sh(*cmd, cwd=None):
    p = subprocess.run(list(cmd), capture_output=True, text=True, cwd=cwd,
                       env=dict(os.environ, PYTHONDONTWRITEBYTECODE="1"))
    return p.returncode, (p.stdout + p.stderr).strip()


def batch(work, reqs, cwd=HERE, name="s0-batch"):
    path = os.path.join(work, name + ".jsonl")
    with open(path, "w") as f:
        for i, r in enumerate(reqs):
            f.write(json.dumps({"id": str(i), **r}) + "\n")
    p = subprocess.run([GBCLI, "batch", "-F", path, "--json", "--dir", work], cwd=cwd, capture_output=True, text=True)
    if not p.stdout.strip():
        raise SystemExit(f"gbcli batch: {p.stderr.strip()}")
    return [json.loads(ln) for ln in p.stdout.splitlines() if ln.startswith("{")]


def variant(work, name, edits):
    """A copy of rom/main.asm in WORKDIR/rom-NAME/ with each edit applied once."""
    with open(os.path.join(HERE, "rom", "main.asm")) as f:
        src = f.read()
    for old, new in edits:
        if src.count(old) != 1:
            raise SystemExit(f"{name}: edit target found {src.count(old)} times: {old!r}")
        src = src.replace(old, new)
    d = os.path.join(work, "rom-" + name)
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "main.asm"), "w") as f:
        f.write(src)
    return d


def build_req(src, out):
    return {"op": "build", "args": {"dir": ".", "src": [src], "include": INCLUDES, "out": out}}


def clean():
    shutil.rmtree(os.path.join(HERE, "build"), ignore_errors=True)


def doctor(work):
    r = batch(work, [{"op": "doctor"}], name="s0-doctor")[0]
    checks = r.get("result", {}).get("doctor", {}).get("checks") if r.get("ok") else None
    print(f"doctor: ok={r.get('ok')}, {len(checks or [])} checks")
    for c in checks or []:
        print("  ", json.dumps(c))
    print("  result keys:", sorted(r.get("result", {}).get("doctor", {})))
    return bool(r.get("ok") and checks)


def build(work):
    srcs = {"s0": os.path.join(HERE, "rom")} | {n: variant(work, n, e) for n, e in SEEDS.items()}
    resp = batch(work, [build_req(s, os.path.join(work, n + ".gb")) for n, s in srcs.items()], name="s0-build")
    clean()
    ok = True
    for (n, _), r in zip(srcs.items(), resp):
        b = r.get("result", {}).get("build", {})
        print(f"build {n}: ok={r.get('ok')} diagnostics={len(b.get('diagnostics', []))}")
        ok &= bool(r.get("ok"))
    return ok


def compare(work):
    for s in SCRIPTS:
        rc, out = sh(*PY, os.path.join(S2, "interp.py"), "s0", s, str(TICKS), os.path.join(work, f"{s}.jsonl"))
        if rc:
            raise SystemExit(out)
        print(out)
        rc, out = sh(*PY, os.path.join(HERE, "coverage.py"), os.path.join(work, f"{s}.jsonl"))
        print("  coverage", out)
    table, ok = {}, True
    for rom in ("s0", *SEEDS):
        for s in SCRIPTS:
            rc, out = sh(*PY, os.path.join(HERE, "compare.py"), os.path.join(work, f"{s}.jsonl"),
                         os.path.join(work, rom + ".gb"), os.path.join(HERE, "layout.json"), s, work)
            print(f"\n[{rom}] {out}")
            if rc not in (0, 1):
                raise SystemExit(f"compare failed ({rc})")
            n = out.splitlines()[0].rsplit("divergences ", 1)[1]
            m = re.search(r"first divergence: record (\d+) \(tick \d+\), (\S+): interpreter (\S+), rom (\S+)", out)
            got = (int(m.group(1)), m.group(2), m.group(3), m.group(4)) if m else None
            want = EXPECT[rom, s]
            table[rom, s] = (n, got, got == want)
            ok &= got == want
    print("\ndivergences (field-ticks) over 600 ticks, and the first against the pre-registered answer:")
    print(f"{'rom':8}" + "".join(f"{s:>34}" for s in SCRIPTS))
    for rom in ("s0", *SEEDS):
        print(f"{rom:8}" + "".join(
            f"{table[rom, s][0] + (' @' + str(table[rom, s][1][0]) if table[rom, s][1] else '') + (' ok' if table[rom, s][2] else ' MISMATCH'):>34}"
            for s in SCRIPTS))
    return ok


def asm_to_source(asm, line):
    """main.asm line -> s0.ldh line: the nearest statement label (.L<n>/_L<n>/.w<n>) or section name above it."""
    with open(asm) as f:
        lines = f.read().splitlines()
    for i in range(min(line, len(lines)) - 1, -1, -1):
        m = re.search(r'^(?:\w*_L(\d+)::|\.[Lw](\d+))|SECTION "s0\.ldh:(\d+)', lines[i])
        if m:
            return next(g for g in m.groups() if g)
    return None


def r16(work):
    srcs = [variant(work, f"r16-{i}", [(old, new)]) for i, (_, old, new) in enumerate(R16_CASES)]
    resp = batch(work, [build_req(s, os.path.join(work, f"r16-{i}.gb")) for i, s in enumerate(srcs)], name="s0-r16")
    clean()
    sections = {}
    with open(os.path.join(HERE, "rom", "main.asm")) as f:
        for ln in f:
            m = re.match(r'SECTION "(s0\.ldh(?::(\d+))?[^"]*)"', ln)
            if m:
                sections[m.group(1)] = m.group(2)
    ok = True
    for (name, _, _), src, r in zip(R16_CASES, srcs, resp):
        b = r.get("result", {}).get("build") or (r.get("error") or {}).get("result", {}).get("build") or {}
        diags = b.get("diagnostics") or b.get("problems") or []
        text = json.dumps(r.get("error") or diags)
        mapped = []
        for d in diags or [r.get("error", {})]:
            msg = json.dumps(d)
            loc = re.findall(r"main\.asm\(?[:\"]?\s*,?\s*\"?line\"?:?\s*(\d+)|main\.asm\((\d+)\)|main\.asm:(\d+)", msg)
            nums = [int(g) for t in loc for g in t if g]
            if not nums and isinstance(d, dict) and str(d.get("file", "")).endswith("main.asm") and d.get("line"):
                nums = [int(d["line"])]
            sec = next((s for s in sections if s in msg), None)
            line = asm_to_source(os.path.join(src, "main.asm"), nums[0]) if nums else None
            how = (f"main.asm:{nums[0]} -> s0.ldh:{line}" if line
                   else f"UNMAPPED (main.asm:{nums[0]} is outside every construct)" if nums
                   else f"section '{sec}' -> s0.ldh:{sections[sec]}" if sec and sections[sec]
                   else f"section '{sec}' (no line in its name)" if sec else "UNMAPPED")
            mapped.append(how)
        good = mapped and all(m != "UNMAPPED" and not m.endswith("(no line in its name)") for m in mapped)
        ok &= bool(good)
        print(f"r16 [{name}]: build ok={r.get('ok')}; {'MAPPED' if good else 'NOT MAPPED'}: {'; '.join(mapped)}")
        print(f"   diagnostic: {text[:600]}")
    return ok


def power(work):
    """R21: power_cycle resets everything (the cart has no battery) and the ROM runs as from boot."""
    sys.path.insert(0, HERE)
    sys.path.insert(1, S2)
    import compare as C
    import interp
    import programs
    rom = os.path.join(work, "s0.gb")
    trace = os.path.join(work, "s0-track.jsonl")
    with open(trace) as f:
        raw = [json.loads(ln) for ln in f]
    run = C.Run(os.path.join(HERE, "layout.json"), rom, "s0-track", 300)
    gb = C.Gb("s0-power", rom, work)
    gb("run", until=run.ready, frames=600)
    prev = set()
    for k in range(300):
        args, prev = run.tick_args(k, prev, reads=(k == 299))
        res = gb("run", **args)
    before = run.decode([int(x["value"]) for x in res["reads"]])[0]
    t0 = time.monotonic()
    pc = gb("power_cycle")
    secs = time.monotonic() - t0
    print(f"power_cycle: {json.dumps(pc.get('power_cycle'))} in {secs:.2f} s; before it: ticks {before['ticks']}, "
          f"misses {before['vars.misses']}, rng {before['rng.default']}, held {sorted(prev)}")
    after_on = gb("read", reads=["pc", "u16[wTicks]", "[wMisses]", "u16[wRng]"], allow_uninit=True)["reads"]
    print("  at power-on:", [(r["expr"], r["value"]) for r in after_on])
    gb("run", until=run.ready, frames=600)
    m = interp.Machine(programs.PROGRAMS["s0"], programs.SCRIPTS["s0-idle"])
    run.keys = programs.SCRIPTS["s0-idle"]
    div = 0
    for k in range(120):
        args, prev = run.tick_args(k, prev)
        got = run.decode([int(x["value"]) for x in gb("run", **args)["reads"]])[0]
        m.tick()
        rec = C.oracle.flatten(m.record())
        for p, v in got.items():
            if rec.get(p, v) != v:
                div += 1
    gb.close()
    print(f"  after power_cycle: 120 ticks of s0-idle from power-on against a fresh interpreter: divergences {div}")
    return div == 0 and pc.get("power_cycle") is not None and raw[0]["tick"] == 1


def main():
    step, work = sys.argv[1], os.path.abspath(sys.argv[2])
    os.makedirs(os.path.join(work, ".gbcli"), exist_ok=True)
    steps = {"doctor": doctor, "build": build, "compare": compare, "r16": r16, "power": power}
    todo = list(steps) if step == "all" else [step]
    results = {}
    for s in todo:
        print(f"\n===== {s}")
        results[s] = steps[s](work)
    print("\n" + ", ".join(f"{s}: {'PASS' if ok else 'FAIL'}" for s, ok in results.items()))
    sys.exit(0 if all(results.values()) else 1)


if __name__ == "__main__":
    main()
