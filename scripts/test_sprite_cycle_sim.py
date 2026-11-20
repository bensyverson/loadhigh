"""Tests for sprite_cycle_sim.py: the hardware model, spec H6, the starvation
bound, and determinism.

    python3 -B -m unittest discover -s scripts -p 'test_sprite_cycle_sim.py'
"""

import json
import os
import unittest

import sprite_cycle_sim as sim
from sprite_cycle_sim import Actor, drawn


def ords(actors):
    return [a.ordinal for a in actors]


class HardwareModel(unittest.TestCase):
    """Hand-computable cases of `drawn` (Pan Docs ▸ OAM, checked 2026-11-09)."""

    def test_ten_on_a_line_are_drawn_and_the_eleventh_is_not(self):
        row = [Actor(i, 12 * i, 64) for i in range(11)]
        self.assertEqual(ords(drawn(row)), list(range(10)))

    def test_table_order_decides_which_ten_win(self):
        row = [Actor(i, 12 * i, 64) for i in range(11)]
        self.assertEqual(ords(drawn(row[::-1])), list(range(10, 0, -1)))

    def test_kept_objects_on_the_line_take_its_room(self):
        ship = Actor(-1, 72, 60, cols=2, kept=True)
        row = [Actor(i, 12 * i, 64) for i in range(10)]
        self.assertEqual(ords(drawn([ship] + row)), [-1] + list(range(8)))

    def test_an_object_off_the_side_still_counts_on_its_lines(self):
        hidden = [Actor(100 + i, 200, 64) for i in range(3)]   # X past the right edge
        row = [Actor(i, 12 * i, 64) for i in range(10)]
        self.assertEqual(ords(drawn(hidden + row)), [100, 101, 102] + list(range(7)))

    def test_an_object_below_the_screen_covers_no_line(self):
        gone = [Actor(100 + i, 8, 150) for i in range(10)]
        self.assertEqual(ords(drawn(gone + [Actor(0, 0, 64)])), list(range(100, 110)) + [0])

    def test_lines_sixteen_apart_do_not_share(self):
        top = [Actor(i, 12 * i, 0) for i in range(10)]
        low = [Actor(10 + i, 12 * i, 16) for i in range(10)]
        self.assertEqual(len(drawn(top + low)), 20)
        self.assertEqual(len(drawn(top + [Actor(99, 0, 15)])), 10)

    def test_a_wide_actor_cut_by_the_limit_is_not_drawn_and_still_uses_room(self):
        row = [Actor(i, 12 * i, 64) for i in range(9)]
        wide = Actor(9, 140, 64, cols=2)          # objects 10 and 11 on the line
        late = Actor(10, 0, 70)
        self.assertEqual(ords(drawn(row + [wide, late])), list(range(9)))


class H6(unittest.TestCase):
    """Every actor is drawn in at least one of every two consecutive ticks, forever."""

    def assert_every_other_tick_forever(self, scen):
        res = sim.run_static(*scen)
        self.assertTrue(res["periodic"], "the state must repeat so the run covers forever")
        self.assertLessEqual(res["worst"], 1)

    def test_h6_twelve_on_a_line_ship_kept(self):
        self.assert_every_other_tick_forever(sim.scenario_h6())

    def test_h6_holds_in_the_stage_without_the_darts_overlap(self):
        self.assert_every_other_tick_forever(sim.scenario_stage(darts_y=36))

    def test_h6_holds_when_the_bullets_are_not_neighbors(self):
        self.assert_every_other_tick_forever(sim.scenario_h6(spread=3))

    def test_the_stated_condition_predicts_every_other_tick(self):
        found = sim.check_h6_condition(trials=300, seed=1)
        self.assertGreater(found["covered"], 50)
        self.assertGreater(found["missed_outside"], 0, "the sample never reaches the boundary")
        self.assertEqual(found["violations"], [])


class Starvation(unittest.TestCase):
    """No actor that stays visible is undrawn longer than the stated bound."""

    def test_every_scenario_is_within_its_proven_bound_and_the_search_ceiling(self):
        for row in sim.report():
            with self.subTest(row["scenario"]):
                self.assertNotEqual(row["worst"], None, "an actor starves")
                self.assertLessEqual(row["worst"], row["bound"])
                self.assertLessEqual(row["worst"], sim.SEARCH_CEILING)

    def test_one_crowded_line_under_the_table(self):
        for n in (21, 30, 40):
            with self.subTest(n=n):
                res = sim.run_static(*sim.scenario_line(n))
                self.assertLessEqual(res["worst"], 8)

    def test_step_is_coprime_to_the_walk(self):
        from math import gcd
        for q in range(1, 200):
            d = sim.step_for(q)
            self.assertTrue(1 <= d <= sim.D_MAX)
            self.assertEqual(gcd(d, q), 1)


class Determinism(unittest.TestCase):

    def test_two_runs_agree(self):
        at, q = sim.scenario_churn(2)
        self.assertEqual(sim.trace(at, q, 200), sim.trace(at, q, 200))

    def test_the_state_is_four_bytes(self):
        cyc = sim.Cycle(120)
        at, _ = sim.scenario_churn(1)
        for t in range(300):
            cyc.order(at(t))
            self.assertEqual(len(cyc.state()), 4)
            self.assertTrue(all(0 <= v < 256 for v in cyc.state()))


FIXTURE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "ldh-interp",
                       "tests", "it", "sprite_cycle", "sequences.json")


class FixtureIsCurrent(unittest.TestCase):
    """The interpreter's test reads `Cycle.order`'s sequences from a frozen
    file; it must be what the model gives now."""

    def test_the_frozen_sequences_are_the_models(self):
        with open(FIXTURE) as f:
            frozen = json.load(f)
        self.assertEqual(frozen, json.loads(json.dumps(sim.fixture())),
                         "re-run python3 -B -I scripts/sprite_cycle_sim.py --fixture > " + FIXTURE)

    def test_the_fixture_covers_both_sides_of_the_table_and_its_edges(self):
        names = [s["name"] for s in sim.fixture()["scenarios"]]
        self.assertEqual(len(names), len(sim.FIXTURE_SCENARIOS) + 2, names)
        self.assertIn("a keep over the table", names)


if __name__ == "__main__":
    unittest.main()
