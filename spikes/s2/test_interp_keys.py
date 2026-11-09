#!/usr/bin/env python3
"""Phase 1's opposing-directions rule in the interpreter (04 §3; rulings ▸
Twelfth round 16): Up with Down, or Left with Right, reads as neither before
`held`, `pressed` and `released` are computed; a key script that holds both
is D-KEYS-OPPOSING (08).

  python3 -B -I -m unittest discover -s spikes/s2 -p 'test_interp_keys.py'
"""

import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import interp  # noqa: E402
import programs  # noqa: E402


def script_of(ticks):
    return lambda t: set(ticks[t]) if t < len(ticks) else set()


class Latch(unittest.TestCase):
    def test_up_down_reads_as_neither(self):
        self.assertEqual(interp.latch({"up", "down", "a"}), {"a"})

    def test_left_right_reads_as_neither(self):
        self.assertEqual(interp.latch({"left", "right", "start"}), {"start"})

    def test_all_four_read_as_none(self):
        self.assertEqual(interp.latch({"up", "down", "left", "right"}), set())

    def test_one_pair_masked_other_axis_kept(self):
        self.assertEqual(interp.latch({"up", "down", "left"}), {"left"})

    def test_non_opposing_unchanged(self):
        self.assertEqual(interp.latch({"up", "left", "b"}), {"up", "left", "b"})


class Phase1(unittest.TestCase):
    """Edges come from the masked samples."""

    def run_ticks(self, ticks):
        m = interp.Machine(programs.PROGRAMS["s0"], script_of(ticks))
        out = []
        for _ in ticks:
            m.tick()
            out.append((set(m.held), m.held - m.prev, m.prev - m.held))
        return out

    def test_held_pressed_released_from_masked_samples(self):
        got = self.run_ticks([{"up"}, {"up", "down"}, {"down"}])
        self.assertEqual(got[0], ({"up"}, {"up"}, set()))
        self.assertEqual(got[1], (set(), set(), {"up"}))      # neither: Up released
        self.assertEqual(got[2], ({"down"}, {"down"}, set()))  # Down pressed now, not at tick 1

    def paddle_writes(self, keys):
        """The statements that write the paddle in a tick with `keys` held
        (s0.ldh line 8 is `held.up`'s branch, line 9 `held.down`'s). Net
        position cannot tell neither from Up-then-Down, which cancel."""
        m = interp.Machine(programs.PROGRAMS["s0"], script_of([set(), keys]))
        m.tick()
        m.record()
        m.tick()
        return [at for path, at in m.record()["wrote"] if path.startswith("actors.Paddle")]

    def test_up_down_runs_neither_branch(self):
        self.assertEqual(self.paddle_writes({"up", "down"}), [])
        self.assertEqual(self.paddle_writes({"up"}), ["@L8"])   # a lone direction still moves it


class KeysOpposing(unittest.TestCase):
    def test_lists_ticks_and_pairs(self):
        s = script_of([{"up"}, {"up", "down"}, {"left", "right", "a"}, {"down"}])
        self.assertEqual(interp.opposing_ticks(s, 4), [(1, "up+down"), (2, "left+right")])

    def test_clean_script_has_none(self):
        self.assertEqual(interp.opposing_ticks(programs.SCRIPTS["s0-mash2"], 600), [])

    def test_s0_mash_holds_up_down(self):
        got = interp.opposing_ticks(programs.SCRIPTS["s0-mash"], 600)
        self.assertTrue(got and all(p == "up+down" for _, p in got))

    def cli(self, *extra):
        with tempfile.TemporaryDirectory() as d:
            return subprocess.run([sys.executable, "-B", "-I", os.path.join(HERE, "interp.py"),
                                   "s0", "s0-mash", "10", os.path.join(d, "t.jsonl"), *extra],
                                  capture_output=True, text=True)

    def test_cli_refuses_opposing_script(self):
        p = self.cli()
        self.assertEqual(p.returncode, 2, p.stdout + p.stderr)
        self.assertIn("D-KEYS-OPPOSING", p.stderr)

    def test_cli_runs_it_when_allowed(self):
        p = self.cli("--allow-opposing")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertIn("D-KEYS-OPPOSING", p.stderr)   # still reported, as a warning


if __name__ == "__main__":
    unittest.main()
