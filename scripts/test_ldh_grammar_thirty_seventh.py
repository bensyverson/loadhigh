"""Tests for ldh_grammar_check.py: rulings ▸ Thirty-seventh round 1 to 3, syntax side, as
crates/ldh-syntax/tests/thirty_seventh_round.rs pins them for the Rust parser.

`goto X seamless fade N` (04 §7 ▸ Tile data under `seamless`): `fade` and an integer may
follow `seamless`, and nothing else takes them; `goto X fade N` is D-SYNTAX (open question
94). A sprite's parts (04 §7 ▸ Sprite parts): after the frame list and before the
animations (on the frame list's line until the thirty-ninth round, which allows a break
before each; test_ldh_grammar_thirty_ninth.py), `part NAME (variants)` for the first part, which takes
no `from`, and `part NAME from "file" (variants)` for every later part, which needs one (02 ▸
Revision 23; 09 ▸ Sprite parts). `part` is contextual: a keyword only there, a name
elsewhere. What a part may be named is ldh-check's rule (D-PART-NAME-TAKEN), not the
grammar's.

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402


def proc(stmt):
    return "proc p() {\n  " + stmt + "\n}\n"


LEAD = 'sprite lead 32x32 from "pulse.png" (rest, sing)'


class ThirtySeventhRound(unittest.TestCase):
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

    # ---- `goto X seamless fade N` -------------------------------------------

    def test_a_seamless_goto_may_fade(self):
        self.ok(proc("goto Options seamless fade 4"))

    def test_a_seamless_goto_without_fade_still_parses(self):
        """Guard."""
        self.ok(proc("goto Options seamless") + proc("goto Options"))

    def test_fade_without_seamless_is_refused(self):
        self.bad(proc("goto Options fade 4"), "D-SYNTAX", at="2:16:")

    def test_fade_before_seamless_is_refused(self):
        self.bad(proc("goto Options fade 4 seamless"), "D-SYNTAX", at="2:16:")

    def test_fade_needs_a_count(self):
        self.bad(proc("goto Options seamless fade"), "D-SYNTAX", at="2:29:")

    def test_the_count_is_an_integer_literal(self):
        self.bad(proc("goto Options seamless fade n"), "D-SYNTAX", at="2:30:")

    def test_the_count_cannot_wrap_to_the_next_line(self):
        self.bad(proc("goto Options seamless fade\n  4"), "D-SYNTAX")

    def test_a_faded_goto_may_stand_in_a_handler(self):
        self.ok("scene Stage {\n  on press select { goto Options seamless fade 4 }\n}\n")

    def test_fade_is_still_a_name_elsewhere(self):
        """Guard: `fade` is contextual."""
        self.ok(proc("let fade = 3\n  x = fade + 1"))

    # ---- a sprite's parts ---------------------------------------------------

    def test_a_sprite_may_declare_one_part(self):
        self.ok(LEAD + " part hat (bare, narrow, half, wide)\n")

    def test_later_parts_name_their_sheets(self):
        self.ok(LEAD + ' part who (froggy, mimi) part hat from "hats.png" (bare, wide)'
                ' part trick from "tricks.png" (plain, shades)\n')

    def test_a_part_may_have_one_variant(self):
        self.ok(LEAD + " part who (froggy)\n")

    def test_parts_come_before_the_animations(self):
        self.ok(LEAD + " part hat (bare, wide) {\n  bop: [rest, sing] every 8\n}\n")

    def test_a_sprite_without_a_file_may_have_parts(self):
        self.ok("sprite lead 16x16 (rest) part hat (bare, wide)\n")

    def test_a_sprite_with_an_override_may_have_parts(self):
        self.ok('sprite lead 16x16 from "a.png" dmg "a.dmg.png" (rest) part hat (bare, wide)\n')

    def test_a_variant_list_may_wrap_after_a_comma(self):
        self.ok(LEAD + " part hat (bare,\n  narrow, wide)\n")

    def test_the_first_part_takes_no_file(self):
        self.bad(LEAD + ' part hat from "hats.png" (bare, wide)\n', "D-SYNTAX", at="1:58:")

    def test_a_later_part_needs_a_file(self):
        self.bad(LEAD + " part who (froggy) part hat (bare, wide)\n", "D-SYNTAX", at="1:76:")

    def test_a_part_on_its_own_line_is_accepted(self):
        """Was refused until rulings ▸ Thirty-ninth round 2 (open question 95, option b)
        allowed a break before `part`; test_ldh_grammar_thirty_ninth.py pins it."""
        self.ok(LEAD + "\n  part hat (bare, wide)\n")

    def test_a_part_needs_variants(self):
        self.bad(LEAD + " part hat ()\n", "D-SYNTAX")

    def test_a_part_needs_a_name(self):
        self.bad(LEAD + " part (bare, wide)\n", "D-SYNTAX")

    def test_a_trailing_comma_after_the_variants_is_refused(self):
        """Guard: as in a frame list."""
        self.bad(LEAD + " part hat (bare, wide,)\n", "D-SYNTAX")

    def test_parts_after_the_animations_are_refused(self):
        self.bad(LEAD + " {\n  bop: [rest, sing]\n} part hat (bare, wide)\n", "D-SYNTAX")

    def test_a_reserved_word_as_a_part_is_a_reserved_name(self):
        self.bad(LEAD + " part song (a, b)\n", "D-RESERVED-NAME")

    def test_part_is_a_name_elsewhere(self):
        """Guard: `part` is contextual."""
        self.ok(proc("let part = 3\n  part = part + 1") + "record R { part: u8 }\n"
                "sprite part 8x8 (a)\n")

    def test_a_part_override_pair_is_not_an_override(self):
        """Guard: a later part's name and file are not a target override
        (D-SPRITE-TARGET-TWICE reads the sprite's own words)."""
        self.ok(LEAD + ' part who (a) part dmg from "x.png" (b) part gbc from "y.png" (c)\n')


if __name__ == "__main__":
    unittest.main()
