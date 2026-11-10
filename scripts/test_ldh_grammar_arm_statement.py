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


if __name__ == "__main__":
    unittest.main()
