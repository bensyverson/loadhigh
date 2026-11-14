#!/usr/bin/env python3
"""04 §7 ▸ Animation as ruled (rulings ▸ Twelfth round 18), in the
interpreter's phase-6 counter (rulings ▸ Eighty-second round 7, question 436):

- assigning a different animation restarts the cycle at its first frame;
- assigning the animation already playing is a no-op: no store, so no write
  logged, and the count goes on;
- an actor frozen by `suspend` stops animating: its counter does not step;
- the counter wraps at the cycle's length, `every` x frames (04 §7 Revision
  148), not at S7's 256.

The calibration mutant plat-cal-anim keeps S7's DrawActor16 counter, which
does none of these, so the oracle can still be shown to catch it.

  python3 -B -I -m unittest discover -s spikes/s2 -p 'test_interp_anim.py'
"""

import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import interp  # noqa: E402
import plat_program  # noqa: E402

# As LoadHigh, roughly:
#
#   sprite spr { a: [0, 1] every 2   b: [2, 3] every 2   c: [4, 5, 6] every 3 }
#   var step, again: u8 = 0
#   actor A: spr {
#     main { anim spr.a; wait 5; anim spr.b; step = 1; wait 3
#            anim spr.b; again = 1; wait 3; anim spr.c; step = 2; loop { yield } } }
#   actor F { on press a { suspend others { wait 4 } } }
#   scene S { main { spawn A; spawn F; loop { yield } } }
ANIM = {
    "start": "S", "procs": {}, "lines": True,
    "vars": [("step", "u8", 0), ("again", "u8", 0)],
    "consts": {"spr.a": 1, "spr.b": 3, "spr.c": 5},
    "sprites": {"spr": {"anims": {1: ([0, 1], 2), 3: ([2, 3], 2), 5: ([4, 5, 6], 3)}}},
    "actors": {
        "A": {"size": (8, 8), "sprite": "spr", "fields": [], "handlers": [], "main": [
            ("set", "anim", "=", "spr.a"), ("wait", 5),
            ("set", "anim", "=", "spr.b"), ("set", "step", "=", "1"), ("wait", 3),
            ("set", "anim", "=", "spr.b", "@L3"), ("set", "again", "=", "1"), ("wait", 3),
            ("set", "anim", "=", "spr.c"), ("set", "step", "=", "2"),
            ("loop", [("yield",)])]},
        "F": {"size": (8, 8), "fields": [], "main": None, "handlers": [
            {"on": ("press", "a"), "body": [("suspend", [("wait", 4)])]}]},
    },
    "scenes": {"S": {"main": [("spawn", "A", {}, None, None), ("spawn", "F", {}, None, None),
                              ("loop", [("yield",)])]}},
}


def run(prog, ticks, press_at=None):
    """Per tick: (vars, A's anim, A's anim_t, A's frame, whether a suspension
    holds, the tick's write log)."""
    m = interp.Machine(prog, lambda t: {"a"} if t == press_at else set())
    out = []
    for _ in range(ticks):
        m.tick()
        a = next(x for x in m.actors if x.kind == "A")
        out.append(({k: v[0] for k, v in m.vars.items()}, a.fields["anim"][0], a.anim_t,
                    a.fields["frame"][0], m.suspender is not None, m.take_wlog()))
    return out


class ADifferentAnimationRestarts(unittest.TestCase):
    def test_the_tick_a_new_animation_is_set_steps_from_zero(self):
        rows = run(ANIM, 30)
        starts = [i for i in range(1, len(rows)) if rows[i][1] != rows[i - 1][1]]
        self.assertEqual(len(starts), 3, "none to a, a to b, then b to c")
        for i in starts:
            self.assertEqual(rows[i][2], 1, f"tick {i}: the counter restarts and steps once")
        self.assertEqual([rows[i][3] for i in starts], [0, 2, 4], "each animation's first frame")

    def test_the_animation_playing_assigned_again_stores_nothing(self):
        rows = run(ANIM, 30)
        i = next(i for i, r in enumerate(rows) if r[0]["again"])
        self.assertEqual(rows[i][2], (rows[i - 1][2] + 1) % 4, "no restart (b's cycle is 4)")
        self.assertNotIn(["actors.A[0].anim", "@L3"], rows[i][5], "a no-op logs no write")


class AFrozenActorStopsAnimating(unittest.TestCase):
    def test_the_counter_holds_while_a_suspension_freezes_the_actor(self):
        rows = run(ANIM, 30, press_at=8)
        held = [i for i in range(1, len(rows)) if rows[i][4] and rows[i - 1][4]]
        self.assertTrue(held, "the suspension spans ticks")
        for i in held:
            self.assertEqual(rows[i][2], rows[i - 1][2], f"tick {i}: frozen, no step")
            self.assertEqual(rows[i][3], rows[i - 1][3], f"tick {i}: frozen, same frame")


class TheCounterWrapsAtTheCycle(unittest.TestCase):
    def test_a_cycle_that_does_not_divide_256_keeps_its_phase(self):
        rows = run(ANIM, 400)
        first = next(i for i, r in enumerate(rows) if r[0]["step"] == 2)
        for k, i in enumerate(range(first, len(rows))):
            t = k + 1
            self.assertEqual(rows[i][2], t % 9, f"tick {i}")
            self.assertEqual(rows[i][3], [4, 5, 6][(t % 9) // 3], f"tick {i}")


class TheCalibrationKeepsS7sCounter(unittest.TestCase):
    def test_plat_cal_anim_neither_restarts_nor_stops(self):
        mutant = {**ANIM, **{k: v for k, v in plat_program.calibrations()["plat-cal-anim"].items()
                             if k not in plat_program.PLAT}}
        rows = run(mutant, 30, press_at=8)
        starts = [i for i in range(1, len(rows)) if rows[i][1] != rows[i - 1][1]]
        self.assertTrue(any(rows[i][2] != 1 for i in starts), "a new anim does not restart")
        held = [i for i in range(1, len(rows)) if rows[i][4] and rows[i - 1][4]]
        self.assertTrue(all(rows[i][2] == rows[i - 1][2] + 1 for i in held), "a frozen actor steps")


if __name__ == "__main__":
    unittest.main()
