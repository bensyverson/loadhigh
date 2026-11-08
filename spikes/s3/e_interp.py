"""S3(e): the interpreter-side stand-in for 04 §7's `cut [fade N]` table.

Not the S2 interpreter: a minimal tick loop that runs one scene script as a
Python generator over the typed statements the test uses (`wait n`,
`cut fade N { body }`, `cut { body }`) and writes one record per tick,
(tick, fade level k, events), the same record the ROM's per-frame reads give
(wTicks, wFadeK, wEv in include/e_cut.inc). It knows nothing of frames, the
LCD or audio: those are the ROM's measurements (04 §11).

    python3 spikes/s3/e_interp.py 16 32 200   # N, W, ticks: print the trace
"""

import sys

EV_STMT, EV_ARMED, EV_RESUMED = 1, 2, 4
FIRST_WAIT = 40


def script(n, w):
    """wait 40; loop { cut fade n { body } (bare when n = 0); wait w }"""
    yield ("wait", FIRST_WAIT)
    while True:
        yield ("cut", n)
        yield ("wait", w)


def step_tick(e, n):
    """The first step j (0..3) whose tick T + 1 + floor(j n / 4) is <= T + e."""
    return max(j for j in range(4) if 1 + (j * n) // 4 <= e)


def run(n, w, ticks):
    """Returns (records, cuts): records[t] = (t, k, events); cuts = a list of
    {stmt, armed, resume} per cut, with the body between armed and armed + 1."""
    trail = script(n, w)
    req = next(trail)           # the script starts in tick 0
    started = 0
    cut = None                  # (T, n) while a cut is in progress
    records, cuts = [], []
    for t in range(ticks):
        ev, k = 0, 0
        resumed = False
        if cut is not None:
            T, cn = cut
            if cn > 0 and t - T <= cn:          # fade-out, armed at T + N
                k = step_tick(t - T, cn) + 1
                if t - T == cn:
                    ev |= EV_ARMED
                    cuts[-1]["armed"] = t
            elif cn > 0 and t - T < 2 * cn:     # fade-in
                k = 3 - step_tick(t - T - cn, cn)
            elif t - T == max(2 * cn, 1):       # resume at T + 2N (bare: T + 1)
                resumed = True
        elif req[0] == "wait" and t == started + req[1]:
            resumed = True
        if resumed:
            if cut is not None:
                ev |= EV_RESUMED
                cuts[-1]["resume"] = t
                cut = None
            req, started = next(trail), t
            if req[0] == "cut":                 # the statement is reached: tick T
                ev |= EV_STMT
                cut = (t, req[1])
                cuts.append({"stmt": t})
                if req[1] == 0:
                    ev |= EV_ARMED
                    cuts[-1]["armed"] = t
        records.append((t, k, ev))
    return records, cuts


if __name__ == "__main__":
    n, w, ticks = (int(x) for x in sys.argv[1:4])
    recs, cuts = run(n, w, ticks)
    for r in recs:
        if r[1] or r[2]:
            print(*r)
    for c in cuts:
        print(c)
