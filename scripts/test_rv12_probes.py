"""Probes from review rv12 of 35bfe6d (`raster NAME`, syntax side). Each case asserts what
ldh-syntax gives; ldh_grammar_check gave otherwise until leaf W60lgB.

Run: uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 python -B -I scripts/test_rv12_probes.py
"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_grammar_check as gc  # noqa: E402


class Rv12Probes(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parser = gc.build_parser()

    def test_raster_before_a_non_ascii_letter_is_a_reserved_name_as_in_ldh_syntax(self):
        """ldh-syntax: `2:3: D-RESERVED-NAME` (é starts no token, so `raster` does not go on
        as the setting). ldh_grammar_check: `2:10: D-SYNTAX`, because check_code's guard
        `bad.isalnum()` is Unicode-aware and so reads é as the start of a name. `hud é` differs
        the same way, so the raster guard inherited it from the shared hud guard."""
        err = gc.check_code(self.parser, "scene S {\n  raster é\n}\n")
        self.assertIsNotNone(err)
        self.assertTrue(err.startswith("2:3: D-RESERVED-NAME"), err)

    def test_hud_before_a_non_ascii_letter_is_a_reserved_name_as_in_ldh_syntax(self):
        err = gc.check_code(self.parser, "scene S {\n  hud é\n}\n")
        self.assertIsNotNone(err)
        self.assertTrue(err.startswith("2:3: D-RESERVED-NAME"), err)


if __name__ == "__main__":
    unittest.main()
