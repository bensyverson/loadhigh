"""The shifts in memory on one traced tick, as runs of `sla|sra|srl|rl|rr
[hl]` with `inc l|dec l` between, and what the shifts alone would cost on
registers (2 M a shift, no steps), before loading and storing the value
(project/2026-11-27-typed-backend-design.md ▸ Step 4.6 ▸ Leaves; leaf UUXfDd).

Usage:
  python3 -I scripts/shift_model.py TRACE.json

TRACE.json is `tick_shapes.py ROM … --json TRACE.json`. Prints each run's
count by (section, shifts, steps) and the totals."""
import json
import re
import sys
from collections import Counter

SH = re.compile(r'(sla|sra|srl|rl|rr) \[hl\]')


def runs(rows):
    """(Counter of (section, shifts, steps) runs, M in memory, M on registers)."""
    out = Counter()
    mem = reg = 0
    i, n = 0, len(rows)
    while i < n:
        if not SH.fullmatch(rows[i][0]):
            i += 1
            continue
        j = i
        shifts = steps = m = 0
        while j < n and (SH.fullmatch(rows[j][0]) or rows[j][0] in ('inc l', 'dec l')):
            if SH.fullmatch(rows[j][0]):
                shifts += 1
            else:
                steps += 1
            m += rows[j][2]
            j += 1
        # a step after the last shift is not part of the run
        if rows[j - 1][0] in ('inc l', 'dec l'):
            steps -= 1
            m -= rows[j - 1][2]
        out[(rows[i][1], shifts, steps)] += 1
        mem += m
        reg += 2 * shifts
        i = j
    return out, mem, reg


def main(path):
    out, mem, reg = runs(json.load(open(path)))
    for k, v in out.most_common(20):
        print(v, k)
    print('in memory', mem, 'M; on registers', reg, 'M; saving', mem - reg, 'M before loading and storing the value')


if __name__ == '__main__':
    main(sys.argv[1])
