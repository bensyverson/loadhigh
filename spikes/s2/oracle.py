#!/usr/bin/env python3
"""Spike S2: compare an interpreter trace with a ROM, tick by tick (trace.md).

  python3 -I spikes/s2/oracle.py TRACE.jsonl ROM LAYOUT.json SCRIPT WORKDIR

TRACE is interp.py's output; ROM a built .gb with its .sym beside it; LAYOUT
maps each compared field path to {address, type} (address: a symbol, a number,
"$hex", optionally "+N"; type: u8 i8 u16 i16 u32 i32 fx px bool, or
"enum:A,B,C"), plus optional keys (trace.md ▸ Layout file):
  "$ready"    a gbcli expression that holds once the ROM is ready for tick 0
              (default: the tick counter reads 0)
  "$live"     {"actors.K[i]": kind-byte address}: the actor is live while the
              byte is nonzero with bit 7 clear; its fields are compared only
              then, and its liveness is compared every tick
  "$pools"    {pool: ["actors.K[i]", …]}: the pool's count, from "$live"
  "$at"       {owner: [trail addresses] | {scene: address, "*": address}}:
              each trail's resume point (hi, lo; hi 0 is null), printed as a
              .sym label beside a divergence (06 ▸ Trace: `at`), not compared
  "$excluded" {ROM path: reason}: printed, never compared
SCRIPT is the key script's name in programs.SCRIPTS; its programs.POKES, if
any, are written at the stop before their tick on the ROM, as interp.py
applies them before that tick's phase 1. One gbcli batch drives the whole run:
per tick, the pokes and key changes for that tick at frame offset 0, then
`run --until` the tick counter reaches k + 1, reading every byte at the stop.
Prints the first divergence (tick, field, both values, both sides' `at`), the
first tick and count of every diverging field, and a summary; exits 1 on any
divergence. GBCLI overrides the binary.
"""

import bisect
import json
import os
import re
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
OWNER = re.compile(r"(actors\.\w+\[\d+\])\.")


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
    for m, cells in rec.get("maps", {}).items():    # the platformer's changeable cells (an addition)
        for k, v in cells.items():
            out[f"maps.{m}.{k}"] = v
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
    if name in syms:
        base = syms[name]
    elif name.startswith("$"):
        base = int(name[1:], 16)
    else:
        base = int(name, 0)
    return base + (int(off, 0) if off else 0)


def decode(ty, raw):
    if ty.startswith("enum:"):
        return ty[5:].split(",")[raw[0]]
    return int.from_bytes(bytes(raw), "little", signed=ty in SIGNED)


def encode(ty, w, v):
    return (v & ((1 << 8 * w) - 1)).to_bytes(w, "little").hex()


class Labels:
    """ROM addresses as the nearest .sym code label at or below them."""

    def __init__(self, syms):
        pairs = sorted((a, n) for n, a in syms.items() if a < 0x8000)
        self.addrs, self.names = [a for a, _ in pairs], [n for _, n in pairs]

    def __call__(self, hi, lo):
        if hi == 0:
            return None
        a = hi << 8 | lo
        i = bisect.bisect_right(self.addrs, a) - 1
        off = a - self.addrs[i]
        return self.names[i] + (f"+{off}" if off else "")


def main():
    trace, rom, layout_path, script, work = sys.argv[1:6]
    with open(layout_path) as f:
        layout = json.load(f)
    ready = layout.pop("$ready", None)
    live_spec = layout.pop("$live", {})
    pools_spec = layout.pop("$pools", {})
    at_spec = layout.pop("$at", {})
    excluded = layout.pop("$excluded", {})
    with open(trace) as f:
        raw_recs = [json.loads(ln) for ln in f]
    recs = [flatten(r) for r in raw_recs]
    syms = symbols(rom)
    labels = Labels(syms)
    fields = []
    for path, spec in layout.items():
        ty = spec["type"]
        w = 1 if ty.startswith("enum:") else WIDTH[ty]
        fields.append((path, ty, address(spec["address"], syms), w))
    width = {path: (ty, a, w) for path, ty, a, w in fields}
    live = [(owner, address(a, syms)) for owner, a in live_spec.items()]
    at_reads = []                            # (owner, scene or None, address)
    for owner, spec in at_spec.items():
        if isinstance(spec, dict):
            at_reads += [(owner, sc, address(a, syms)) for sc, a in spec.items()]
        else:
            at_reads += [(owner, None, address(a, syms)) for a in spec]
    tick_ty, tick_addr, _ = width["ticks"]
    if tick_ty == "u16":
        if len(recs) >= 1 << 16:
            raise SystemExit("a u16 tick counter wraps before this trace ends")
        until_k = lambda k: f"u16[{tick_addr}] == {k}"
    else:
        until_k = lambda k: f"u16[{tick_addr}] == {k & 0xFFFF} && u16[{tick_addr + 2}] == {k >> 16}"
    session = "s2-oracle-" + re.sub(r"[^a-z0-9-]", "-", (os.path.basename(rom)[:-3] + "-" + script).lower())
    subprocess.run([GBCLI, "sessions", "rm", session], cwd=work, capture_output=True)
    keys = programs.SCRIPTS[script]
    pokes = programs.POKES.get(script, {})
    reads = [f"[{a + i}]" for _, _, a, w in fields for i in range(w)]
    reads += [f"[{a}]" for _, a in live]
    reads += [f"[{a + i}]" for _, _, a in at_reads for i in range(2)]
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
            if k in pokes:
                args["writes"] = [{"kind": "poke", "target": f"${width[p][1]:04X}",
                                   "bytes": encode(width[p][0], width[p][2], v)} for p, v in pokes[k]]
            f.write(json.dumps({"id": str(k), "session": session, "op": "run", "args": args}) + "\n")
    p = subprocess.run([GBCLI, "batch", "-F", req, "--rom", rom, "--session", session, "--json"],
                       cwd=work, capture_output=True, text=True)
    resp = [json.loads(ln) for ln in p.stdout.splitlines() if ln.startswith("{")]
    if len(resp) != len(recs) + 1 or not all(r.get("ok") for r in resp):
        bad = next((r for r in resp if not r.get("ok")), None)
        raise SystemExit(f"gbcli batch: {len(resp)} responses for {len(recs) + 1} requests; first failure {bad}\n{p.stderr}")
    covered = {path for path, *_ in fields} | {f"pools.{n}" for n in pools_spec}
    divergences, first, per_path, rom_at_first = 0, None, {}, None

    def diverge(k, path, want, got, rom_at):
        nonlocal divergences, first, rom_at_first
        divergences += 1
        per_path.setdefault(path, [k + 1, want, got, 0])[3] += 1
        if first is None:
            first, rom_at_first = (k + 1, path, want, got), rom_at

    for k, (rec, r) in enumerate(zip(recs, resp[1:])):
        vals = [int(x["value"]) for x in r["result"]["reads"]]
        got, i = {}, 0
        for path, ty, _, w in fields:
            got[path] = decode(ty, vals[i:i + w])
            i += w
        rom_live = {}
        for owner, _ in live:
            rom_live[owner] = vals[i] != 0 and not vals[i] & 0x80
            i += 1
        rom_at = {}
        for owner, sc, _ in at_reads:
            if sc is None or sc == got.get("scene") or (sc == "*" and owner not in rom_at):
                rom_at.setdefault(owner, []).append(labels(vals[i], vals[i + 1]))
            i += 2
        interp_live = {OWNER.match(p).group(1) for p in rec if OWNER.match(p)}
        for owner, _ in live:
            if rom_live[owner] != (owner in interp_live):
                diverge(k, owner + ".live", int(owner in interp_live), int(rom_live[owner]), rom_at)
        for path, _, _, _ in fields:
            m = OWNER.match(path)
            if m and m.group(1) in rom_live and not (rom_live[m.group(1)] and m.group(1) in interp_live):
                continue                     # not live on both sides: the .live divergence says so
            want = rec.get(path, "<absent>")
            if got[path] != want:
                diverge(k, path, want, got[path], rom_at)
        for name, owners in pools_spec.items():
            n = sum(rom_live[o] for o in owners)
            if rec.get(f"pools.{name}", "<absent>") != n:
                diverge(k, f"pools.{name}", rec.get(f"pools.{name}", "<absent>"), n, rom_at)
    uncovered = sorted(set().union(*[set(r) for r in recs]) - covered)
    print(f"{os.path.basename(rom)} vs {os.path.basename(trace)}, script {script}: "
          f"{len(recs)} ticks, {len(fields)} fields + {len(live)} liveness tests + {len(pools_spec)} pool counts "
          f"per tick, {sum(len(v) for v in pokes.values())} pokes, divergences {divergences}")
    if first:
        tick, path, want, got = first
        print(f"first divergence: tick {tick}, {path}: interpreter {want}, rom {got}")
        print(f"  interpreter at {raw_recs[tick - 1]['at']}")
        print(f"  rom at {rom_at_first}")
        for path, (t, w, g, n) in sorted(per_path.items(), key=lambda kv: kv[1][0]):
            print(f"  {path}: first at tick {t} (interpreter {w}, rom {g}), {n} ticks")
    if uncovered:
        print(f"trace fields with no layout entry (not compared): {', '.join(uncovered)}")
    if excluded:
        print(f"rom paths excluded: {', '.join(sorted(excluded))}")
    sys.exit(1 if divergences else 0)


if __name__ == "__main__":
    main()
