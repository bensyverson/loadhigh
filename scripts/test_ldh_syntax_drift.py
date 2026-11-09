"""Tests for ldh_syntax_drift.py's sample generator and verdicts (no Lark needed)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import ldh_syntax_drift as drift  # noqa: E402


class Mutants(unittest.TestCase):
    SOURCES = [("a", "proc f() {\n  x = 1 + 2\n}\n"), ("b", "let X = (1, 2)\n")]

    def test_the_sample_is_deterministic_for_a_seed(self):
        self.assertEqual(drift.mutants(self.SOURCES, 50, seed=3), drift.mutants(self.SOURCES, 50, seed=3))
        self.assertNotEqual(drift.mutants(self.SOURCES, 50, seed=3), drift.mutants(self.SOURCES, 50, seed=4))

    def test_every_mutant_differs_from_its_source_and_is_named_for_it(self):
        sources = dict(self.SOURCES)
        cases = drift.mutants(self.SOURCES, 200, seed=1)
        self.assertEqual(len(cases), 200)
        for name, text in cases:
            base = name.split("#")[0]
            self.assertIn(base, sources)
            self.assertNotEqual(text, sources[base])

    def test_the_sample_keeps_the_sources_themselves(self):
        cases = drift.sample(self.SOURCES, 10, seed=1)
        self.assertEqual(cases[:2], self.SOURCES)
        self.assertEqual(len(cases), 12)


class Verdict(unittest.TestCase):
    def test_no_message_accepts(self):
        self.assertIs(drift.accepts(None), True)

    def test_a_check_left_to_ldh_check_accepts(self):
        self.assertIs(drift.accepts("6:5: D-PATTERN-MISSING-PAYLOAD: pattern Heal matches no value"), True)

    def test_any_other_message_rejects(self):
        self.assertIs(drift.accepts("1:5: D-RESERVED-NAME: `loop` is a reserved word; rename it"), False)
        self.assertIs(drift.accepts("1:9: unexpected `=` (UnexpectedToken)"), False)


if __name__ == "__main__":
    unittest.main()
