#!/usr/bin/env python3
"""Spike S0: compare an interpreter trace with a ROM at every tick boundary,
then localize the first divergence to a statement on each side.

  python3 -I spikes/s0/compare.py TRACE.jsonl ROM LAYOUT.json SCRIPT WORKDIR

S2's oracle (spikes/s2/oracle.py) with S0's additions, reusing its decoding,
symbol and label code. One `gbcli serve` session per run, driven as trace.md's
boundary protocol: `run {until: $ready}`, then per tick k the key changes (and
pokes) for tick k at the stop and `run --until wTicks == k + 1`, reading every
layout byte. What S0 adds:

- `display` (06 ▸ Trace, Revision 3): read after the drain that applies the
  tick's frame. S3's layer applies tick k's frame in the VBlank after the stop
  at wTicks == k + 1, so record k + 1's `display` is read at the next stop,
  and the run takes one tick more than the trace. `how`: exact; bit3 (the
  shown buffer is hMapSelect's bit 3); empty (the S3 layer counts records left,
  the design charged bytes, so only emptiness is comparable).
- `measured`: lag frames, from wVBlanks against wTicks (a tick that took more
  than one frame), and tear_unallowed, which fails the run; neither compared.
- `at` from the trail records, as the nearest .sym label, which main.asm
  names by source line (`.L<n>`), so the ROM's statement is a line of s0.ldh.
- localization: at the first divergence (record T, field F of owner O) a
  second session replays ticks 0..T-2, sets a write watch on every byte of O's
  compared fields, and runs tick T-1 stop by stop, taking each write's
  writer_pc through the .sym to a statement. The interpreter's trace lists the
  same tick's writes (`wrote`). Both sequences are printed for O, with the
  first place they differ, and each side's last writer of F.

Exits 1 on any divergence or tear_unallowed. GBCLI overrides the binary.
"""

import json
import os
import re
import subprocess
import sys
import time

sys.dont_write_bytecode = True       # -I ignores PYTHONDONTWRITEBYTECODE; keep spikes/ free of __pycache__
HERE = os.path.dirname(os.path.abspath(__file__))
S2 = os.path.join(os.path.dirname(HERE), "s2")
sys.path.insert(0, S2)
import oracle  # noqa: E402
import programs  # noqa: E402

GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/release/gbcli")
LINE = re.compile(r"\.[Lw](\d+)")       # main.asm's statement labels: .L<line>, .w<line> (a resume)


class Gb:
    """One gbcli serve process; each call is one request line and its response."""

    def __init__(self, session, rom, work):
        subprocess.run([GBCLI, "sessions", "rm", session], cwd=work, capture_output=True)
        self.p = subprocess.Popen([GBCLI, "serve", "--session", session, "--rom", rom], cwd=work,
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.n = 0

    def __call__(self, op, **args):
        self.n += 1
        self.p.stdin.write(json.dumps({"id": str(self.n), "op": op, "args": args}) + "\n")
        self.p.stdin.flush()
        r = json.loads(self.p.stdout.readline())
        if not r.get("ok"):
            raise SystemExit(f"gbcli {op} {args}: {r.get('error')}")
        return r["result"]

    def close(self):
        self.p.stdin.close()
        self.p.wait()


def statement(labels, pc):
    """A ROM address as its .sym label and, when main.asm named it, its s0.ldh line."""
    name = labels(pc >> 8, pc & 0xFF)
    base = name.split("+")[0]
    m = LINE.search(base)
    return (f"@L{m.group(1)}" if m else None), name


class Run:
    def __init__(self, layout_path, rom, script, nrecs):
        with open(layout_path) as f:
            lay = json.load(f)
        self.ready = lay.pop("$ready")
        live = lay.pop("$live", {})
        at = lay.pop("$at", {})
        disp = lay.pop("$display", {})
        meas = lay.pop("$measured", {})
        self.excluded = lay.pop("$excluded", {})
        lay = {k: v for k, v in lay.items() if not k.startswith("_")}
        self.syms = oracle.symbols(rom)
        self.labels = oracle.Labels(self.syms)
        a = lambda s: oracle.address(s, self.syms)       # noqa: E731
        self.fields = []
        for path, spec in lay.items():
            ty = spec["type"]
            self.fields.append((path, ty, a(spec["address"]), 1 if ty.startswith("enum:") else oracle.WIDTH[ty]))
        self.live = [(o, a(x)) for o, x in live.items()]
        self.at = [(o, t, a(x)) for o, trails in at.items() for t, x in trails.items()]
        self.disp = [(p, s["type"], a(s["address"]), oracle.WIDTH[s["type"]], s["how"]) for p, s in disp.items()]
        self.meas = {n: a(x) for n, x in meas.items()}
        self.reads = [f"[{x + i}]" for _, _, x, w in self.fields for i in range(w)]
        self.reads += [f"[{x}]" for _, x in self.live]
        self.reads += [f"[{x + i}]" for _, _, x in self.at for i in range(2)]
        self.reads += [f"[{x + i}]" for _, _, x, w, _ in self.disp for i in range(w)]
        self.reads += [f"u16[{x}]" for x in self.meas.values()]
        tick_addr = next(x for p, _, x, _ in self.fields if p == "ticks")
        self.until = lambda k: f"u16[{tick_addr}] == {k}"      # noqa: E731
        self.keys, self.pokes = programs.SCRIPTS[script], programs.POKES.get(script, {})
        self.width = {p: (ty, x, w) for p, ty, x, w in self.fields}
        self.nrecs = nrecs

    def tick_args(self, k, prev, reads=True):
        now = set(self.keys(k))
        toks = [f"{oracle.KEYNAME[b]}@0" for b in sorted(now - prev)] + \
               [f"-{oracle.KEYNAME[b]}@0" for b in sorted(prev - now)]
        args = {"until": self.until(k + 1), "frames": 10}
        if reads:
            args["read"] = self.reads
        if toks:
            args["keys"] = toks
        if k in self.pokes:
            args["writes"] = [{"kind": "poke", "target": f"${self.width[p][1]:04X}",
                               "bytes": oracle.encode(self.width[p][0], self.width[p][2], v)} for p, v in self.pokes[k]]
        return args, now

    def decode(self, vals):
        out, i = {}, 0
        for path, ty, _, w in self.fields:
            out[path] = oracle.decode(ty, vals[i:i + w])
            i += w
        live = {}
        for o, _ in self.live:
            live[o] = vals[i] != 0 and not vals[i] & 0x80
            i += 1
        at = {}
        for o, t, _ in self.at:
            hi, lo = vals[i], vals[i + 1]
            at.setdefault(o, {})[t] = None if hi == 0 else statement(self.labels, hi << 8 | lo)
            i += 2
        disp = {}
        for p, ty, _, w, how in self.disp:
            v = oracle.decode(ty, vals[i:i + w])
            disp[p] = {"exact": v, "bit3": v >> 3 & 1, "empty": int(v == 0)}[how]
            i += w
        meas = {n: vals[i + j] for j, n in enumerate(self.meas)}
        return out, live, at, disp, meas


def interp_display(rec, how):
    d = rec["display"]
    flat = {"tear": d["tear"], "shown": d["shown"], "backlog.visible": d["backlog"]["visible"],
            "backlog.double": d["backlog"]["double"], "pending": d["pending"]}
    return {p: int(flat[p] == 0) if h == "empty" else flat[p] for p, h in how.items()}


def localize(run, rom, work, session, T, path, rec):
    """Replay to the stop before tick T-1, watch the owner's bytes, run tick T-1."""
    t0 = time.monotonic()
    m = oracle.OWNER.match(path)
    prefix = m.group(1) + "." if m else path
    watched = [(p, x, w) for p, _, x, w in run.fields if p.startswith(prefix) or p == path]
    byte_path = {x + i: p for p, x, w in watched for i in range(w)}
    gb = Gb(session, rom, work)
    gb("run", until=run.ready, frames=600)
    prev = set()
    for k in range(T - 1):
        args, prev = run.tick_args(k, prev, reads=False)
        gb("run", **args)
    for x in byte_path:
        gb("watch", access="write", at=f"${x:04X}")
    args, _ = run.tick_args(T - 1, prev, reads=False)
    rom_seq, stops = [], 0
    while True:
        stop = gb("run", **args)["stop"]
        stops += 1
        if stop["reason"] != "watchpoint":
            break
        line, label = statement(run.labels, stop["writer_pc"])
        p = byte_path[stop["addr"]]
        if not rom_seq or rom_seq[-1][:2] != [p, line]:
            rom_seq.append([p, line, label])
        args = {"until": run.until(T), "frames": 2}
    gb.close()
    interp_seq = [[p, ln] for p, ln in rec.get("wrote", []) if p.startswith(prefix) or p == path]
    interp_seq = [s for i, s in enumerate(interp_seq) if i == 0 or s != interp_seq[i - 1]]
    secs = time.monotonic() - t0
    return interp_seq, rom_seq, stops, secs, len(byte_path)


def main():
    trace, rom, layout_path, script, work = sys.argv[1:6]
    work = os.path.abspath(work)
    with open(trace) as f:
        raw = [json.loads(ln) for ln in f]
    recs = [oracle.flatten(r) for r in raw]
    run = Run(layout_path, rom, script, len(recs))
    how = {p: h for p, _, _, _, h in run.disp}
    session = "s0-" + re.sub(r"[^a-z0-9-]", "-", (os.path.basename(rom)[:-3] + "-" + script).lower())
    t0 = time.monotonic()
    gb = Gb(session, rom, work)
    gb("run", until=run.ready, frames=600)
    prev, got = set(), []
    for k in range(len(recs) + 1):                 # one more: the last record's display
        args, prev = run.tick_args(k, prev)
        got.append(run.decode([int(x["value"]) for x in gb("run", **args)["reads"]]))
    gb.close()
    run_secs = time.monotonic() - t0
    divergences, first, per_path = 0, None, {}

    def diverge(i, path, want, have):
        nonlocal divergences, first
        divergences += 1
        per_path.setdefault(path, [i + 1, want, have, 0])[3] += 1
        if first is None:
            first = (i + 1, path, want, have)

    for i, rec in enumerate(recs):
        vals, live, _, _, _ = got[i]
        disp = got[i + 1][3]
        ilive = {oracle.OWNER.match(p).group(1) for p in rec if oracle.OWNER.match(p)}
        for o, _ in run.live:
            if live[o] != (o in ilive):
                diverge(i, o + ".live", int(o in ilive), int(live[o]))
        for path, _, _, _ in run.fields:
            m = oracle.OWNER.match(path)
            if m and not (live.get(m.group(1)) and m.group(1) in ilive):
                continue
            want = rec.get(path, "<absent>")
            if vals[path] != want:
                diverge(i, path, want, vals[path])
        idisp = interp_display(raw[i], how)
        for p in how:
            if idisp[p] != disp[p]:
                diverge(i, "display." + p + (".empty" if how[p] == "empty" else ""), idisp[p], disp[p])
    vb = [g[4]["vblanks"] - g[0]["ticks"] for g in got]
    lag_ticks = sum(1 for a, b in zip(vb, vb[1:]) if b != a)
    tear_unallowed = max(g[4]["tear_unallowed"] for g in got)
    covered = {p for p, *_ in run.fields} | {"display." + p for p in how}
    uncovered = sorted(set().union(*[set(r) for r in recs]) - covered)
    print(f"{os.path.basename(rom)} vs {os.path.basename(trace)}, script {script}: {len(recs)} ticks, "
          f"{len(run.fields)} fields + {len(run.live)} liveness tests + {len(how)} display fields per tick, "
          f"divergences {divergences}")
    print(f"  measured: lag frames {sum(b - a for a, b in zip(vb, vb[1:]))} ({lag_ticks} ticks took more than one "
          f"frame), tear_unallowed {tear_unallowed}; {len(recs) + 1} boundaries in {run_secs:.1f} s")
    if first:
        T, path, want, have = first
        print(f"first divergence: record {T} (tick {T - 1}), {path}: interpreter {want}, rom {have}")
        print(f"  interpreter at {raw[T - 1]['at']}")
        print(f"  rom at {got[T - 1][2]}")
        for p, (t, w, g, n) in sorted(per_path.items(), key=lambda kv: kv[1][0]):
            print(f"  {p}: first at record {t} (interpreter {w}, rom {g}), {n} ticks")
        iseq, rseq, stops, secs, nw = localize(run, rom, work, session + "-loc", T, path, raw[T - 1])
        print(f"localized in {secs:.2f} s: {T - 1} ticks replayed, {nw} bytes watched, {stops} stops in tick {T - 1}")
        print(f"  interpreter's writes in tick {T - 1}: {[f'{p} {ln}' for p, ln in iseq]}")
        print(f"  rom's writes in tick {T - 1}:         {[f'{p} {ln} ({lab})' for p, ln, lab in rseq]}")
        j = next((j for j, (a, b) in enumerate(zip(iseq, rseq)) if a[:2] != b[:2]), None)
        if j is None and len(iseq) != len(rseq):
            j = min(len(iseq), len(rseq))
        print(f"  write sequences first differ at index {j}" if j is not None else "  write sequences agree")
        iw = next((ln for p, ln in reversed(iseq) if p == path), None)
        rw = next(((ln, lab) for p, ln, lab in reversed(rseq) if p == path), None)
        print(f"  statement that last wrote {path}: interpreter {iw}, rom {rw}")
    print(f"  not compared (no layout entry): {', '.join(uncovered) or 'none'}")
    print(f"  excluded: {', '.join(sorted(run.excluded))}")
    sys.exit(1 if divergences or tear_unallowed else 0)


if __name__ == "__main__":
    main()
