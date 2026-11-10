"""Tests for ldh_grammar_check.py: rulings ▸ Thirty-fifth round 1 (open question 75), syntax
side, as crates/ldh-syntax/tests/thirty_fifth_round.rs pins them for the Rust parser.

`voices NAME, …` or `voices all` is a scene setting beside `map`, `hud`, `messages` and
`sprites` (02 ▸ Revision 27). `voices` is contextual exactly as `sprites` is: at an owner
member's start the keyword wins (D-KEYWORD-AS-NAME), and everywhere else it is an ordinary
name. Which names are voices is the checker's rule (D-VOICE-UNKNOWN), not the grammar's.

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402


def scene(member):
    return "scene Play {\n  " + member + "\n}\n"


def actor(member):
    return "actor Ship 16x16 {\n  " + member + "\n}\n"


class ThirtyFifthRound(unittest.TestCase):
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

    def test_a_scene_may_own_one_voice(self):
        self.ok(scene("voices pulse2"))

    def test_a_scene_may_own_several_voices(self):
        self.ok(scene("voices pulse2, noise"))

    def test_a_scene_may_own_all_four(self):
        self.ok(scene("voices all"))

    def test_the_voice_list_may_wrap_after_a_comma(self):
        self.ok(scene("voices pulse1,\n    wave"))

    def test_voices_sits_beside_the_other_settings(self):
        self.ok("scene Play {\n  map stage1\n  hud bottom 2\n  sprites cycle\n  voices all\n"
                "  score: u16 = 0\n  every frame { score += 1 }\n}\n")

    def test_voices_reads_as_a_scene_setting_with_its_names_or_all(self):
        tree = self.parser.parse("scene Play {\n  voices pulse2, noise\n}\n"
                                 "scene Band {\n  voices all\n}\n")
        decls = list(tree.find_data("voices_decl"))
        self.assertEqual(len(decls), 2)
        self.assertEqual([str(t) for t in decls[0].children], ["pulse2", "noise"])
        self.assertEqual([getattr(t, "data", None) for t in decls[1].children], ["all_voices"])

    def test_every_voices_line_of_a_scene_is_read(self):
        tree = self.parser.parse("scene Play {\n  voices pulse1\n  voices wave\n}\n")
        self.assertEqual(len(list(tree.find_data("voices_decl"))), 2)

    def test_voices_in_an_actor_is_a_scene_setting_in_actor(self):
        err = self.bad(actor("voices all"), "D-SCENE-SETTING-IN-ACTOR", at="2:3:")
        self.assertIn("`voices` is a scene setting", err)

    def test_voices_alone_is_refused(self):
        self.bad(scene("voices"), "D-KEYWORD-AS-NAME", at="2:3:")

    def test_all_stands_alone_after_voices(self):
        self.bad(scene("voices all, wave"), "D-SYNTAX")

    def test_a_trailing_comma_after_the_voices_is_refused(self):
        """Guard."""
        self.bad(scene("voices pulse1,"), "D-SYNTAX")

    def test_a_voice_given_as_a_number_is_refused(self):
        """Guard."""
        self.bad(scene("voices 2"), "D-SYNTAX")

    def test_voices_as_a_field_at_a_member_start_is_keyword_as_name(self):
        err = self.bad(scene("voices: u8 = 0"), "D-KEYWORD-AS-NAME", at="2:3:")
        self.assertIn("rename the field", err)
        self.bad(actor("voices: u8 = 0"), "D-KEYWORD-AS-NAME", at="2:3:")

    def test_voices_assigned_at_a_member_start_is_keyword_as_name(self):
        err = self.bad(scene("voices = 3"), "D-KEYWORD-AS-NAME", at="2:3:")
        self.assertIn("rename the variable", err)

    def test_voices_and_all_are_names_elsewhere(self):
        """Guard."""
        self.ok("proc p() {\n  let voices = 3\n  let all = 1\n  voices = all + 4\n}\n")
        self.ok(scene("every frame {\n    voices = 3\n  }"))
        self.ok("record R { voices: u8, all: u8 }\nvar voices: u8 = 4\n")


if __name__ == "__main__":
    unittest.main()
