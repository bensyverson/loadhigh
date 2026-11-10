"""Tests for ldh_grammar_check.py: rulings ▸ Twenty-eighth round, as
crates/ldh-syntax/tests/twenty_eighth_round.rs pins them for the Rust parser.

`x is Fire` is D-BARE-MEMBER at the name (1, open question 35); one leading byte-order mark
is accepted silently (3); a reserved word never ends an operand, so a `.` after one starts an
implicit member, and `...` is D-RANGE-SPELLING (5, open question 36); `struct` at an item's
start is D-RECORD-SPELLING (10). D-SYNTAX messages escape every non-printing character.

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402

UNION = "union Action { Fight(target: u8), Fire, Heal(target: u8), Run }\n"
BOM = "\ufeff"


class TwentyEighthRound(unittest.TestCase):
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

    # ---- `x is Fire` (ruling 1) ---------------------------------------------

    def test_is_with_a_bare_name_is_bare_member_at_the_name(self):
        err = self.bad(UNION + "fn f(a: Action) -> bool {\n  return a is Fire\n}\n", "D-BARE-MEMBER")
        self.assertEqual(err, "3:15: D-BARE-MEMBER: Fire after is names a variant, written .Fire; "
                              "a bare name is never a member or variant")

    def test_is_with_a_bare_name_before_a_block_is_bare_member(self):
        self.bad(UNION + "proc f(a: Action) {\n  if a is Fire { step() }\n}\n", "3:11: D-BARE-MEMBER")

    def test_the_fixed_is_parses(self):
        """Guard: the fix's spelling, and the qualified one."""
        self.ok(UNION + "fn f(a: Action) -> bool {\n  return a is .Fire || a is Action.Fire\n}\n")

    # ---- a reserved word never ends an operand (ruling 5) -------------------

    def test_a_dot_touching_a_reserved_word_starts_a_member(self):
        self.ok("enum E { x, y }\nfn f() -> E {\n  return.x\n}\n")
        self.ok("enum E { x, y }\nproc p(e: E) {\n  if let.x = e { }\n}\n")
        self.ok("enum E { x, y }\nfn f(e: E) -> bool {\n  return e is.x\n}\n")

    def test_a_dot_touching_a_contextual_keyword_is_still_a_field_access(self):
        """Guard: `dialog` is contextual, so the Twenty-third round's named error stands."""
        self.bad("scene S {\n  await dialog.show()\n}\n", "D-KEYWORD-AS-NAME")

    # ---- `...` (ruling 5) ---------------------------------------------------

    def test_three_dots_are_range_spelling(self):
        err = self.bad("proc f(k: u8) {\n  for i in 0...k { step(i) }\n}\n", "D-RANGE-SPELLING")
        self.assertEqual(err, "2:13: D-RANGE-SPELLING: ... is spelled ..= in LoadHigh")

    def test_three_dots_before_a_fraction_are_range_spelling(self):
        self.bad("proc f() {\n  for i in 0...5 { step(i) }\n}\n", "2:13: D-RANGE-SPELLING")

    def test_three_dots_where_no_range_stands_are_range_spelling(self):
        self.bad("proc f() {\n  g(...)\n}\n", "2:5: D-RANGE-SPELLING")

    def test_the_fixed_range_parses(self):
        """Guard."""
        self.ok("proc f(k: u8) {\n  for i in 0..=k { step(i) }\n}\n")

    # ---- `struct` (ruling 10) -----------------------------------------------

    def test_struct_at_an_item_start_is_record_spelling(self):
        err = self.bad("struct Stats { hp: u8, atk: u8 }\n", "D-RECORD-SPELLING")
        self.assertEqual(err, "1:1: D-RECORD-SPELLING: struct is not a declaration in LoadHigh; "
                              "write record Stats")

    def test_struct_after_another_item_is_record_spelling(self):
        self.bad("let X: u8 = 1\nstruct Stats { hp: u8 }\n", "2:1: D-RECORD-SPELLING")

    def test_struct_is_not_reserved(self):
        self.ok("proc f() {\n  let struct = 3\n  step(struct)\n}\n")
        self.ok("record R { struct: u8 }\n")

    def test_struct_not_followed_by_a_name_is_a_plain_syntax_error(self):
        self.bad("struct = 3\n", "D-SYNTAX")

    # ---- a contextual keyword no rule takes where it stands is a name -------

    def test_a_contextual_keyword_as_a_table_cell_is_a_name(self):
        """Leaf uqoIRB: Lark lexed `at` after a cell as the keyword (the state after a
        literal takes `at` elsewhere, `text "x" at (1, 1)`), so the row was refused, while
        ldh-syntax reads it as a name, as 02 ▸ Lexical rules says (seed 11, --n 20000)."""
        table = "record S { hp: u8, atk: u8 }\ntable foes: S (hp, atk) {\n"
        self.ok(table + "  SLIME: 12 at 2\n}\n")
        self.ok(table + "  SLIME: 12 at\n  BAT: 9 6\n}\n")

    def test_a_contextual_keyword_that_begins_something_still_wins(self):
        """Guard: where the keyword may stand, it is read so (D-KEYWORD-AS-NAME)."""
        self.bad("actor A 8x8 {\n  on press a {\n    anim = 3\n  }\n}\n", "D-KEYWORD-AS-NAME")

    # ---- a leading byte-order mark (ruling 3) -------------------------------

    def test_one_leading_byte_order_mark_is_accepted_silently(self):
        self.ok(BOM + "let X: u8 = 1\n")

    def test_columns_on_the_first_line_do_not_count_the_mark(self):
        self.bad(BOM + "let = 1\n", "1:5: D-SYNTAX")

    def test_a_mark_anywhere_else_is_a_syntax_error_printed_as_an_escape(self):
        err = self.bad("let X: u8 = 1\n" + BOM + "let Y: u8 = 2\n", "D-SYNTAX")
        self.assertIn("`\\u{feff}`", err)
        self.assertNotIn(BOM, err)

    def test_a_second_leading_mark_is_an_error(self):
        self.bad(BOM + BOM + "let X: u8 = 1\n", "D-SYNTAX")

    def test_syntax_messages_escape_every_non_printing_character(self):
        for ch, shown in [("\0", "\\u{0}"), ("\x07", "\\u{7}"), ("\u200b", "\\u{200b}"),
                          ("\xa0", "\\u{a0}"), ("\r", "\\r")]:
            with self.subTest(ch=ch):
                err = self.bad(f"let X: u8 = 1{ch}2\n", "D-SYNTAX")
                self.assertIn(f"`{shown}`", err)
                self.assertNotIn(ch, err)

    def test_escape_shows_printing_text_as_written(self):
        self.assertEqual(gc.escape_text("a\u00e9b"), "a\u00e9b")
        self.assertEqual(gc.escape_text("\t\n"), "\\t\\n")


if __name__ == "__main__":
    unittest.main()
