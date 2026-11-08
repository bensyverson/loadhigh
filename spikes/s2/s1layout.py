#!/usr/bin/env python3
"""Spike S2: S1's Pong state map (spikes/s1/layout.json) as an oracle layout.

  python3 -I spikes/s2/s1layout.py S1_LAYOUT.json ROM.sym OUT.json

S1's file is frozen, so this adapts it rather than editing it. What changes:

- the tick boundary is the same on both sides, written two ways: S1's "state
  at --until u16[wTicks] == N is the end of tick N-1" is trace.md's record N
  (06 ▸ Trace). Only the counter's width differs: S1's wTicks is u16.
- `_about`, `_types` and the `note`/`valid_when` keys are documentation;
  `$ready` becomes `pc == MainLoop` (after init, before tick 0's phase 1).
- addresses of S1's globals are re-resolved by symbol, because a rebuild of
  S1's sources moves them (layout.json's are stale for wP1 wP2 wLoser);
  the union page's offsets are main.asm's EQUs and do not move.
- pool paths name the kind, as the trace does (`actors.paddles[i]` is
  `actors.Paddle[i]`); `rng.0` is the default stream, `rng.default`.
- an actor's `kind` byte is its liveness (`$live`: nonzero, bit 7 clear) and
  pool counts are derived from it (`$pools`); `trail.*` records are resume
  points, the trace's `at` (`$at`), printed beside a divergence, not compared.
- excluded (`$excluded`, each with its reason): measured.* (04 §11),
  anim_t (a timer's internal counter, 04 §11), sfx_requested_this_tick and
  scene.Play.b (not compared state: an effect and a script local), and
  pools.Ball.count (Ball is a single kind in the source; S1 lowers it as a
  one-slot pool, so it has no pool count in the trace).
"""

import json
import re
import sys

# S1's global paths and the symbols spikes/s1/mklayout.py took them from.
SYMBOL = {"ticks": "wTicks", "scene": "wScene", "vars.p1": "wP1", "vars.p2": "wP2",
          "vars.loser": "wLoser", "rng.0": "wRng", "measured.tear": "wTear",
          "measured.tear_unallowed": "wTearUnallowed", "sfx_requested_this_tick": "wSfxReq"}
POOL_KIND = {"paddles": "Paddle", "Ball": "Ball"}
EXCLUDED = {
    "measured.tear": "ROM measurement, not compared (04 §11)",
    "measured.tear_unallowed": "ROM measurement, fails the run when > 0, not compared (04 §11)",
    "sfx_requested_this_tick": "a sound effect request, not compared state (04 §11)",
    "scene.Play.b": "a script local held across a wait, not compared state (04 §11)",
    "pools.Ball.count": "Ball is a single kind in the source; S1 lowers it as a 1-slot pool",
}


def symbols(path):
    syms = {}
    with open(path) as f:
        for ln in f:
            parts = ln.split()
            if len(parts) == 2 and ":" in parts[0]:
                syms[parts[1]] = int(parts[0].split(":")[1], 16)
    return syms


def adapt(s1, syms):
    out = {"$ready": "pc == MainLoop", "$live": {}, "$pools": {}, "$at": {}, "$excluded": dict(EXCLUDED)}
    drift = []
    for path, spec in s1.items():
        if path.startswith("_") or path == "$ready" or path in EXCLUDED:
            continue
        if "derived" in spec:                      # pools.<name>.count
            name = path.split(".")[1]
            out["$pools"][name] = [f"actors.{POOL_KIND[name]}[{i}]" for i in range(8)
                                   if f"actors.{name}[{i}].kind" in s1]
            continue
        addr = spec["address"]
        if path in SYMBOL:
            want = syms[SYMBOL[path]]
            if int(addr.lstrip("$"), 16) != want:
                drift.append(f"{path}: layout.json {addr}, {SYMBOL[path]} is ${want:04X} in this build")
            addr = SYMBOL[path]
        m = re.fullmatch(r"actors\.(\w+)\[(\d+)\]\.(.+)", path)
        if m:
            owner = f"actors.{POOL_KIND[m.group(1)]}[{m.group(2)}]"
            field = m.group(3)
            if field == "kind":
                out["$live"][owner] = addr
                continue
            if field.startswith("trail."):
                out["$at"].setdefault(owner[7:], []).append(addr)
                continue
            if field == "anim_t":
                out["$excluded"][path] = "a timer's internal counter, not compared (04 §11)"
                continue
            path = f"{owner}.{field}"
        elif path == "scene.trail.main":
            # "$D003 when scene == 1, else $D001": both records, the scene id picks
            out["$at"]["scene"] = {"Play": "$D003", "*": "$D001"}
            continue
        elif path == "rng.0":
            path = "rng.default"
        ty = spec["type"]
        if "enum" in spec and path == "scene":     # the trace names the scene
            names = [spec["enum"][str(i)] for i in range(len(spec["enum"]))]
            ty = "enum:" + ",".join(names)
        out[path] = {"address": addr, "type": ty}  # other enums: the trace has the index
    return out, drift


def main():
    s1_path, sym_path, out_path = sys.argv[1:4]
    with open(s1_path) as f:
        s1 = json.load(f)
    out, drift = adapt(s1, symbols(sym_path))
    with open(out_path, "w") as f:
        json.dump(out, f, indent=1)
    compared = [k for k in out if not k.startswith("$")]
    print(f"{out_path}: {len(compared)} compared paths, {len(out['$live'])} live tests, "
          f"{len(out['$excluded'])} excluded")
    for d in drift:
        print("re-resolved by symbol:", d)


if __name__ == "__main__":
    main()
