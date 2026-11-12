"""Tests for ldh_grammar_check.py: rulings ▸ Fifty-second round 1 (question 384; plan
project/2026-11-11-hard-line-plan.md), as crates/ldh-syntax/tests/it/fifty_second_round.rs
pins them for the Rust parser.

The wrapping operators `+%`, `-%` and `*%`, a wrap meant on purpose, are one token each
and bind as their plain operators do, as `+|` binds with `+`; their compound forms are
`+%=`, `-%=` and `*%=`. The remainder `%` and `%=` are unchanged, and `a +% b` never
reads as `a + %b`.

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


def shape(t):
    """A tree as nested tuples of rule names and token texts, for comparing shapes."""
    if not hasattr(t, "data"):
        return str(t)
    return (str(t.data),) + tuple(shape(c) for c in t.children)


class FiftySecondRound(unittest.TestCase):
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

    def value(self, expr):
        """The shape of `expr` as the value of `x = …` in a proc."""
        self.ok(body("x = " + expr))
        tree = self.parser.parse(body("x = " + expr))
        assign = next(tree.find_data("assign"))
        rhs = assign.children[-1]
        return shape(rhs.children[0])

    def assign_op(self, stmt):
        """The assignment operator's text in `stmt`."""
        code = body(stmt)
        self.ok(code)
        op = next(self.parser.parse(code).find_data("assign_op"))
        return code[op.meta.start_pos:op.meta.end_pos]

    # ---- precedence --------------------------------------------------------

    def test_each_binds_as_its_plain_operator(self):
        self.assertEqual(self.value("a +% b"), ("add_expr", "a", "+%", "b"))
        self.assertEqual(self.value("a -% b"), ("add_expr", "a", "-%", "b"))
        self.assertEqual(self.value("a *% b"), ("mul_expr", "a", "*%", "b"))
        self.assertEqual(self.value("a +% b * c"),
                         ("add_expr", "a", "+%", ("mul_expr", "b", "c")))
        self.assertEqual(self.value("a *% b + c"),
                         ("add_expr", ("mul_expr", "a", "*%", "b"), "c"))
        self.assertEqual(self.value("a + b -% c"),
                         ("add_expr", ("add_expr", "a", "b"), "-%", "c"))
        self.assertEqual(self.value("a % b *% c"),
                         ("mul_expr", ("mul_expr", "a", "b"), "*%", "c"))
        self.assertEqual(self.value("a +% b << 1"),
                         ("shift_expr", ("add_expr", "a", "+%", "b"), ("literal", "1")))

    def test_a_wrap_needs_no_spaces(self):
        self.assertEqual(self.value("a+%b"), ("add_expr", "a", "+%", "b"))
        self.assertEqual(self.value("a +%b"), ("add_expr", "a", "+%", "b"))
        self.assertEqual(self.value("a*%b"), ("mul_expr", "a", "*%", "b"))

    def test_the_remainder_is_unchanged(self):
        self.assertEqual(self.value("a % b"), ("mul_expr", "a", "b"))
        self.assertEqual(self.value("a%b"), ("mul_expr", "a", "b"))
        self.assertEqual(self.assign_op("x %= y"), "%=")

    def test_a_negative_operand_follows_a_wrap(self):
        self.ok(body("x = a +% -b"))
        self.ok(body("x = a*%-1"))

    def test_a_line_ending_in_a_wrap_continues(self):
        self.assertEqual(self.value("a +%\n    b"), ("add_expr", "a", "+%", "b"))
        self.assertEqual(self.value("a *%\n    b"), ("mul_expr", "a", "*%", "b"))
        self.ok(body("x +%=\n    1"))

    def test_a_line_starting_with_a_wrap_is_refused(self):
        self.bad(body("x = a\n  +% b"), "D-SYNTAX", at="3:3:")

    # ---- compound assignment -----------------------------------------------

    def test_each_compound_form(self):
        self.assertEqual(self.assign_op("x +%= 1"), "+%=")
        self.assertEqual(self.assign_op("x -%= y"), "-%=")
        self.assertEqual(self.assign_op("x *%= 2"), "*%=")
        self.assertEqual(self.assign_op("v.x +%= 1"), "+%=")
        self.assertEqual(self.assign_op("x+%=1"), "+%=")

    # ---- ?? ----------------------------------------------------------------

    def test_a_wrap_beside_a_default_needs_parentheses(self):
        for op in ("+%", "-%", "*%"):
            self.bad(body(f"x = a ?? b {op} c"), f"a ?? (b {op} c)", at="2:14:")
            self.bad(body(f"x = b {op} c ?? a"), f"(b {op} c) ?? a")
        self.ok(body("x = a ?? (b +% c)"))


if __name__ == "__main__":
    unittest.main()
