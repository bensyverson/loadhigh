#!/usr/bin/env python3
"""A model of `sprites cycle` (04 §7 ▸ Sprites; rulings ▸ Thirty-first round 2).

It builds the object table tick by tick under the order rule (`Cycle.order`),
applies the Game Boy's limits, and reports how long any actor goes undrawn
against the ideal and against the rule's proven bound. The design's figures
quote this script; the runtime's build must reproduce `Cycle.order`.

    python3 -B -I scripts/sprite_cycle_sim.py          # the report
    python3 -B -I scripts/sprite_cycle_sim.py --json   # the same, as JSON
    python3 -B -I scripts/sprite_cycle_sim.py --fixture > crates/ldh-interp/tests/it/sprite_cycle/sequences.json

Hardware (Pan Docs ▸ Object Attribute Memory, read 2026-11-09): the table holds
40 objects; on each line the PPU scans the table in order and selects the first
10 objects whose Y covers the line, whatever their X (an object off the side
still uses the line's room). Objects here are 8x16.

Terms. An *actor* shows as k objects (cols x rows). *Kept* actors go first every
tick. The rest are *cycled*: each has an *ordinal*, its slot's place in the
scene's walk (kinds in declaration order, slots in index order), live or not.

The rule ("sweep and reverse"). State: anchor `a`, cut `c`, flag `back`, and
`dist`, the ordinals the sweep has advanced; four bytes. D = step_for(Q), the
largest step <= 8 coprime to Q, fixed at compile time. Each tick:
  1. Walk the ordinals forward from c, placing each live actor whole while it
     fits the room left by the kept actors; stop at the first that does not fit
     (v = ordinals passed before it), or after all Q (v = Q).
  2. Write the placed actors after the kept ones: in walk order, or in reverse
     order if `back` (write them downward from the table's top instead).
  3. Forward tick: c += D, dist += D, back = 1.
     Backward tick: dist += v; if dist >= Q the sweep is over: a += D, c = a,
     dist = 0; else c += v.  back = 0.
Under the table every pair is one sweep: forward from a, backward from a + D,
then forward from a + D, so the only change of start is the forward-to-backward
step of D, which every line with n + K + h <= 2r + 1 tolerates (see
`h6_condition`). Over the table the backward tick's stop rotates the walk on, and
every sweep restarts at the anchor, so the actor there is first in the table.
"""

import argparse
import json
import random
from dataclasses import dataclass
from math import gcd

TABLE = 40          # objects the table holds (the dmg profile's OAM)
PER_LINE = 10       # objects the hardware shows on one line
OBJ_W, OBJ_H = 8, 16
SCREEN_W, SCREEN_H = 160, 144
D_MAX = 8           # largest step that keeps H6 (12 + 8 + 1 <= 2*10 + 1)
SEARCH_CEILING = 49  # worst run over sprite_cycle_search.py's 1088 scenarios (search, not proof)


@dataclass(eq=False)
class Actor:
    ordinal: int            # place in the cycled walk; negative for kept actors
    x: int
    y: int
    cols: int = 1
    rows: int = 1
    kept: bool = False

    @property
    def objects(self):
        return self.cols * self.rows

    def lines(self):
        """(first, end) of each object row's visible lines."""
        for r in range(self.rows):
            y = self.y + OBJ_H * r
            lo, hi = max(y, 0), min(y + OBJ_H, SCREEN_H)
            if lo < hi:
                yield lo, hi


def step_for(q):
    """D: the largest step <= D_MAX coprime to Q, so the anchor visits every ordinal."""
    return next(d for d in range(D_MAX, 0, -1) if gcd(d, q) == 1)


class Cycle:
    """The scene's cycle state and the rule both executors share."""

    def __init__(self, ordinals):
        self.q = ordinals
        self.d = step_for(ordinals) if ordinals else 1
        self.a = self.c = self.dist = 0
        self.back = False

    def state(self):
        return (self.a, self.c, int(self.back), self.dist)

    def order(self, actors):
        """The actors placed this tick, in table order. Advances the state."""
        kept = [a for a in actors if a.kept]
        room = TABLE - sum(a.objects for a in kept)
        if room < 0 or self.q == 0:     # the checker refuses a keep over the table
            return kept[:0] if room < 0 else kept
        by_ordinal = {a.ordinal: a for a in actors if not a.kept}
        placed, left, v = [], room, self.q
        for i in range(self.q):
            a = by_ordinal.get((self.c + i) % self.q)
            if a is None or a.objects > room:   # dead slot, or never fits (checker's job)
                continue
            if a.objects > left:
                v = i
                break
            placed.append(a)
            left -= a.objects
        if not self.back:
            self.c, self.dist, self.back = (self.c + self.d) % self.q, self.dist + self.d, True
            return kept + placed
        self.dist += v
        if self.dist >= self.q:
            self.a = (self.a + self.d) % self.q
            self.c, self.dist = self.a, 0
        else:
            self.c = (self.c + v) % self.q
        self.back = False
        return kept + placed[::-1]


def drawn(placed):
    """The actors of `placed` shown whole: each line shows its first 10 objects."""
    per_line = [0] * SCREEN_H
    whole = []
    for a in placed:
        ok = True
        for lo, hi in a.lines():
            for ly in range(lo, hi):
                per_line[ly] += a.cols
                if per_line[ly] > PER_LINE:
                    ok = False
        if ok:
            whole.append(a)
    return whole


# ---- measuring --------------------------------------------------------------

def ideal_run(actors):
    """The best possible longest undrawn run: ceil(busiest line / its room) and
    ceil(cycled objects / table room), less one."""
    kept_line, cyc_line = [0] * SCREEN_H, [0] * SCREEN_H
    for a in actors:
        for lo, hi in a.lines():
            for ly in range(lo, hi):
                (kept_line if a.kept else cyc_line)[ly] += a.cols
    lines = max((-(-c // (PER_LINE - k)) for c, k in zip(cyc_line, kept_line) if c), default=1)
    room = TABLE - sum(a.objects for a in actors if a.kept)
    table = -(-sum(a.objects for a in actors if not a.kept) // room)
    return max(lines, table, 1) - 1


def bound(q, room, kmax):
    """The proven longest undrawn run. A sweep is at most P = ceil(Q / (D + v))
    pairs, v = the fewest ordinals a backward walk passes (it stops only after
    placing room - kmax + 1 objects, or passes all Q). The anchor steps D per
    sweep and gcd(D, Q) = 1, so it lands on any ordinal within Q sweeps, and the
    actor there is first in the table: undrawn at most 2PQ - 1 ticks."""
    d = step_for(q)
    v = min(q, max(1, -(-(room - kmax + 1) // kmax)))
    return 2 * -(-q // (d + v)) * q - 1


def run(at, q, ticks, cyc=None):
    """Run `ticks` ticks; return worst run, mean run, and runs per ordinal.
    A run is a stretch of ticks an actor is visible and not drawn whole; an
    actor that leaves the screen starts afresh."""
    cyc = cyc or Cycle(q)
    cur, worst, runs = {}, {}, []
    for t in range(ticks):
        actors = at(t)
        shown = {id(a) for a in drawn(cyc.order(actors))}
        now = {}
        for a in actors:
            if a.kept:
                continue
            r = 0 if id(a) in shown else cur.get(a.ordinal, 0) + 1
            if r == 0 and cur.get(a.ordinal, 0):
                runs.append(cur[a.ordinal])
            now[a.ordinal] = r
            worst[a.ordinal] = max(worst.get(a.ordinal, 0), r)
        cur = now
    return {"worst": max(worst.values(), default=0),
            "mean": round(sum(runs) / len(runs), 2) if runs else 0.0, "per": worst}


def run_static(at, q, limit=200000):
    """A static scene, run until the rule's state repeats and then two periods
    more, so the worst run holds forever. worst is None if an actor starves."""
    cyc, seen, actors = Cycle(q), {}, at(0)
    for t in range(limit):
        if cyc.state() in seen:
            break
        seen[cyc.state()] = t
        cyc.order(actors)
    first, period = seen[cyc.state()], t - seen[cyc.state()]
    res = run(at, q, 2 * first + 3 * period)
    res.update(periodic=True, period=period)
    if res["worst"] >= period + first:  # undrawn for a whole period: never drawn
        res["worst"] = None
    return res


def trace(at, q, ticks):
    """Table order and state per tick, as ordinals: what the oracle compares."""
    cyc, out = Cycle(q), []
    for t in range(ticks):
        out.append((tuple(a.ordinal for a in cyc.order(at(t))), cyc.state()))
    return out


def fixture(ticks=48):
    """`Cycle.order`'s sequences, frozen for the interpreter's test
    (crates/ldh-interp/tests/it/sprite_cycle/sequences.json): per scenario
    its Q and D, and per tick the kept actors' objects, each visible cycled
    actor as [ordinal, objects] (null when the same as the tick before), the ordinals placed in table order (null
    for the empty table a keep over the table gives) and the state after."""
    scenarios = [(name, sc) for name, sc, _ in family()
                 if name in FIXTURE_SCENARIOS]
    big = [Actor(-1, 0, 8, cols=6, rows=6, kept=True), Actor(0, 0, 60, cols=4, rows=2)]
    big += [Actor(i, 8 * i, 60) for i in range(1, 7)]
    scenarios.append(("an actor larger than the kept kinds leave", ((lambda t: big), 7)))
    over = [Actor(-1, 0, 8, cols=8, rows=6, kept=True)] + [Actor(i, 8 * i, 60) for i in range(3)]
    scenarios.append(("a keep over the table", ((lambda t: over), 3)))
    out = []
    for name, (at, q) in scenarios:
        cyc, rows, last = Cycle(q), [], None
        for t in range(ticks):
            actors = at(t)
            kept = sum(a.objects for a in actors if a.kept)
            cycled = sorted([a.ordinal, a.objects] for a in actors if not a.kept)
            placed = cyc.order(actors)
            rows.append({
                "kept": kept,
                "actors": None if cycled == last else cycled,
                "placed": None if kept > TABLE else [a.ordinal for a in placed if not a.kept],
                "state": list(cyc.state()),
            })
            last = cycled
        out.append({"name": name, "q": q, "d": cyc.d, "ticks": rows})
    return {"_generated_by": "python3 -B -I scripts/sprite_cycle_sim.py --fixture",
            "table": TABLE, "scenarios": out}


# The family's scenarios the fixture freezes: under and over the table, kept
# actors on and off the line, wide and tall actors, and actors that come and go.
FIXTURE_SCENARIOS = (
    "H6: 12 on a line, ship kept",
    "H6 with ordinals 3 apart",
    "paper shmup's fullest tick (darts on the bullets' line)",
    "20 on one line",
    "40 on one line",
    "over: 80 on 2 lines, ship on one",
    "over: 120 on 6 lines",
    "mixed 1/2/8-object, seed 0",
    "mixed 1/2/8-object, seed 3",
    "churn, seed 0",
    "heaven: 100 drifting, seed 1",
)


def h6_condition(actors, d):
    """True if every line L holds n + K + h <= 2r + 1: n its cycled objects, K the
    most of them any d consecutive ordinals hold, h its widest actor, r its room.
    Under the table, a line meeting this draws every actor in one of every two
    consecutive ticks (with no actor joining it between them)."""
    q = 1 + max(a.ordinal for a in actors)
    for ly in range(SCREEN_H):
        on = [a for a in actors if any(lo <= ly < hi for lo, hi in a.lines())]
        r = PER_LINE - sum(a.cols for a in on if a.kept)
        cyc = {a.ordinal: a.cols for a in on if not a.kept}
        if not cyc:
            continue
        n, h = sum(cyc.values()), max(cyc.values())
        k = max(sum(cyc.get((s + i) % q, 0) for i in range(d)) for s in range(q))
        if n + k + h > 2 * r + 1:
            return False
    return True


def check_h6_condition(trials, seed):
    """Random under-table scenes: wherever h6_condition holds, the run must show
    worst <= 1. Returns how many scenes met it, any violations, and how many
    scenes that failed it did miss two ticks running (the condition is not idle)."""
    rng, covered, bad, missed_outside = random.Random(seed), 0, [], 0
    for trial in range(trials):
        n, acts = rng.randrange(8, 36), []
        for i in range(n):
            w = rng.choice((1, 1, 1, 2))
            acts.append(Actor(i, rng.randrange(152), rng.choice((40, 48, 64, 72)), cols=w))
        acts.append(Actor(-1, 72, rng.choice((40, 120)), cols=2, kept=True))
        if sum(a.objects for a in acts) > TABLE:
            continue
        met = h6_condition(acts, step_for(n))
        res = run_static(lambda t, acts=acts: acts, n)
        two = res["worst"] is None or res["worst"] > 1
        covered += met
        missed_outside += two and not met
        if met and two:
            bad.append(trial)
    return {"covered": covered, "violations": bad, "missed_outside": missed_outside}


# ---- scenarios: (at(tick) -> visible actors, Q) ------------------------------

def ship(y=120):
    return Actor(-1, 72, y, cols=2, kept=True)


def scenario_h6(spread=1):
    """Spec H6: 12 bullets on one line, a kept ship elsewhere (ordinals spread apart)."""
    acts = [Actor(i * spread, 12 * i, 64) for i in range(12)] + [ship()]
    return (lambda t: acts), 12 * spread


def scenario_line(n, kept_on_line=False):
    """n one-object actors on one line; optionally the kept ship on it too."""
    acts = [Actor(i, (152 * i) // n, 64) for i in range(n)] + ([ship(64)] if kept_on_line else [])
    return (lambda t: acts), n


def scenario_stage(darts_y=60):
    """The paper shmup at its fullest: 4 shots, 12 bullets on a line, 5 darts,
    2 turrets. At darts_y=60 the darts share the bullets' lines."""
    acts = ([ship()] + [Actor(i, 40 + 20 * i, 100) for i in range(4)]
            + [Actor(4 + i, 12 * i, 64) for i in range(12)]
            + [Actor(16 + i, 16 + 28 * i, darts_y, cols=2) for i in range(5)]
            + [Actor(21 + i, 40 + 80 * i, 8, cols=2) for i in range(2)])
    return (lambda t: acts), 23


def scenario_over(total, lines, kept=False):
    """total one-object actors over `lines` lines, ordinals dealt line by line in
    turn; with kept, the ship sits on the first line."""
    per = -(-total // lines)
    acts = [Actor(i, (i // lines) * 152 // per, 8 + 20 * (i % lines)) for i in range(total)]
    return (lambda t: acts + ([ship(8)] if kept else [])), total


def scenario_mixed(seed):
    """1-, 2- and 8-object actors at random on five bands, a kept ship among them."""
    rng = random.Random(seed)
    acts = []
    for i in range(rng.randrange(20, 50)):
        cols, rows = rng.choice(((1, 1), (1, 1), (1, 1), (2, 1), (2, 1), (4, 2)))
        acts.append(Actor(i, rng.randrange(150), rng.choice((20, 24, 60, 64, 100)), cols, rows))
    return (lambda t: acts + [ship(60)]), len(acts)


def scenario_churn(seed, q=60):
    """Actors spawning and dying every tick (10 always live), two crowded bands."""
    def at(t):
        rng = random.Random(seed * 100003 + t)
        return [Actor(i, (37 * i) % 152, 64 if i % 3 else 20) for i in range(q)
                if i < 10 or rng.random() < 0.6] + [ship()]
    return at, q


def scenario_heaven(n, seed):
    """n bullets drifting at random under a kept ship: lines change every tick."""
    rng = random.Random(seed)
    pts = [(rng.randrange(152), rng.randrange(128), rng.choice((-1, 0, 1)), rng.choice((1, 2)))
           for _ in range(n)]
    return (lambda t: [ship()] + [Actor(i, (x + dx * t) % 152, (y + dy * t) % 128)
                                  for i, (x, y, dx, dy) in enumerate(pts)]), n


def family():
    """(name, scenario, static) for every scenario the report and tests cover."""
    out = [("H6: 12 on a line, ship kept", scenario_h6(), True),
           ("H6 with ordinals 3 apart", scenario_h6(spread=3), True),
           ("paper shmup's fullest tick (darts on the bullets' line)", scenario_stage(), True),
           ("paper shmup, darts clear of the bullets", scenario_stage(darts_y=36), True)]
    for n in (11, 12, 13, 15, 19, 20, 21, 25, 30, 38, 40):
        out.append((f"{n} on one line", scenario_line(n), True))
        if n <= 38:
            out.append((f"{n} on one line, ship on it", scenario_line(n, True), True))
    for total in (41, 48, 57, 60, 76, 80, 95, 114, 120):
        for lines in (1, 2, 3, 4, 6):
            out.append((f"over: {total} on {lines} lines", scenario_over(total, lines), True))
            out.append((f"over: {total} on {lines} lines, ship on one",
                        scenario_over(total, lines, True), True))
    out += [(f"mixed 1/2/8-object, seed {s}", scenario_mixed(s), True) for s in range(6)]
    out += [(f"churn, seed {s}", scenario_churn(s), False) for s in range(4)]
    out += [(f"heaven: {n} drifting, seed {s}", scenario_heaven(n, s), False)
            for n in (32, 64, 100) for s in (1, 2)]
    return out


def report(ticks=2000):
    rows = []
    for name, (at, q), static in family():
        res = run_static(at, q) if static else run(at, q, ticks)
        sample = [at(t) for t in range(0 if static else ticks)] or [at(0)]
        kept = max(sum(a.objects for a in s if a.kept) for s in sample)
        kmax = max(a.objects for s in sample for a in s if not a.kept)
        cyc_objs = max(sum(a.objects for a in s if not a.kept) for s in sample)
        rows.append({"scenario": name, "q": q, "d": step_for(q), "cycled_objects": cyc_objs,
                     "over_table": cyc_objs > TABLE - kept,
                     "ideal": max(ideal_run(s) for s in sample), "worst": res["worst"],
                     "mean": res["mean"], "bound": bound(q, TABLE - kept, kmax),
                     "period": res.get("period")})
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--fixture", action="store_true",
                    help="print Cycle.order's sequences, the interpreter's test fixture")
    args = ap.parse_args()
    if args.fixture:
        print(json.dumps(fixture(), separators=(",", ":")))
        return
    rows = report()
    h6 = check_h6_condition(trials=300, seed=1)
    if args.json:
        print(json.dumps({"table": TABLE, "per_line": PER_LINE, "d_max": D_MAX,
                          "search_ceiling": SEARCH_CEILING, "h6_condition": h6, "rows": rows},
                         indent=2))
        return
    print(f"sprite_cycle_sim: table {TABLE}, {PER_LINE} per line, sweep-and-reverse, D = largest "
          f"step <= {D_MAX} coprime to Q. Runs are ticks undrawn; ideal = best possible worst run; "
          f"bound = proven; static scenes run until the state repeats (exact forever).")
    print(f"  {'scenario':<56}{'Q':>4}{'D':>3}{'objs':>5} over ideal worst  mean  bound")
    for r in rows:
        w = "STARVE" if r["worst"] is None else r["worst"]
        print(f"  {r['scenario']:<56}{r['q']:>4}{r['d']:>3}{r['cycled_objects']:>5}"
              f"{'  yes' if r['over_table'] else '   no'}{r['ideal']:>6}{w:>6}{r['mean']:>6}{r['bound']:>7}")
    print(f"H6 condition: {h6['covered']} random under-table scenes met it; "
          f"violations: {len(h6['violations'])}; scenes failing it that missed two ticks "
          f"running: {h6['missed_outside']}")


if __name__ == "__main__":
    main()
