"""Tests for ldh_grammar_check.py: rulings ▸ Twenty-sixth round 2 (the S4 corpus's
`use_raster`, gap G51), syntax side, as crates/ldh-syntax/tests/twenty_sixth_round.rs pins
them for the Rust parser.

`raster NAME` in a scene's body is a scene setting beside `map`, `hud`, `messages`,
`sprites` and `voices`, selecting a band declared at the top level (02 ▸ Revision 28). A
scene may name several (rulings ▸ Thirty-third round 4, question 70). `raster` is reserved,
so a member that starts with it and does not go on as a setting stays D-RESERVED-NAME.
Which names are bands, and two bands on one target's line, are the checker's rules.

Run with the rest of the scripts suite (see test_ldh_grammar_check.py's docstring).
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402

BAND = "raster road scroll.x {\n  lines 0..144: 0\n}\n"


def scene(member):
    return BAND + "scene Play {\n  " + member + "\n}\n"


def actor(member):
    return BAND + "actor Ship 16x16 {\n  " + member + "\n}\n"


class TwentySixthRound(unittest.TestCase):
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

    def test_a_scene_may_name_a_band(self):
        self.ok(scene("raster road"))

    def test_a_scene_may_name_several_bands(self):
        self.ok(scene("raster road\n  raster hills"))

    def test_raster_sits_beside_the_other_settings(self):
        self.ok(BAND + "scene Play {\n  map stage1\n  hud top 2\n  raster road\n  sprites cycle\n"
                "  voices all\n  t: u8 = 0\n  every frame { t += 1 }\n}\n")

    def test_raster_reads_as_a_scene_setting_naming_its_band(self):
        tree = self.parser.parse(scene("raster road\n  raster hills"))
        decls = list(tree.find_data("raster_decl"))
        self.assertEqual([[str(t) for t in d.children] for d in decls], [["road"], ["hills"]])

    def test_raster_in_an_actor_is_a_scene_setting_in_actor(self):
        err = self.bad(actor("raster road"), "D-SCENE-SETTING-IN-ACTOR", at="5:3:")
        self.assertIn("`raster` is a scene setting", err)

    def test_raster_alone_is_still_a_reserved_name(self):
        """Guard: it was D-RESERVED-NAME before the setting existed."""
        self.bad(scene("raster"), "D-RESERVED-NAME", at="5:3:")

    def test_raster_assigned_at_a_member_start_is_still_a_reserved_name(self):
        """Guard."""
        self.bad(scene("raster = 3"), "D-RESERVED-NAME", at="5:3:")

    def test_a_band_declared_inside_a_scene_is_refused(self):
        """Guard: a band is a top-level item; the setting takes a name only."""
        self.bad(scene("raster sea scroll.x { lines 0..8: 0 }"), "D-SYNTAX")

    def test_the_setting_takes_one_name(self):
        """Guard."""
        self.bad(scene("raster road, hills"), "D-SYNTAX")

    def test_a_qualified_band_name_is_refused(self):
        """Guard: bands are the program's own top-level items."""
        self.bad(scene("raster bands.road"), "D-SYNTAX")

    def test_a_broken_top_level_band_is_still_a_syntax_error(self):
        """Guard: the reserved-name reading is an owner body's only."""
        self.bad("raster = 3\n", "D-SYNTAX", at="1:8:")
        self.bad("raster\n", "D-SYNTAX", at="1:7:")

    def test_the_top_level_band_still_parses(self):
        """Guard."""
        self.ok(BAND)
        self.ok("raster curtain show {\n  lines 8..144: true\n}\n")


if __name__ == "__main__":
    unittest.main()
