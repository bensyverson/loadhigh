#!/usr/bin/env python3
"""Rulings ▸ Nineteenth round (open questions 10-13), in the interpreter, on
programs.R19_SUSP, R19_KILL and R19_PRESS:

- a suspension starts and ends at the statement: trails after the issuer in
  the walk are frozen in the tick it starts and run in the tick it ends, and
  the issuer's own other handlers are frozen too (Fifteenth round 2,
  Nineteenth 1);
- an `emit` does not enter a frozen owner's handler (Nineteenth 2);
- nothing enters a slot killed this tick: not an `emit`, not phase 4, and a
  pair with such a slot fires neither side's `on hit` (Nineteenth 3);
- a `wait press` entered by an `emit` waits for a press in a later tick
  (Nineteenth 4).

Cases where the old and new rules agree (`wait until` entered ahead, a `wait
press` entered behind the walk, the body's `s` counts) are not tests here:
they were green before the change. The ROM comparison (run_all.py) covers them.

  python3 -B -I -m unittest discover -s spikes/s2 -p 'test_interp_r19.py'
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


class SuspensionAtTheStatement(unittest.TestCase):
    """r19-susp: A at 5 suspends from Mid's `on press a`; the body's wait 3
    ends it in Mid's turn at 8; B at 12 emits ping unsuspended."""

    @classmethod
    def setUpClass(cls):
        cls.v = trace("r19-susp", 14)

    def at(self, t, *names):
        return tuple(self.v[t][n] for n in names)

    def test_the_freeze_starts_at_the_statement(self):
        # Pre and Mid's first handler ran before the issuer; Mid's later
        # handler and Post are frozen in tick 5 itself
        self.assertEqual(self.at(5, "pre", "mb", "ma", "post"), (5, 5, 4, 4))

    def test_a_frozen_timer_does_not_count_in_the_issuing_tick(self):
        # Post's wait 2, due at 5, is frozen at 5, 6, 7 and resumes at 8
        self.assertEqual([self.v[t]["pt"] for t in range(4, 11)], [1, 1, 1, 1, 2, 2, 3])

    def test_the_issuers_other_handlers_are_frozen(self):
        self.assertEqual(self.at(7, "mb", "ma"), (5, 4))

    def test_the_freeze_ends_at_the_statement(self):
        # in tick 8, trails after the issuer run; those before it stay frozen
        d = tuple(self.v[8][n] - self.v[7][n] for n in ("post", "ma", "pre", "mb"))
        self.assertEqual(d, (1, 1, 0, 0))

    def test_an_emit_does_not_enter_a_frozen_owner(self):
        self.assertEqual(self.v[8]["pg"], 0)

    def test_an_emit_enters_once_the_suspension_has_ended(self):
        self.assertEqual(self.v[12]["pg"], 11)


class NothingEntersAKilledSlot(unittest.TestCase):
    """r19-kill: A at 5 (Mortal 2 kills itself in phase 3, then Caller emits
    ping); B at 10 (Mortal 1 kills itself in its own `on hit`)."""

    @classmethod
    def setUpClass(cls):
        cls.v = trace("r19-kill", 12)

    def test_an_emit_skips_a_slot_killed_earlier_this_tick(self):
        self.assertEqual(self.v[5]["pinged"], 1 + 4)

    def test_phase_4_skips_both_pairs_of_a_slot_killed_in_phase_3(self):
        # only the pair (Mortal 1, Mortal 4) fires, both sides
        self.assertEqual(self.v[5]["hits"], 1 + 4)

    def test_the_partner_does_not_fire_after_a_kill_in_its_pair(self):
        # Mortal 1's side fires and kills it; Mortal 4's side does not
        self.assertEqual(self.v[10]["hits"], 1)


class WaitPressEnteredByEmit(unittest.TestCase):
    """r19-press: A at 5 and 8; the scene's emit enters Late's `wait press a`
    ahead of Late's turn."""

    @classmethod
    def setUpClass(cls):
        cls.v = trace("r19-press", 20)

    def test_a_wait_press_entered_ahead_waits_for_a_later_press(self):
        # entered at 5 by A's emit: not resumed by that A; resumed by A at 8
        self.assertEqual([self.v[t]["g"] for t in range(4, 10)], [0, 1, 1, 1, 2, 2])


if __name__ == "__main__":
    unittest.main()
