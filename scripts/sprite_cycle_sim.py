#!/usr/bin/env python3
"""A model of `sprites cycle` (04 §7 ▸ Sprites; rulings ▸ Thirty-first round 2).

It builds the object table tick by tick under the policy the design states,
applies the Game Boy's limits (40 objects in the table, the first 10 in table
order on each scanline), and reports how long any actor goes undrawn. The
design's guarantees quote this script's figures; the runtime's build must
reproduce `order`.

    python3 -B -I scripts/sprite_cycle_sim.py          # the report
    python3 -B -I scripts/sprite_cycle_sim.py --json   # the same, as JSON

Terms. An *actor* shows as k hardware objects, each 8 px wide and 16 px tall
(a 16x16 sprite is 2, a 32x32 is 8). *Kept* actors are placed first on every
tick. The rest are *cycled*: each has an ordinal, its place in the scene's
slot walk, whether or not its slot is live.
"""

import argparse
import json
import random
from dataclasses import dataclass, field

TABLE = 40        # objects the table holds (the dmg profile's OAM)
PER_LINE = 10     # objects the hardware shows on one scanline
OBJ_W, OBJ_H = 8, 16
SCREEN_W, SCREEN_H = 160, 144
DRIFT_EVERY = 16  # ticks between moves of the start
DRIFT_STEP = 8    # ordinals the start moves by


@dataclass
class Actor:
    ordinal: int            # place in the cycled walk; ignored for kept actors
    x: int
    y: int
    cols: int = 1           # objects side by side
    rows: int = 1           # objects stacked
    kept: bool = False

    @property
    def objects(self):
        return self.cols * self.rows

    def rects(self):
        return [(self.x + OBJ_W * c, self.y + OBJ_H * r)
                for r in range(self.rows) for c in range(self.cols)]


@dataclass
class Cycle:
    """The scene's cycle state: four small values, all compared by the oracle."""
    ordinals: int           # Q, the number of cycled slots in the walk
    start: int = 0          # where the next forward sweep begins
    pair_start: int = 0     # the start the current forward/backward pair uses
    back: bool = False      # the current sweep's direction
    left: int = field(default=-1)   # ordinals this sweep has still to visit; -1 = begin one

    def order(self, tick, actors):
        """The actors placed on this tick, in table order. Advances the state."""
        if tick > 0 and tick % DRIFT_EVERY == 0:
            self.start = (self.start + DRIFT_STEP) % max(self.ordinals, 1)
        placed = [a for a in actors if a.kept]
        room = TABLE - sum(a.objects for a in placed)
        if room < 0:        # the checker refuses this (D-CYCLE-KEEP-OVER); the model truncates
            placed, room = [], TABLE
        if self.ordinals == 0:
            return placed
        by_ordinal = {a.ordinal: a for a in actors if not a.kept}
        if self.left < 0:   # begin a sweep
            if not self.back:
                self.pair_start = self.start
            self.left = self.ordinals
        while self.left > 0:
            step = self.ordinals - self.left
            q = (self.pair_start - 1 - step if self.back else self.pair_start + step) % self.ordinals
            a = by_ordinal.get(q)
            if a is not None and a.objects <= TABLE:
                if a.objects > room:
                    return placed           # the sweep goes on from here next tick
                placed.append(a)
                room -= a.objects
            self.left -= 1
        self.left = -1                      # the sweep is done; the next runs the other way
        self.back = not self.back
        return placed


def drawn(placed):
    """The actors of `placed` shown whole, under the per-line limit."""
    per_line = [0] * SCREEN_H
    whole = []
    for a in placed:
        ok = True
        for (x, y) in a.rects():
            if x <= -OBJ_W or x >= SCREEN_W:
                continue                    # off the sides: takes a table entry, covers no pixel
            for ly in range(max(y, 0), min(y + OBJ_H, SCREEN_H)):
                per_line[ly] += 1
                if per_line[ly] > PER_LINE:
                    ok = False
        if ok:
            whole.append(a)
    return whole


def worst_gaps(actors_at, ordinals, ticks):
    """Run `ticks` ticks; return each actor's longest run of ticks not drawn whole.

    `actors_at(tick)` gives that tick's visible actors; an actor is tracked by
    its ordinal (kept actors by a negative one).
    """
    cyc = Cycle(ordinals)
    run, worst = {}, {}
    for t in range(ticks):
        actors = actors_at(t)
        shown = {id(a) for a in drawn(cyc.order(t, actors))}
        for a in actors:
            key = a.ordinal
            run[key] = 0 if id(a) in shown else run.get(key, 0) + 1
            worst[key] = max(worst.get(key, 0), run[key])
    return worst


# ---- scenarios -------------------------------------------------------------

def row(n, y=64, first=0, pitch=12, x0=0):
    return [Actor(first + i, x0 + pitch * i, y) for i in range(n)]


def scenario_h6():
    """Spec H6: 12 bullets on one line, a kept ship elsewhere."""
    ship = Actor(-1, 72, 120, cols=2, kept=True)
    return lambda t: row(12) + [ship], 12


def scenario_line(n):
    """n one-object actors on one line, nothing else."""
    return lambda t: row(n, pitch=max(1, 152 // n)), n


def scenario_stage():
    """The paper shmup at its fullest: 12 bullets on a line, 5 darts, 2 turrets, 4 shots."""
    ship = Actor(-1, 72, 120, cols=2, kept=True)
    shots = [Actor(i, 40 + 20 * i, 100) for i in range(4)]
    bullets = row(12, y=64, first=4)
    darts = [Actor(16 + i, 16 + 28 * i, 60, cols=2) for i in range(5)]
    turrets = [Actor(21 + i, 40 + 80 * i, 20, cols=2) for i in range(2)]
    return lambda t: [ship] + shots + bullets + darts + turrets, 23


def scenario_heaven(n, seed):
    """n bullets drifting at random, 8 two-object foes, a kept ship: over the table."""
    rng = random.Random(seed)
    ship = Actor(-1, 72, 120, cols=2, kept=True)
    foes = [Actor(n + i, rng.randrange(0, 144), rng.randrange(8, 60), cols=2) for i in range(8)]
    pts = [(rng.randrange(0, 152), rng.randrange(0, 128), rng.choice((-1, 0, 1)), rng.choice((1, 2)))
           for _ in range(n)]

    def at(t):
        out = [ship] + foes
        for i, (x, y, dx, dy) in enumerate(pts):
            out.append(Actor(i, (x + dx * t) % 152, (y + dy * t) % 128))
        return out
    return at, n + 8


def report():
    rows = []

    def add(name, scen, ticks=960):
        at, q = scen
        w = worst_gaps(at, q, ticks)
        cycled = [v for k, v in w.items() if k >= 0]
        kept = [v for k, v in w.items() if k < 0]
        rows.append({"scenario": name, "ticks": ticks, "cycled_actors": len(cycled),
                     "worst_gap": max(cycled) if cycled else 0,
                     "kept_worst_gap": max(kept) if kept else 0})

    add("H6: 12 on a line, ship kept", scenario_h6())
    add("paper shmup's fullest tick (23 cycled, 12 on a line)", scenario_stage())
    for n in (20, 21, 30, 40):
        add(f"{n} on one line", scenario_line(n))
    for n in (32, 48, 64):
        for seed in (1, 2, 3):
            add(f"heaven: {n} bullets + 8 foes, seed {seed}", scenario_heaven(n, seed))
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()
    rows = report()
    if args.json:
        print(json.dumps({"table": TABLE, "per_line": PER_LINE, "drift_every": DRIFT_EVERY,
                          "drift_step": DRIFT_STEP, "rows": rows}, indent=2))
        return
    print(f"sprite_cycle_sim: table {TABLE}, {PER_LINE} per line, start moves "
          f"{DRIFT_STEP} every {DRIFT_EVERY} ticks; worst_gap = longest run of ticks an actor is not drawn whole")
    for r in rows:
        print(f"  {r['scenario']:<55} cycled {r['cycled_actors']:>3}  worst gap {r['worst_gap']:>2}"
              f"  kept {r['kept_worst_gap']}")


if __name__ == "__main__":
    main()
