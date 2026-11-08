#!/usr/bin/env python3
"""Spike S2: compare an interpreter trace with a ROM, tick by tick (trace.md).

  python3 -I spikes/s2/oracle.py TRACE.jsonl ROM LAYOUT.json SCRIPT WORKDIR

TRACE is interp.py's output; ROM a built .gb with its .sym beside it; LAYOUT
maps each compared field path to {address, type} (address: a symbol or a
number, optionally "sym+N"; type: u8 i8 u16 i16 u32 i32 fx px bool, or
"enum:A,B,C"), plus an optional "$ready" gbcli expression that holds once the
ROM is ready for tick 0 (default: wTicks reads 0). SCRIPT is the key script's
name in programs.SCRIPTS. One gbcli batch drives the whole run: per tick, the
key changes for that tick at frame offset 0, then `run --until` the tick
counter reaches k + 1, reading every layout field at the stop.
Prints the first divergence (tick, field, both values, the interpreter's
`at`) and a summary; exits 1 on any divergence. GBCLI overrides the binary.
"""

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import programs  # noqa: E402

GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
WIDTH = {"u8": 1, "i8": 1, "bool": 1, "u16": 2, "i16": 2, "fx": 2, "px": 3, "u32": 4, "i32": 4}
SIGNED = {"i8", "i16", "i32", "fx", "px"}
KEYNAME = {"a": "A", "b": "B", "start": "START", "select": "SELECT",
           "up": "UP", "down": "DOWN", "left": "LEFT", "right": "RIGHT"}


def flatten(rec):
    """An interpreter trace record as {field path: value} (06 ▸ Trace, compared part)."""
    out = {"ticks": rec["tick"], "scene": rec["scene"]}
    for k, v in rec["vars"].items():
        out[f"vars.{k}"] = v
    for k, v in rec["scene_fields"].items():
        out[f"scene_fields.{k}"] = v
    for a in rec["actors"]:
        base = f"actors.{a['kind']}[{a['slot']}]"
        out[base + ".gen"] = a["gen"]
        for k, v in a["fields"].items():
            out[f"{base}.{k}"] = v
    for k, v in rec["pools"].items():
        out[f"pools.{k}"] = v
    for k, v in rec["camera"].items():
        out[f"camera.{k}"] = v
    for k, v in rec["rng"].items():
        out[f"rng.{k}"] = v
    return out


def symbols(rom):
    syms = {}
    with open(rom[:-3] + ".sym") as f:
        for ln in f:
            parts = ln.split()
            if len(parts) == 2 and ":" in parts[0]:
                syms[parts[1]] = int(parts[0].split(":")[1], 16)
    return syms


def address(spec, syms):
    if isinstance(spec, int):
        return spec
    name, _, off = spec.partition("+")
    base = syms[name] if name in syms else int(name, 0)
    return base + (int(off, 0) if off else 0)


def decode(ty, raw):
    if ty.startswith("enum:"):
        return ty[5:].split(",")[raw[0]]
    n = int.from_bytes(bytes(raw), "little", signed=ty in SIGNED)
    return n


def main():
    trace, rom, layout_path, script, work = sys.argv[1:6]
    with open(layout_path) as f:
        layout = json.load(f)
    ready = layout.pop("$ready", None)
    with open(trace) as f:
        recs = [flatten(json.loads(ln)) for ln in f]
    syms = symbols(rom)
    fields = []
    for path, spec in layout.items():
        ty = spec["type"]
        w = 1 if ty.startswith("enum:") else WIDTH[ty]
        fields.append((path, ty, address(spec["address"], syms), w))
    tick_addr = address(layout["ticks"]["address"], syms)
    until_k = lambda k: f"u16[{tick_addr}] == {k & 0xFFFF} && u16[{tick_addr + 2}] == {k >> 16}"
    session = "s2-oracle-" + os.path.basename(rom)[:-3].replace("_", "-").lower()
    subprocess.run([GBCLI, "sessions", "rm", session], cwd=work, capture_output=True)
    keys = programs.SCRIPTS[script]
    reads = [f"[{a + i}]" for _, _, a, w in fields for i in range(w)]
    req = os.path.join(work, session + ".jsonl")
    with open(req, "w") as f:
        f.write(json.dumps({"id": "ready", "session": session, "op": "run",
                            "args": {"until": ready or until_k(0), "frames": 600}}) + "\n")
        prev = set()
        for k in range(len(recs)):
            now = set(keys(k))
            toks = [f"{KEYNAME[b]}@0" for b in sorted(now - prev)] + \
                   [f"-{KEYNAME[b]}@0" for b in sorted(prev - now)]
            prev = now
            args = {"until": until_k(k + 1), "frames": 10, "read": reads}
            if toks:
                args["keys"] = toks
            f.write(json.dumps({"id": str(k), "session": session, "op": "run", "args": args}) + "\n")
    p = subprocess.run([GBCLI, "batch", "-F", req, "--rom", rom, "--session", session, "--json"],
                       cwd=work, capture_output=True, text=True)
    resp = [json.loads(ln) for ln in p.stdout.splitlines() if ln.startswith("{")]
    if len(resp) != len(recs) + 1 or not all(r.get("ok") for r in resp):
        bad = next((r for r in resp if not r.get("ok")), None)
        raise SystemExit(f"gbcli batch: {len(resp)} responses for {len(recs) + 1} requests; first failure {bad}\n{p.stderr}")
    covered = {path for path, *_ in fields}
    uncovered = sorted(set().union(*[set(r) for r in recs]) - covered)
    divergences, first = 0, None
    for k, (rec, r) in enumerate(zip(recs, resp[1:])):
        vals = [int(x["value"]) for x in r["result"]["reads"]]
        i = 0
        for path, ty, _, w in fields:
            got = decode(ty, vals[i:i + w])
            i += w
            want = rec.get(path, "<absent>")
            if got != want:
                divergences += 1
                if first is None:
                    first = (k + 1, path, want, got)
    print(f"{os.path.basename(rom)} vs {os.path.basename(trace)}, script {script}: "
          f"{len(recs)} ticks, {len(fields)} fields compared per tick, divergences {divergences}")
    if first:
        tick, path, want, got = first
        at = json.loads(open(trace).readlines()[tick - 1])["at"]
        print(f"first divergence: tick {tick}, {path}: interpreter {want}, rom {got}; interpreter at {at}")
    if uncovered:
        print(f"trace fields with no layout entry (not compared): {', '.join(uncovered)}")
    sys.exit(1 if divergences else 0)


if __name__ == "__main__":
    main()
