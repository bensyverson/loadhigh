#!/usr/bin/env python3
"""Search evidence for sprite_cycle_sim's order rule: a wider scenario sweep
than the report, the H6 condition over many random scenes, and the rejected
variants of the rule run over the same sweep.

    python3 -B -I scripts/sprite_cycle_search.py               # the chosen rule
    python3 -B -I scripts/sprite_cycle_search.py --rule plain  # a rejected variant
    python3 -B -I scripts/sprite_cycle_search.py --json

Variants: `chosen` (Cycle as is); `plain`, no anchor (the backward tick's stop
always rotates the walk on); `half`, over the table the forward tick moves the
cut half its window instead of D.
"""

import argparse
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sprite_cycle_sim as sim  # noqa: E402


class Plain(sim.Cycle):
    def order(self, actors):
        self.dist = 0                   # the sweep never ends, so the anchor never acts
        return super().order(actors)


class Half(sim.Cycle):
    def order(self, actors):
        back, c = self.back, self.c
        out = super().order(actors)
        placed = len(out) - sum(1 for a in out if a.kept)
        if not back and self.q and placed < len([a for a in actors if not a.kept]):
            v = next((i for i in range(self.q) if (c + i) % self.q not in
                      {a.ordinal for a in out if not a.kept}
                      and (c + i) % self.q in {a.ordinal for a in actors}), self.q)
            step = max(self.d, v // 2)
            self.c, self.dist = (c + step) % self.q, self.dist - self.d + step
        return out


RULES = {"chosen": sim.Cycle, "plain": Plain, "half": Half}


def run_with(rule, at, q, static, ticks=2000):
    if static and rule is sim.Cycle:
        return sim.run_static(at, q)["worst"]
    res = sim.run(at, q, ticks, cyc=rule(q))
    return None if res["worst"] >= ticks // 2 else res["worst"]


def sweep(rule):
    """Every total 41..120 on 1..6 lines, with and without the ship on a line;
    50 mixed scenes; 20 churn seeds. Yields (name, worst, bound, ideal)."""
    scen = [(f"over {t}/{l}{' ship' if k else ''}", sim.scenario_over(t, l, k), True)
            for t in range(41, 121) for l in range(1, 7) for k in (False, True)]
    scen += [(f"mixed {s}", sim.scenario_mixed(s), True) for s in range(50)]
    scen += [(f"churn {s}", sim.scenario_churn(s), False) for s in range(20)]
    scen += [(f"line {n}{' ship' if k else ''}", sim.scenario_line(n, k), True)
             for n in range(11, 41) for k in (False, True) if not (k and n > 38)]
    for name, (at, q), static in scen:
        a0 = at(0)
        kept = sum(a.objects for a in a0 if a.kept)
        kmax = max(a.objects for a in a0 if not a.kept)
        yield name, run_with(rule, at, q, static), sim.bound(q, sim.TABLE - kept, kmax), sim.ideal_run(a0)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--rule", choices=sorted(RULES), default="chosen")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()
    rows = list(sweep(RULES[args.rule]))
    starved = [r[0] for r in rows if r[1] is None]
    ok = [r for r in rows if r[1] is not None]
    worst = max(ok, key=lambda r: r[1])
    over_bound = [r[0] for r in ok if r[1] > r[2]]
    out = {"rule": args.rule, "scenarios": len(rows), "starved": starved,
           "worst": worst[1], "worst_scenario": worst[0], "over_bound": over_bound,
           "worst_minus_ideal": max(r[1] - r[3] for r in ok)}
    if args.rule == "chosen":
        out["h6_condition"] = sim.check_h6_condition(trials=3000, seed=7)
    if args.json:
        print(json.dumps(out, indent=2))
        return
    print(f"rule {args.rule}: {len(rows)} scenarios; starved {len(starved)} {starved[:5]}; "
          f"worst run {worst[1]} ({worst[0]}); over the proven bound {len(over_bound)}; "
          f"largest worst - ideal {out['worst_minus_ideal']}")
    if "h6_condition" in out:
        h = out["h6_condition"]
        print(f"H6 condition: {h['covered']} random under-table scenes met it; "
              f"violations {len(h['violations'])}")


if __name__ == "__main__":
    main()
