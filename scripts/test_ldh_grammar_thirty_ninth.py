"""Tests for ldh_grammar_check.py: rulings ▸ Thirty-ninth round 2 (open question 95, option
b), as crates/ldh-syntax/tests/thirty_ninth_round.rs pins them for the Rust parser.

A line break is allowed before `part` after a sprite's frame list and between its parts: the
newline rule's one look ahead (02 ▸ Lexical rules). The postlexer drops the TERM when the
next line starts with the word `part` and the last token is the `)` of a sprite's frame list
or part. A `;` there is still a terminator, and a line that starts with `part` anywhere else
is still refused.

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402

LEAD = 'sprite lead 32x32 from "pulse.png" (rest, sing)'


class ThirtyNinthRound(unittest.TestCase):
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

    def parts_and_items(self, code):
        tree = self.parser.parse(code)
        parts = sum(1 for _ in tree.find_data("first_part")) + sum(
            1 for _ in tree.find_data("later_part"))
        items = sum(1 for _ in tree.find_data("sprite"))
        return parts, items

    def test_a_part_may_start_the_line_after_the_frame_list(self):
        code = LEAD + "\n  part hat (bare, wide)\n"
        self.ok(code)
        self.assertEqual(self.parts_and_items(code), (1, 1))

    def test_each_part_may_sit_on_its_own_line(self):
        code = LEAD + ('\n  part hat (bare, wide)\n  part who from "who.png" (froggy, kitty)\n'
                       '  part trick from "tricks.png" (none_, spin)\n')
        self.ok(code)
        self.assertEqual(self.parts_and_items(code), (3, 1))

    def test_a_part_may_follow_another_on_its_line_and_the_next_on_its_own(self):
        code = LEAD + ' part hat (bare, wide)\n  part who from "who.png" (froggy)\n'
        self.ok(code)
        self.assertEqual(self.parts_and_items(code), (2, 1))

    def test_blank_lines_and_comments_may_stand_before_a_part(self):
        code = LEAD + "\n\n  // the hats\n  part hat (bare, wide)\n"
        self.ok(code)
        self.assertEqual(self.parts_and_items(code), (1, 1))

    def test_animations_may_follow_the_last_part_on_its_line(self):
        self.ok(LEAD + "\n  part hat (bare, wide) {\n  bop: [rest, sing]\n}\n")

    def test_the_item_after_a_parted_sprite_is_its_own(self):
        """Guard: the look ahead joins only `part`."""
        code = LEAD + "\n  part hat (bare, wide)\nsprite other 8x8 (a)\n"
        self.ok(code)
        self.assertEqual(self.parts_and_items(code), (1, 2))

    def test_a_semicolon_before_a_part_still_ends_the_sprite(self):
        self.bad(LEAD + "; part hat (bare, wide)\n", "D-SYNTAX", at="1:50:")

    def test_the_first_part_on_its_own_line_still_takes_no_file(self):
        self.bad(LEAD + '\n  part hat from "hats.png" (bare, wide)\n', "D-SYNTAX", at="2:12:")

    def test_a_later_part_on_its_own_line_still_needs_a_file(self):
        self.bad(LEAD + "\n  part who (froggy)\n  part hat (bare, wide)\n", "D-SYNTAX", at="3:12:")

    def test_a_part_after_the_animations_is_refused(self):
        self.bad(LEAD + " {\n  bop: [rest, sing]\n}\npart hat (bare, wide)\n", "D-SYNTAX", at="4:1:")

    def test_a_part_after_another_item_is_refused(self):
        self.bad("let x = 1\npart hat (bare, wide)\n", "D-SYNTAX", at="2:1:")

    def test_a_part_after_an_actor_naming_the_sprite_is_refused(self):
        """Guard: `sprite NAME` in an actor's header is not a sprite's frame list."""
        self.bad("actor A 8x8 sprite lead {\n}\npart hat (bare, wide)\n", "D-SYNTAX", at="3:1:")

    def test_a_break_inside_a_part_still_ends_the_line(self):
        """Guard: the look ahead is before `part` only."""
        self.bad(LEAD + "\n  part\n  hat (bare, wide)\n", "D-SYNTAX", at="2:7:")

    def test_part_still_starts_a_statement_as_a_name(self):
        """Guard: `part` is contextual; a body's line may start with it."""
        self.ok("proc p() {\n  var part = 3\n  part = part + 1\n}\n")

    def test_a_sprite_named_part_then_a_part_line(self):
        """Guard: the look ahead keys on the word after the break, not the sprite's name."""
        self.ok("sprite part 8x8 (a)\n  part hat (b, c)\n")

    def test_a_banner_of_slashes_after_a_sprite_checks_at_once(self):
        """The look ahead must not backtrack over a comment: a banner of slashes after a
        sprite once took seconds at 38 slashes and doubled with every slash or so."""
        start = time.perf_counter()
        self.ok("sprite a 8x8 (r)\n" + "/" * 80 + "\nlet x = 1\n")
        self.assertLess(time.perf_counter() - start, 0.25)

    def test_a_comment_between_the_frame_list_and_a_part_is_passed_over(self):
        self.ok("sprite a 8x8 (r)\n// part of the band\n//// hats\n  part hat (b, c)\n")

    def test_the_word_part_in_a_comment_continues_nothing(self):
        self.bad("sprite a 8x8 (r)\n// part hat\n(b, c)\n", "D-SYNTAX", at="3:1:")


if __name__ == "__main__":
    unittest.main()
