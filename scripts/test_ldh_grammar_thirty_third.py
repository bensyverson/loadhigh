"""Tests for ldh_grammar_check.py: rulings ▸ Thirty-third round 1 (open question 69), syntax
side, as crates/ldh-syntax/tests/thirty_third_round.rs pins it for the Rust parser.

An array may be written as a rule, `[for NAME in A..B: EXPR]`, wherever an array literal may
stand (02 ▸ Revision 25). The name is one identifier, the range is `A..B` (never `..=`), and
a line break may come before the `]`. Where a rule may stand and what its expression may read
is ldh-check's rule, not the grammar's.

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402


class ThirtyThirdRound(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        self.assertIsNone(gc.check_code(self.parser, code), code)

    def bad(self, code, want, at):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err, code)
        self.assertIn(want, err)
        self.assertTrue(err.startswith(at), err)

    # ---- accepted ---------------------------------------------------------------

    def test_a_top_level_let_may_be_a_rule(self):
        self.ok("let SWAY: i8[1296] = [for i in 0..1296: sway_at(i)]\n")

    def test_a_var_may_be_filled_by_a_rule(self):
        self.ok("var grid: u8[144] = [for i in 0..144: 0]\n")

    def test_the_bounds_may_be_expressions(self):
        self.ok("let T: u8[8] = [for k in N - 8..N: k * 2 + 1]\n")

    def test_a_line_break_may_come_before_the_bracket(self):
        self.ok("let T: u8[4] = [for i in 0..4: f(i)\n]\n")

    def test_a_rule_may_nest_and_stand_as_an_argument(self):
        self.ok("let T: u8[2][2] = [for i in 0..2: [for j in 0..2: i + j]]\n")
        self.ok("proc p() {\n  paint([for i in 0..4: 0])\n}\n")

    def test_a_listed_literal_still_parses(self):
        """Guard."""
        self.ok("let T: u8[3] = [1, 2, 3]\nlet E: u8[0] = []\n")

    # ---- refused ----------------------------------------------------------------

    def test_an_inclusive_range_is_refused(self):
        self.bad("let T: u8[5] = [for i in 0..=4: i]\n", "D-SYNTAX", "1:27:")

    def test_a_rule_without_its_colon_is_refused(self):
        self.bad("let T: u8[4] = [for i in 0..4 i]\n", "D-SYNTAX", "1:31:")

    def test_a_rule_without_in_is_refused(self):
        self.bad("let T: u8[4] = [for i 0..4: i]\n", "D-SYNTAX", "1:23:")

    def test_a_rule_over_an_array_is_refused(self):
        self.bad("let T: u8[4] = [for x in xs: x]\n", "D-SYNTAX", "1:28:")

    def test_a_rule_binds_one_name_not_a_pattern(self):
        self.bad("let T: u8[4] = [for (a, b) in 0..4: a]\n", "D-SYNTAX", "1:21:")

    def test_a_rule_needs_its_expression(self):
        self.bad("let T: u8[4] = [for i in 0..4: ]\n", "D-SYNTAX", "1:32:")


if __name__ == "__main__":
    unittest.main()
