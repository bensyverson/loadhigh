#!/usr/bin/env python3
"""04's order questions (R13) as ruled (rulings ▸ Fourteenth round 9), in the
interpreter, on programs.R13_WAIT and programs.R13_FOR:

- a `wait N` (or `yield`) entered in tick t through an `emit` resumes in tick
  t + N (t + 1), even when the walk reaches the waiting record later in t;
- `for k in ks` skips a slot killed earlier in the same tick;
- and (rulings ▸ Fifteenth round 1, programs.R13_WALK) a slot killed this tick
  runs nothing more in it: no later trail of its own, and no turn at all when
  an earlier owner's emit killed it.

  python3 -B -I -m unittest discover -s spikes/s2 -p 'test_interp_order.py'
"""

import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import interp  # noqa: E402
import programs  # noqa: E402


def trace(prog, ticks):
    """vars after each tick, from the program's registered script."""
    m = interp.Machine(programs.PROGRAMS[prog], programs.SCRIPTS[prog])
    out = []
    for _ in range(ticks):
        m.tick()
        out.append({k: v[0] for k, v in m.vars.items()})
    return out


class WaitAfterEmit(unittest.TestCase):
    """r13-wait: ping at tick 5 (scene into Late), pong at 20 (Early into
    Late), back at 40 (Late into Early, whose record the walk has passed)."""

    @classmethod
    def setUpClass(cls):
        cls.v = trace("r13-wait", 50)

    def series(self, var, ticks):
        return [self.v[t][var] for t in ticks]

    def test_wait_through_emit_into_a_later_owner_counts_from_the_next_tick(self):
        # entered at 5: wait 2 resumes at 7, not 6
        self.assertEqual(self.series("b", range(4, 9)), [0, 1, 1, 2, 2])

    def test_yield_through_emit_into_a_later_owner_resumes_next_tick(self):
        # entered at 5: yield resumes at 6, not 5
        self.assertEqual(self.series("c", range(4, 8)), [0, 1, 2, 2])

    def test_wait_through_emit_from_an_actor_into_a_later_actor(self):
        # entered at 20: wait 3 resumes at 23
        self.assertEqual(self.series("d", range(19, 25)), [0, 1, 1, 1, 2, 2])

    def test_wait_through_emit_into_an_earlier_owner_follows_the_same_rule(self):
        # entered at 40 from a later owner: wait 2 resumes at 42
        self.assertEqual(self.series("e", range(39, 44)), [0, 1, 1, 2, 2])


class ForSkipsKilledThisTick(unittest.TestCase):
    """r13-for: Mortals with ids 1, 2, 4 in ms; at tick 5 the scene names id 2,
    which kills itself in its turn, before Counter's `for k in ms`."""

    @classmethod
    def setUpClass(cls):
        cls.v = trace("r13-for", 8)

    def test_for_visits_every_live_slot(self):
        self.assertEqual((self.v[4]["seen"], self.v[4]["idsum"]), (3, 7))

    def test_for_skips_a_slot_killed_earlier_this_tick(self):
        self.assertEqual((self.v[5]["seen"], self.v[5]["idsum"]), (2, 5))

    def test_the_freed_slot_stays_unvisited_after_phase_5(self):
        self.assertEqual((self.v[6]["seen"], self.v[6]["idsum"]), (2, 5))

    def test_spawned_this_tick_are_not_visited(self):
        # tick 0: the spawns are reserved until phase 5
        self.assertEqual((self.v[0]["seen"], self.v[0]["idsum"]), (0, 0))


class WalkSkipsKilledThisTick(unittest.TestCase):
    """r13-walk (rulings ▸ Fifteenth round 1): Mortals with ids 1, 2, 4, each
    adding its id to `after` in its third handler and counting `mains` in its
    script; at tick 5 Mortal 2 kills itself in its second handler, at tick 10
    the scene's emit kills Mortal 4 before its turn, and at tick 15 Mortal 1
    kills itself in its last handler."""

    @classmethod
    def setUpClass(cls):
        cls.v = trace("r13-walk", 17)

    def test_a_slot_that_kills_itself_runs_no_later_handler_that_tick(self):
        self.assertEqual(self.v[5]["after"], 5)

    def test_a_slot_that_kills_itself_runs_no_script_that_tick(self):
        self.assertEqual(self.v[5]["mains"], 2)

    def test_a_slot_killed_by_an_earlier_owner_skips_its_turn(self):
        self.assertEqual((self.v[10]["after"], self.v[10]["mains"]), (1, 1))

    def test_a_kill_in_the_last_handler_stops_the_script(self):
        self.assertEqual((self.v[15]["after"], self.v[15]["mains"]), (1, 0))


if __name__ == "__main__":
    unittest.main()
