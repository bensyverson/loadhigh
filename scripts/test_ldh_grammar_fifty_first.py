"""Tests for ldh_grammar_check.py: rulings ▸ Fifty-first round 12 and 16 (optional
chaining, project/2026-11-11-optional-chaining-design.md ▸ P1), as
crates/ldh-syntax/tests/it/fifty_first_round.rs pins them for the Rust parser.

`?.` is one token, taken after a postfix expression and followed by a name (`b?.vx`,
`bs[0]?.pos.y`, `a?.target?.hp`); the ordinary postfix operators go on after it. `?`
still marks an optional type. `??` is a binary operator, right-associative, below
`.. ..=` and above the comparisons; an operand of it that is an unparenthesized
arithmetic, shift or bitwise expression is refused, the message showing both readings.
A chain may be assigned to, compound-assigned to, and called as a statement.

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


class FiftyFirstRound(unittest.TestCase):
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
        tree = self.parser.parse(body("x = " + expr))
        assign = next(tree.find_data("assign"))
        rhs = assign.children[-1]
        return shape(rhs.children[0])

    # ---- ?. ----------------------------------------------------------------

    def test_a_chain_reads_a_field(self):
        self.ok(body("x = b?.vx"))
        self.assertEqual(self.value("b?.vx"), ("opt_field", "b", "?.", "vx"))

    def test_postfix_operators_go_on_after_a_chain(self):
        self.ok(body("x = bs[0]?.pos.y"))
        self.assertEqual(self.value("bs[0]?.pos.y")[0], "postfix")

    def test_a_chain_chains(self):
        self.ok(body("x = a?.target?.hp"))
        self.assertEqual(self.value("a?.target?.hp"),
                         ("opt_field", ("opt_field", "a", "?.", "target"), "?.", "hp"))

    def test_a_call_through_a_chain_is_an_expression(self):
        self.ok(body("x = b?.hist.pop()"))

    def test_a_call_through_a_chain_is_a_statement(self):
        self.ok(body("b?.hist.push(3)"))

    def test_a_chain_may_be_assigned(self):
        self.ok(body("walkers[0]?.squashed = true"))

    def test_a_chain_may_be_compound_assigned(self):
        self.ok(body("w?.hp -= 1"))
        self.ok(body("b?.pos.x +|= 2"))

    def test_a_test_sets_and_expects_through_a_chain(self):
        self.ok('test t "x" {\n  set walkers[0]?.pos = (64, 120)\n  expect paddles[0]?.pos.y == 8\n}\n')

    def test_if_let_takes_a_chain(self):
        self.ok(body("if let y = paddles[0]?.pos.y { x = y }"))

    def test_a_space_before_the_chain_is_allowed(self):
        self.ok(body("x = b ?.vx"))

    def test_a_chain_needs_a_name_after_it(self):
        self.bad(body("x = b?.(1)"), "D-SYNTAX")
        self.bad(body("x = b?.[0]"), "D-SYNTAX")
        self.bad(body("x = b?."), "D-SYNTAX")

    def test_there_is_no_optional_subscript(self):
        self.bad(body("x = b?[0]"), "D-SYNTAX")

    def test_a_space_inside_the_token_breaks_it(self):
        self.bad(body("x = b?. vx"), "D-SYNTAX")

    def test_a_reserved_word_is_no_field_after_a_chain(self):
        self.bad(body("x = b?.map"), "map")

    def test_an_optional_type_still_parses(self):
        self.ok("proc f(b: Ball?) {\n  var c: Ball? = none\n}\n")

    def test_a_chain_in_a_template_hole(self):
        self.ok(body('text "{b?.hp ?? 0}" at (0, 0)'))

    # ---- ?? ----------------------------------------------------------------

    def test_coalesce_is_right_associative(self):
        self.ok(body("x = a ?? b ?? c"))
        self.assertEqual(self.value("a ?? b ?? c"), ("coal_expr", "a", ("coal_expr", "b", "c")))

    def test_coalesce_binds_above_the_comparisons(self):
        self.ok(body("x = p?.hp ?? 0 == 3"))
        self.assertEqual(self.value("p?.hp ?? 0 == 3")[:2][0], "cmp_expr")
        self.assertEqual(self.value("p?.hp ?? 0 == 3")[1][0], "coal_expr")

    def test_coalesce_binds_below_a_range(self):
        self.assertEqual(self.value("a ?? 0..3")[0], "coal_expr")

    def test_parenthesized_arithmetic_is_allowed_on_either_side(self):
        self.ok(body("x = p?.hp ?? (0 + 1)"))
        self.ok(body("x = (p?.hp ?? 0) + 1"))
        self.ok(body("x = (a + 1) ?? 0"))

    def test_a_cast_binds_tighter(self):
        self.ok(body("x = x ?? 0 as u8"))

    def test_a_unary_operand_is_fine(self):
        self.ok(body("x = x ?? -1"))
        self.ok(body("x = x ?? ~1"))

    def test_an_implicit_member_may_follow(self):
        self.ok(body("d = b?.facing ?? .down"))

    def test_a_line_may_break_after_coalesce(self):
        self.ok(body("x = a ??\n    0"))

    def test_arithmetic_on_the_right_is_refused_showing_both_readings(self):
        err = self.bad(body("x = p?.hp ?? 0 + 1"), "D-SYNTAX", at="2:18:")
        self.assertIn("p?.hp ?? (0 + 1)", err)
        self.assertIn("(p?.hp ?? 0) + 1", err)

    def test_arithmetic_on_the_left_is_refused_showing_both_readings(self):
        err = self.bad(body("x = a + 1 ?? 0"), "D-SYNTAX", at="2:13:")
        self.assertIn("(a + 1) ?? 0", err)
        self.assertIn("a + (1 ?? 0)", err)

    def test_every_arithmetic_shift_and_bitwise_operator_is_refused(self):
        for op in ("+", "-", "+|", "-|", "*", "/", "%", "<<", ">>", "&", "^", "|"):
            with self.subTest(op=op):
                self.bad(body(f"x = a ?? b {op} c"), "D-SYNTAX", at="2:14:")
                self.bad(body(f"x = b {op} c ?? a"), "D-SYNTAX")

    def test_the_first_operator_of_the_right_operand_is_named(self):
        err = self.bad(body("x = a ?? b * 2 + c"), "D-SYNTAX", at="2:14:")
        self.assertIn("(a ?? b) * 2 + c", err)

    def test_a_middle_operand_is_a_left_operand(self):
        self.bad(body("x = a ?? b * 2 ?? c"), "D-SYNTAX", at="2:18:")

    def test_a_unary_operand_keeps_its_operator_in_both_readings(self):
        # review rv31 F10: the readings match ldh-syntax's text.
        err = self.bad(body("x = a ?? -b + 1"), "D-SYNTAX", at="2:15:")
        self.assertIn("a ?? (-b + 1) or (a ?? -b) + 1", err)
        err = self.bad(body("x = -a + 1 ?? b"), "D-SYNTAX", at="2:14:")
        self.assertIn("(-a + 1) ?? b or -a + (1 ?? b)", err)
        err = self.bad(body("x = ~a - 1 ?? -b"), "D-SYNTAX", at="2:14:")
        self.assertIn("(~a - 1) ?? -b or ~a - (1 ?? -b)", err)

    def test_arithmetic_in_a_template_hole_is_refused(self):
        self.bad(body('text "{b?.hp ?? 0 + 1}" at (0, 0)'), "b?.hp ?? (0 + 1)")


if __name__ == "__main__":
    unittest.main()
