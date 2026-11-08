#!/usr/bin/env python3
"""Spike S0: what an interpreter trace of spikes/s0/s0.ldh exercised.

  python3 -I spikes/s0/coverage.py TRACE.jsonl

From the trace's `wrote` log (statement lines of s0.ldh): paddle hits
(`on hit` entered: line 15 writes vx = 3), the hit trail's resumes after
`wait 8` (line 15 writes vx = 2), wall bounces (19), right-edge bounces (20),
misses (29), rand calls, ticks the paddle moved each way (8, 9), and tears. Each is printed as
[count, first record]: the record (trace.md: tick k's state is record k + 1)
whose state first shows it, so a calibration's expected first divergence can
be read off before the ROM runs.
"""

import json
import sys


def coverage(path):
    c, first = {}, {}

    def hit(name, rec):
        c[name] = c.get(name, 0) + 1
        first.setdefault(name, rec)
    prev_tear = 0
    for r in map(json.loads, open(path)):
        t = r["tick"]
        ball = next((a["fields"] for a in r["actors"] if a["kind"] == "Ball"), {})
        seen = set()
        for p, line in r.get("wrote", []):
            key = {"@L8": "paddle_up", "@L9": "paddle_down", "@L19": "wall_bounces", "@L20": "right_bounces",
                   "@L29": "misses"}.get(line)
            if line == "@L15":
                key = "hit_entries" if ball.get("vx") == 3 else "hit_resumes"
            if p == "rng.default":
                key = "rand_calls"
            if key and (key, line) not in seen:
                seen.add((key, line))
                hit(key, t)
        if r["display"]["tear"] != prev_tear:
            hit("tears", t)
        prev_tear = r["display"]["tear"]
    return c, first


def main():
    c, first = coverage(sys.argv[1])
    print(json.dumps({k: [c[k], first[k]] for k in sorted(c)}))


if __name__ == "__main__":
    main()
