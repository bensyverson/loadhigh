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
  (Nineteenth 4);
- a wait an `emit` enters ahead of the walk is not lengthened when a
  suspension freezes its record in the entering tick (Errata 6, programs.R19_FREEZE),
  nor when the frozen record is another slot of the issuer's pooled kind, and
  an `emit` does not enter that script on a slot the issuer froze (Errata 7,
  programs.R19_OWNER and R19_SELF; guard tests), nor in a kind shared by a
  scene with a suspend site and one without (Errata 8, programs.R19_SCENES;
  a guard test), nor when the emitter lies behind the record, runs nested in
  another emit, or runs in phase 4 (Errata 9, programs.R19_M, R19_NEST,
  R19_HIT, R19_VEC; guard tests);
- phase 4's entries test the freeze, and `Kind.alive` reads false once killed
  this tick (Twenty-second round 2 and 3).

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


def trace(prog, ticks, script=None):
    """vars after each tick, from the program's registered script or another."""
    m = interp.Machine(programs.PROGRAMS[prog], programs.SCRIPTS[script or prog])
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


class FrozenInTheTickAnEmitEntersIt(unittest.TestCase):
    """r19-freeze (Errata 6): A at 5 and 12 emits go into Late's three `on
    go`s ahead of Late's turn, then suspends; the body's yield ends it in the
    scene's turn the next tick. 04 §3: the entering tick's turn neither counts
    nor resumes; 04 §5: a frozen turn neither runs nor counts; so freezing that
    turn changes nothing. B at 6 and 14. The `wait press b` (resumed at 6 and
    14) is not a test here: the interpreter's `since` test already gave it, and
    the pattern table was the side that waited a tick longer; the ROM
    comparison (run_all.py, rom/r19_freeze against rom/r19_freeze_e5) covers it."""

    @classmethod
    def setUpClass(cls):
        cls.v = trace("r19-freeze", 18)

    def first(self, name, after):
        return next(t for t in range(after, len(self.v)) if self.v[t][name] > self.v[after - 1][name])

    def test_a_yield_resumes_the_next_tick(self):
        self.assertEqual((self.first("gy", 5), self.first("gy", 12)), (6, 13))

    def test_a_wait_n_is_not_lengthened(self):
        self.assertEqual((self.first("gw", 5), self.first("gw", 12)), (7, 14))


class PooledSuspendWithRaisedSlots(unittest.TestCase):
    """Errata 7 (review of 27f487b), programs.R19_OWNER and R19_SELF: a pooled
    kind's `on go` either suspends others (the leader) or yields, entered in
    both slots by the scene's emit at 5 and again at 14 (no leader left).

    Guard tests, not red/green: the interpreter already gave these ticks, which
    a hand trace of 04 §3 and §5 gives too; the pattern table was the side
    that differed (a follower frozen in its entering tick by the owner test
    waited a tick late; the same script on a later slot was entered after the
    leader suspended). The ROM comparison (run_all.py) covers the table."""

    def test_a_follower_frozen_in_its_entering_tick_is_not_late(self):
        # r19-owner: the follower (slot 0) is frozen 5-8, the leader's body
        # ends at 8, and the yield resumes at the follower's next turn, 9
        v = trace("r19-owner", 17)
        self.assertEqual([(v[t]["gy"], v[t]["sus"]) for t in (7, 8, 9, 14, 15)],
                         [(0, 0), (0, 1), (1, 1), (1, 1), (3, 1)])

    def test_an_emit_skips_the_same_handler_on_a_frozen_slot(self):
        # r19-self: the leader (slot 0) suspends at its entry, so slot 1's
        # entry is into a frozen owner (rulings ▸ Nineteenth round 2)
        v = trace("r19-self", 17)
        self.assertEqual([(v[t]["gy"], v[t]["sus"]) for t in (5, 8, 9, 13, 15)],
                         [(0, 0), (0, 1), (0, 1), (0, 1), (2, 1)])


class KindsSharedAcrossScenes(unittest.TestCase):
    """Errata 8 (review of ad5cc02), programs.R19_SCENES: K emits into J in
    scene A, where L then suspends others, and in scene B, which has no
    suspend site, and back in A.

    A guard test, not red/green: the interpreter has no scene-dependent
    placement to get wrong, and gave these ticks on its first run; the table
    was the side with the gap. The ROM comparison (run_all.py) covers it."""

    def test_the_yield_resumes_the_next_tick_in_either_scene(self):
        v = trace("r19-scenes", 20)
        # after ticks 3, 4 (A); 10, 11 (B); 17, 18 (A again)
        self.assertEqual([v[t]["gy"] for t in (3, 4, 10, 11, 17, 18)], [0, 1, 1, 2, 2, 3])
        self.assertTrue(all(r["by"] == 0 for r in v))


class TheRaiseFollowsTheEmittersPosition(unittest.TestCase):
    """Errata 9 (review of ad74542): an entry is raised only when the entered
    record's turn is still to come in the walk, whoever emits; on
    programs.R19_M, R19_NEST, R19_HIT and R19_VEC, and r19-sw on R19_SCENES;
    and (Errata 10) a scene's main's first block emits at the main's first
    turn, on R19_START.

    Guard tests, not red/green: the interpreter enters a handler and counts
    its wait from the entering tick wherever the emit runs, and gave these
    ticks on its first run; the table was the side in error. The ROM
    comparison (run_all.py) covers them."""

    def test_an_emitter_behind_the_record_does_not_delay_it(self):
        v = trace("r19-m", 14)
        # M (behind J) at 7, K (ahead of J) at 11, both in B
        self.assertEqual([v[t]["gy"] for t in (7, 8, 11, 12)], [0, 1, 1, 2])

    def test_a_nested_emit_runs_at_the_outer_emitters_turn(self):
        v = trace("r19-nest", 14)
        self.assertEqual([v[t]["gy"] for t in (7, 8, 11, 12)], [0, 1, 1, 2])

    def test_an_emit_in_phase_4_does_not_delay_the_record(self):
        v = trace("r19-hit", 18)
        # H's `on hit` at 3; at 8, then to B; K at 15, back in A
        self.assertEqual([v[t]["gy"] for t in (3, 4, 15, 16)], [0, 1, 1, 2])

    def test_scene_bs_own_handler_is_entered_in_b(self):
        v = trace("r19-vec", 14)
        self.assertEqual([v[t]["by"] for t in (10, 11)], [0, 1])

    def test_a_scenes_main_emits_at_its_first_turn(self):
        # Errata 10: B's main's first block runs at its turn in B's first
        # tick (4), behind the scene's `on go`, whose yield resumes at 5
        self.assertEqual([trace("r19-start", 6)[t]["gy"] for t in (4, 5)], [0, 1])
        self.assertEqual([trace("r19-start", 6, "r19-start2")[t]["gy"] for t in (1, 2, 4, 5)],
                         [0, 1, 1, 2])

    def test_a_goto_inside_a_suspension_leaves_none_in_the_new_scene(self):
        v = trace("r19-scenes", 14, "r19-sw")
        self.assertEqual([v[t]["gy"] for t in (12, 13)], [0, 1])


class PhaseFourEntriesTestTheFreeze(unittest.TestCase):
    """Rulings ▸ Twenty-second round 2 (open question 15): a `suspend others`
    reached in an `on hit` freezes the later `on hit` entries of that tick.
    Three overlapping Boxes; Box 1's first `on hit` suspends, once; every other
    `on hit` that tick counts in `late`."""

    PROG = {
        "start": "S", "procs": {},
        "vars": [("late", "u8", 0), ("done", "u8", 0)],
        "pools": {"bs": ("Box", 3)},
        "actors": {"Box": {"size": (8, 8), "fields": [("id", "u8", 0)], "main": None, "handlers": [
            {"on": ("hit", "Box", "o"), "body": [
                ("if", "id == 1 && done == 0", [("set", "done", "=", "1"), ("suspend", [("wait", 2)])],
                 [("set", "late", "+=", "1")])]},
        ]}},
        "scenes": {"S": {"handlers": [], "main": [
            ("spawn", "Box", {"id": "1"}, "bs", None), ("spawn", "Box", {"id": "2"}, "bs", None),
            ("spawn", "Box", {"id": "3"}, "bs", None), ("loop", [("yield",)])]}},
    }

    def test_later_on_hit_entries_are_frozen(self):
        m = interp.Machine(self.PROG, lambda t: set())
        m.tick()
        m.tick()      # tick 1: the Boxes are live; Box 1's first `on hit` suspends
        self.assertEqual(m.vars["late"][0], 0)


class AliveIsFalseOnceKilled(unittest.TestCase):
    """Rulings ▸ Twenty-second round 3 (open question 16): `Kind.alive` reads
    false for an actor killed this tick. Solo kills itself on A; Watch, later
    in the walk, reads `Solo.alive` in the same tick."""

    PROG = {
        "start": "S", "procs": {},
        "vars": [("seen", "u8", 0)],
        "actors": {
            "Solo": {"size": (8, 8), "fields": [], "main": None, "handlers": [
                {"on": ("press", "a"), "body": [("kill",)]}]},
            "Watch": {"size": (8, 8), "fields": [], "main": None, "handlers": [
                {"on": ("press", "a"), "body": [("if", "Solo.alive", [("set", "seen", "=", "1")])]}]},
        },
        "scenes": {"S": {"handlers": [], "main": [
            ("spawn", "Solo", {}, None, None), ("spawn", "Watch", {"pos": ("100", "100")}, None, None),
            ("loop", [("yield",)])]}},
    }

    def test_a_kill_this_tick_reads_not_alive(self):
        m = interp.Machine(self.PROG, lambda t: {"a"} if t == 5 else set())
        for _ in range(7):
            m.tick()
        self.assertEqual(m.vars["seen"][0], 0)


if __name__ == "__main__":
    unittest.main()
