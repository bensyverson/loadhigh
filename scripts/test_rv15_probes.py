"""Probes from review rv15 of the commit that parses template holes (syntax side). Each case
asserts what ldh-syntax gives where ldh_grammar_check gives otherwise; skipped until fixed.

Run: uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 python -B -I scripts/test_rv15_probes.py
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402


class Rv15Probes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    @unittest.skip("rv15: check_holes parses a hole but never runs check_tree's rules on it")
    def test_bare_map_in_a_hole_outside_a_scene_is_refused_as_in_ldh_syntax(self):
        """ldh-syntax: `1:11: D-MAP-OUTSIDE-SCENE` (validate.rs walks the whole tree, holes
        included, since a hole is a node). ldh_grammar_check accepts: check_code runs
        `_map_outside_scene` on the file's tree only, and ldh_template.check_holes only
        parses each hole's text from `expr`, so the accept/reject of the two parsers differs
        (found with a hand-built drift sample: `{map}` in three statement contexts)."""
        err = gc.check_code(self.parser, 'let A = "{map}"\n')
        self.assertIsNotNone(err)
        self.assertTrue(err.startswith("1:11: D-MAP-OUTSIDE-SCENE"), err)


if __name__ == "__main__":
    unittest.main()
