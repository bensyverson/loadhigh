"""Tests for ldh_grammar_check.py: leaf gXo9PK (1), as
crates/ldh-syntax/tests/arm_statement.rs pins it for the Rust parser.

A statement written as a match arm's body (`.bare => return false`) is D-STATEMENT-IN-ARM
at the statement's first word, which says an arm's body is an expression or a block; it was
D-RESERVED-NAME, "rename it", which misled an agent.

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402


def arms(body):
    return ("enum Look { bare, wide }\nfn f(l: Look) -> bool {\n  match l {\n"
            + body + "  }\n}\n")


class ArmStatement(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def test_a_return_as_an_arms_body_is_a_statement_in_an_arm(self):
        err = gc.check_code(self.parser, arms("    .bare => return false\n    .wide => true\n"))
        self.assertIsNotNone(err)
        self.assertIn("4:14: D-STATEMENT-IN-ARM: return starts a statement", err)
        self.assertIn("{ return … }", err)

    def test_a_break_as_an_arms_body_is_a_statement_in_an_arm(self):
        err = gc.check_code(self.parser, arms("    .bare => break\n    .wide => true\n"))
        self.assertIsNotNone(err)
        self.assertIn("D-STATEMENT-IN-ARM: break starts a statement", err)

    def test_a_block_or_an_expression_as_an_arms_body_is_clean(self):
        self.assertIsNone(gc.check_code(
            self.parser, arms("    .bare => { return false }\n    .wide => true\n")))

    def test_a_reserved_word_as_a_name_is_still_a_reserved_name(self):
        err = gc.check_code(self.parser, "proc p() {\n  var return = 1\n}\n")
        self.assertIsNotNone(err)
        self.assertIn("D-RESERVED-NAME", err)


def looped(body):
    return ("proc p(x: u8, y: u8) {\n  loop {\n    match x {\n" + body
            + "      _ => {}\n    }\n  }\n}\n")


IF_ARM = ("starts a statement; an if standing as a match arm's body is an expression, and "
          "its branches are values; make the arm a block: => { if … { ")


class StatementInAnArmsIf(unittest.TestCase):
    """The builder's choice awaiting Ben (open question 114, option b): a statement-only
    word as a branch's value of an if expression that is an arm's whole body, as
    crates/ldh-syntax/tests/arm_statement.rs pins it."""

    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def check(self, body):
        return gc.check_code(self.parser, looped(body))

    def test_a_break_in_the_then_branch(self):
        self.assertEqual(self.check("      2 => if y > 1 { break }\n"),
                         f"4:23: D-STATEMENT-IN-ARM: break {IF_ARM}break … }} }}")

    def test_a_statement_in_an_else_branch_or_an_else_if(self):
        self.assertEqual(self.check("      2 => if y > 1 { 1 } else { return }\n"),
                         f"4:34: D-STATEMENT-IN-ARM: return {IF_ARM}return … }} }}")
        self.assertEqual(
            self.check("      2 => if y > 1 { 1 } else if y > 2 { break } else { 2 }\n"),
            f"4:43: D-STATEMENT-IN-ARM: break {IF_ARM}break … }} }}")

    def test_a_statement_on_the_next_line_of_the_branch(self):
        self.assertEqual(self.check("      2 => if y > 1 {\n        break\n      }\n"),
                         f"5:9: D-STATEMENT-IN-ARM: break {IF_ARM}break … }} }}")

    def test_an_if_with_values_or_an_if_statement_in_a_block_is_clean(self):
        for body in ["      2 => if y > 1 { 1 } else { 2 }\n",
                     "      2 => { if y > 1 { break } }\n",
                     "      2 => {\n        if y > 1 {\n          break\n        }\n      }\n"]:
            self.assertIsNone(self.check(body), body)

    def test_an_if_that_is_not_the_arms_whole_body_is_still_a_reserved_name(self):
        for body in ["      2 => f(if y > 1 { break } else { 1 })\n",
                     "      2 => if y > 1 { if y > 2 { break } else { 1 } } else { 2 }\n"]:
            self.assertIn("D-RESERVED-NAME", self.check(body), body)
        err = gc.check_code(self.parser, "proc p() {\n  let v = if true { break } else { 1 }\n}\n")
        self.assertIn("D-RESERVED-NAME", err)


if __name__ == "__main__":
    unittest.main()
