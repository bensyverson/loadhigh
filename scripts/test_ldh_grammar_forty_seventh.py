"""Tests for ldh_grammar_check.py: rulings ▸ Forty-seventh round 8, 9 and 13, as
crates/ldh-syntax/tests/it/forty_seventh_round.rs pins them for the Rust parser.

An `if` condition, an `else if` condition and a `guard` condition are lists of clauses
separated by commas, each `let b` (unwrap the optional `b` under its own name), `let x = e`
(bind an optional's value; `e` may be a spawn) or a bool expression. A chain of plain tests
means `&&`. `guard <clauses> else { … }` is the early exit, and `guard` is reserved. A
trailing comma before the block (or before `else`) is refused, as Swift refuses it.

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


class FortySeventhRound(unittest.TestCase):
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

    def conds(self, code):
        """The number of clauses in each condition, in source order."""
        tree = self.parser.parse(code)
        return [len(c.children) for c in tree.find_data("cond")]

    # ---- if let b ----------------------------------------------------------

    def test_if_let_unwraps_a_name_in_place(self):
        code = body("if let b { b.hp = 1 }")
        self.ok(code)
        self.assertEqual(self.conds(code), [1])
        self.assertEqual(sum(1 for _ in self.parser.parse(code).find_data("let_unwrap")), 1)

    def test_if_let_unwrap_takes_an_else(self):
        self.ok(body("if let b { x = 1 } else { x = 2 }"))

    def test_the_bind_form_still_parses(self):
        self.ok(body("if let s = b { x = 1 } else { x = 2 }"))

    def test_the_bind_form_still_takes_a_spawn(self):
        self.ok(body("if let k = spawn K in ks { x = 1 }"))

    def test_let_else_still_parses(self):
        self.ok(body("let x = f() else { return }"))

    def test_an_unwrap_takes_a_name_not_a_path(self):
        self.bad(body("if let b.c { x = 1 }"), "D-SYNTAX", at="2:14:")

    def test_if_let_with_nothing_is_refused(self):
        self.bad(body("if let { x = 1 }"), "D-SYNTAX", at="2:10:")

    # ---- chains ------------------------------------------------------------

    def test_a_chain_mixes_the_three_clauses(self):
        code = body("if let b, b.hp < 3, let target = nearest(b) { x = 1 } else { x = 2 }")
        self.ok(code)
        self.assertEqual(self.conds(code), [3])

    def test_a_chain_of_plain_tests_is_allowed(self):
        code = body("if a, b { x = 1 }")
        self.ok(code)
        self.assertEqual(self.conds(code), [2])

    def test_commas_in_a_call_or_a_tuple_belong_to_the_expression(self):
        code = body("if f(a, b), (c, d) == e, [g, h][0] { x = 1 }")
        self.ok(code)
        self.assertEqual(self.conds(code), [3])

    def test_a_bind_clause_ends_at_its_comma(self):
        code = body("if let x = a, b { x = 1 }")
        self.ok(code)
        self.assertEqual(self.conds(code), [2])

    def test_a_spawn_may_be_bound_mid_chain(self):
        code = body("if a, let k = spawn K(hp: 1) in ks, k.hp > 0 { x = 1 }")
        self.ok(code)
        self.assertEqual(self.conds(code), [3])

    def test_else_if_takes_a_chain(self):
        code = body("if a { x = 1 } else if let b, b > 1 { x = 2 } else if let c = d { x = 3 } else { x = 4 }")
        self.ok(code)
        self.assertEqual(self.conds(code), [1, 2, 1])

    def test_the_bind_form_takes_else_if(self):
        self.ok(body("if let s = b { x = 1 } else if c { x = 2 }"))

    def test_a_chain_may_wrap_after_a_comma(self):
        code = "proc p() {\n  if let b,\n     b < 3 {\n    x = 1\n  }\n}\n"
        self.ok(code)
        self.assertEqual(self.conds(code), [2])

    def test_a_trailing_comma_is_refused(self):
        self.bad(body("if a, { x = 1 }"), "D-SYNTAX", at="2:9:")

    def test_a_trailing_comma_after_a_long_chain_is_refused(self):
        self.bad(body("if a, b, { x = 1 }"), "D-SYNTAX", at="2:12:")

    def test_a_leading_comma_is_refused(self):
        self.bad(body("if , a { x = 1 }"), "D-SYNTAX", at="2:6:")

    def test_a_chain_is_not_an_expression(self):
        """Guard: an `if` expression's condition is one expression."""
        self.bad(body("x = if a, b { 1 } else { 2 }"), "D-SYNTAX", at="2:11:")

    # ---- guard -------------------------------------------------------------

    def test_guard_unwraps_and_tests(self):
        code = body("guard let b, b < 3 else { return }")
        self.ok(code)
        self.assertEqual(self.conds(code), [2])
        self.assertEqual(sum(1 for _ in self.parser.parse(code).find_data("guard_stmt")), 1)

    def test_guard_takes_a_plain_test(self):
        self.ok(body("guard a else { return }"))

    def test_guard_binds(self):
        self.ok(body("guard let x = f(), let k = spawn K in ks else { return }"))

    def test_a_guard_runs_on_into_the_rest_of_its_block(self):
        self.ok("proc p() {\n  guard let b else { return }\n  b.hp = 1\n}\n")

    def test_guard_needs_its_else(self):
        self.bad(body("guard let b { x = 1 }"), "D-SYNTAX", at="2:15:")

    def test_guard_needs_a_condition(self):
        self.bad(body("guard else { return }"), "D-RESERVED-NAME", at="2:9:")

    def test_guard_refuses_a_trailing_comma(self):
        self.bad(body("guard a, else { return }"), "D-RESERVED-NAME", at="2:12:")

    def test_guard_is_reserved(self):
        self.bad(body("var guard = 1"), "D-RESERVED-NAME", at="2:7:")

    def test_guard_is_reserved_as_an_item_name(self):
        self.bad("proc guard() {\n}\n", "D-RESERVED-NAME", at="1:6:")

    def test_guard_is_a_statement_not_an_expression(self):
        self.bad(body("x = guard a else { return }"), "D-RESERVED-NAME", at="2:7:")

    def test_guard_as_an_arm_body_is_a_statement_in_an_arm(self):
        self.bad(body("match a {\n    1 => guard a else { return }\n  }"), "D-STATEMENT-IN-ARM",
                 at="3:10:")


if __name__ == "__main__":
    unittest.main()
