#!/usr/bin/env python3
"""What a built game's ticks cost on the ROM, and how long a counted thing takes in frames.

Three views of one ROM built by `ldh build GAME --out DIR/NAME.gb` (its .sym, .map and
.layout.json beside it), all through gbcli, from boot, in a fresh session of their own:

  ticks   ROM [--frames N] [--from F] [--series] [--worst K]
                               each logic tick's cost in M-cycles over frames F (default 120)..N (default 420),
                               from gbcli's --frame-budget: a tick ends at the first frame in
                               which the CPU halts. Prints the count, mean, median, p90, worst, the
                               ticks over the 17,556 M frame, and a histogram in half frames;
                               --worst K names the K worst ticks' first frames, for `profile`.
  steps   ROM VAR [--count N]  frames and ticks between changes of the layout's VAR (for the music
                               app, `vars.clock.at`: a step), N changes after the first, from
                               when `vars.clock.playing` (or --start VAR) is 1.
  profile ROM TICKS [--frames N] [--from F]
                               gbcli's --profile over N frames (default 300) after F (default 120), each routine
                               attributed to the declaration its section came from (the .map's
                               FILE:LINE:WHAT names, as `ldh measure` does), in M-cycles per tick:
                               TICKS is the number of ticks the run made (the ticks word's delta).

The ticks word is the layout's `ticks`. Examples:
  python3 -I scripts/rom_ticks.py ticks /tmp/m/music.gb
  python3 -I scripts/rom_ticks.py steps /tmp/m/music.gb vars.clock.at
"""
import argparse
import collections
import json
import os
import re
import subprocess
import sys
import uuid

FRAME_M = 17556


def gbcli(rom, session, *args):
    """gbcli's JSON result for one call in `rom`'s folder; a boot run names the ROM file."""
    folder, name = os.path.split(os.path.abspath(rom))
    out = subprocess.run(
        ["gbcli", *args, "--dir", folder, "--session", session, "--json"],
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(out.splitlines()[0])["result"]


def boot(rom, session, *args):
    return gbcli(rom, session, "run", os.path.basename(rom), *args)


def address(rom, name):
    layout = json.load(open(os.path.splitext(rom)[0] + ".layout.json"))
    return int(layout[name]["address"].lstrip("$"), 16)


def tick_spans(frames, first):
    """Each whole tick from frame `first` on, as (M-cycles, its first frame, frames spanned).

    A tick ends in the first frame in which the CPU halts; an LCD-off frame adds nothing.
    """
    spans, acc, start = [], 0, None
    for f in frames[first:]:
        if start is None:
            start = f["frame"]
        if f["lcd_off"]:
            continue
        acc += f["active_t"]
        if f["idle_t"] > 0:
            spans.append((acc // 4, start, f["frame"] - start + 1))
            acc, start = 0, None
    return spans


def ticks(rom, frames, first=120, series=False, worst=0):
    session = "rt" + uuid.uuid4().hex[:8]
    r = boot(rom, session, "--frames", str(frames), "--frame-budget", "--read", "u16[0x%X]" % address(rom, "ticks"))
    spans = tick_spans(r["frame_budget"]["frames"], first)
    costs = [c for c, _, _ in spans]
    if series:
        print("in order:", " ".join(map(str, costs)))
    for c, at, n in sorted(spans, reverse=True)[:worst]:
        print("worst: %d M from frame %d, %d frames (profile it: profile ROM 1 --from %d --frames %d)" % (c, at, n, at, n))
    costs.sort()
    n = len(costs)
    print("ticks: %d in %d frames (%.3f frames a tick)" % (n, frames - first, (frames - first) / max(n, 1)))
    print("mean %d M, median %d M, p90 %d M, worst %d M" % (sum(costs) // n, costs[n // 2], costs[int(n * 0.9)], costs[-1]))
    print("over a frame (%d M): %d of %d" % (FRAME_M, sum(1 for c in costs if c > FRAME_M), n))
    hist = collections.Counter(min(9, int(c / FRAME_M * 2)) for c in costs)
    for k in sorted(hist):
        print("  %.1f-%.1f frames: %d" % (k / 2, (k + 1) / 2, hist[k]))


def steps(rom, var, count, start):
    session = "rs" + uuid.uuid4().hex[:8]
    at, tk = address(rom, var), address(rom, "ticks")
    go = address(rom, start)
    r = boot(rom, session, "--until", "[0x%X] == 1" % go, "--frames", "900", "--read", "[0x%X]" % at)
    cur = r["reads"][0]["value"]
    prev = None
    lens, tlens = [], []
    for _ in range(count + 1):
        r = gbcli(rom, session, "run", "--until", "[0x%X] != %d" % (at, cur), "--frames", "120",
                  "--read", "[0x%X]" % at, "--read", "u16[0x%X]" % tk)
        cur = r["reads"][0]["value"]
        now = (r["stop"]["time"]["frame"], r["reads"][1]["value"])
        if prev:
            lens.append(now[0] - prev[0])
            tlens.append(now[1] - prev[1])
        prev = now
    print("frames between changes:", " ".join(map(str, lens)))
    print("mean %.3f frames, min %d, max %d; %.3f ticks" % (sum(lens) / len(lens), min(lens), max(lens), sum(tlens) / len(tlens)))


def sections(map_text):
    out, bank = [], 0
    for line in map_text.splitlines():
        t = line.strip()
        m = re.match(r"(ROMX|ROM0) bank #(\d+):", t)
        if m:
            bank = int(m.group(2))
            continue
        m = re.match(r'SECTION: \$([0-9a-f]+)-\$([0-9a-f]+).*\["(.*)"\]', t)
        if m:
            out.append((bank, int(m.group(1), 16), int(m.group(2), 16), m.group(3)))
    return out


def profile(rom, tick_count, frames, first=120):
    session = "rp" + uuid.uuid4().hex[:8]
    boot(rom, session, "--frames", str(first))
    r = gbcli(rom, session, "run", "--frames", str(frames), "--profile", "--top", "90")
    secs = sections(open(os.path.splitext(rom)[0] + ".map").read())

    def where(bank, addr):
        bank = 0 if addr < 0x4000 else bank
        for b, lo, hi, name in secs:
            if b == bank and lo <= addr <= hi:
                return name
        return "?"

    print("%-20s %-44s %6s %9s %9s" % ("routine", "declaration", "calls", "own M/tk", "all M/tk"))
    for p in r["profile"]["routines"]:
        name = where(p["bank"], p["addr"]).rsplit("/", 1)[-1]
        print("%-20s %-44s %6d %9d %9d" % (p["name"], name[-44:], p["calls"],
                                           p["exclusive_t"] / 4 / tick_count, p["inclusive_t"] / 4 / tick_count))


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="verb", required=True)
    t = sub.add_parser("ticks")
    t.add_argument("rom")
    t.add_argument("--frames", type=int, default=420)
    t.add_argument("--from", dest="first", type=int, default=120, help="the first frame counted (default 120)")
    t.add_argument("--series", action="store_true", help="also print each tick's cost, in order")
    t.add_argument("--worst", type=int, default=0, help="also print the K worst ticks' first frames and spans")
    s = sub.add_parser("steps")
    s.add_argument("rom")
    s.add_argument("var")
    s.add_argument("--count", type=int, default=48)
    s.add_argument("--start", default="vars.clock.playing")
    p = sub.add_parser("profile")
    p.add_argument("rom")
    p.add_argument("ticks", type=int)
    p.add_argument("--frames", type=int, default=300)
    p.add_argument("--from", dest="first", type=int, default=120, help="the frame the profile starts at (default 120)")
    a = ap.parse_args()
    if a.verb == "ticks":
        ticks(a.rom, a.frames, a.first, a.series, a.worst)
    elif a.verb == "steps":
        steps(a.rom, a.var, a.count, a.start)
    else:
        profile(a.rom, a.ticks, a.frames, a.first)


if __name__ == "__main__":
    sys.exit(main())
