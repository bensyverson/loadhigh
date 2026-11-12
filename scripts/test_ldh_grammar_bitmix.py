"""Tests for ldh_grammar_check.py: rulings ▸ Fifty-second round 6 (question 390 (a)), as
crates/ldh-syntax/tests/it/bitmix.rs pins them for the Rust parser.

`&`, `^` and `|` share one level and associate left; an unparenthesized mix of two
different ones (`a & b | c`) is D-SYNTAX at the first operator that differs from those
before it, the message showing both readings. A chain of one operator, and a mix whose
operands are parenthesized, are fine.

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402


def body(stmt):
    """`stmt` as the one statement of a proc: it starts at 2:3."""
    return "proc p() {\n  " + stmt + "\n}\n"


class BitMix(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        self.assertIsNone(gc.check_code(self.parser, code), code)

    def bad(self, code, want, at=None):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err, code)
        self.assertIn(want, err)
        if at is not None:
            self.assertTrue(err.startswith(at), err)
        return err

    def test_a_chain_of_one_operator_is_fine(self):
        for op in ("&", "^", "|"):
            with self.subTest(op=op):
                self.ok(body(f"x = a {op} b {op} c"))

    def test_parenthesized_mixes_are_fine(self):
        self.ok(body("x = (a & b) | c"))
        self.ok(body("x = a & (b | c)"))
        self.ok(body("x = (a ^ b) & (c | d)"))

    def test_a_mix_is_refused_showing_both_readings(self):
        err = self.bad(body("x = a & b | c"), "D-SYNTAX", at="2:13:")
        self.assertIn("unexpected `|`", err)
        self.assertIn("(a & b) | c", err)
        self.assertIn("a & (b | c)", err)

    def test_every_pair_of_different_operators_is_refused(self):
        for first in ("&", "^", "|"):
            for second in ("&", "^", "|"):
                if first != second:
                    with self.subTest(first=first, second=second):
                        self.bad(body(f"x = a {first} b {second} c"), "D-SYNTAX", at="2:13:")

    def test_the_first_operator_that_differs_is_named(self):
        err = self.bad(body("x = a & b & c | d ^ e"), "D-SYNTAX", at="2:17:")
        self.assertIn("(a & b & c) | d", err)
        self.assertIn("a & b & (c | d)", err)

    def test_operands_of_tighter_operators_are_whole(self):
        err = self.bad(body("x = a << 1 & b + 2 | c"), "D-SYNTAX", at="2:22:")
        self.assertIn("(a << 1 & b + 2) | c", err)
        self.assertIn("a << 1 & (b + 2 | c)", err)

    def test_a_leading_complement_or_minus_stays_with_its_operand(self):
        # Review rv33 F6: ldh.lark's unary drops its operator's token, so the
        # readings once dropped a leading `~`, as ldh-syntax does not.
        err = self.bad(body("x = ~a & b | c"), "D-SYNTAX")
        self.assertIn("(~a & b) | c", err)
        self.assertIn("~a & (b | c)", err)
        err = self.bad(body("x = a & b | -c"), "D-SYNTAX")
        self.assertIn("(a & b) | -c", err)

    def test_a_mix_inside_parentheses_is_refused(self):
        self.bad(body("x = (a | b & c) + 1"), "D-SYNTAX", at="2:14:")

    def test_a_mix_in_a_condition_and_a_template_hole_is_refused(self):
        self.bad(body("if a & b ^ c > 0 {\n  }"), "D-SYNTAX")
        self.bad(body('text "{a | b & c}" at (0, 0)'), "a | (b & c)")


if __name__ == "__main__":
    unittest.main()
