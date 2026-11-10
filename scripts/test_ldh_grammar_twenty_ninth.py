"""Tests for ldh_grammar_check.py: rulings ▸ Twenty-ninth round, syntax side, as
crates/ldh-syntax/tests/twenty_ninth_round.rs pins them for the Rust parser.

A table row's cell may be `.member` (1, open question 40); the test statement that loads a
save is `sav "file"`, and `sram "file"` in a test is D-SAV-SPELLING (6, open question 56).

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402

FOES = ("enum Dir { up, down, left, right }\nrecord Foe { hp: u8, facing: Dir }\n"
        "table foes: Foe (hp, facing) {\n")


def test_block(stmt):
    return 'scene Title {\n}\ntest t "loads" in Title {\n  ' + stmt + "\n}\n"


class TwentyNinthRound(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def ok(self, code):
        self.assertIsNone(gc.check_code(self.parser, code), code)

    def bad(self, code, want):
        err = gc.check_code(self.parser, code)
        self.assertIsNotNone(err, code)
        self.assertIn(want, err)
        return err

    # ---- `.member` in a table cell (ruling 1) -------------------------------

    def test_a_cell_may_be_an_implicit_member(self):
        self.ok(FOES + "  SLIME: 12 .left\n  BAT: 3 .up\n}\n")

    def test_an_implicit_member_cell_stands_in_a_parenthesized_cell(self):
        self.ok(FOES + "  SLIME: 12 (.left)\n}\n")

    def test_a_dot_touching_the_cell_before_is_still_a_field_access(self):
        """Guard (open question 36): `12.left` is not a number then a member."""
        self.bad(FOES + "  SLIME: 12.left\n}\n", "D-SYNTAX")

    def test_a_dot_with_no_name_in_a_cell_is_refused(self):
        """Guard."""
        self.bad(FOES + "  SLIME: 12 .\n}\n", "D-SYNTAX")

    # ---- `sav "file"` (ruling 6) --------------------------------------------

    def test_sav_loads_a_save_in_a_test(self):
        self.ok(test_block('sav "fixtures/one.sav"'))

    def test_sram_in_a_test_is_sav_spelling_at_the_word(self):
        err = self.bad(test_block('sram "fixtures/one.sav"'), "D-SAV-SPELLING")
        self.assertTrue(err.startswith("4:3:"), err)
        self.assertIn("sram is spelled sav in a test", err)

    def test_sav_is_an_ordinary_name_outside_a_test(self):
        self.ok("proc p() {\n  let sav = 3\n  let sram = sav\n}\n")

    def test_sram_as_a_name_in_a_test_is_not_a_slip(self):
        """Guard: `sram` is no longer a test word, so it may be assigned in a test."""
        self.ok(test_block("set sram = 1"))

    def test_sav_written_as_a_name_in_a_test_is_keyword_as_name(self):
        self.bad(test_block("sav = 1"), "D-KEYWORD-AS-NAME")

    def test_sram_outside_a_test_is_a_plain_syntax_error(self):
        """Guard: only a test statement can be misspelled."""
        self.bad('proc p() {\n  sram "x.sav"\n}\n', "D-SYNTAX")


if __name__ == "__main__":
    unittest.main()
