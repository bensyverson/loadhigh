"""Tests for jump_pairs.py. Run: python3 -I -m unittest discover -s scripts"""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import jump_pairs  # noqa: E402

CODE = """SECTION "rt", ROM0
\tjp z, R1
\tjp R2
SECTION "t", ROMX, BANK[1]
S0_B0:
\tcp 1
\tjp z, S0_B1
\tjp S0_B2
S0_B1:
\tjr nc, @+3
\tinc h
\tcp 2
\tjr c, S0_B3
\tjp S0_B4
S0_B5:
\tret
\tjp nz, S0_B6        ; a comment
S0_B7:
\tjp S0_B4
S0_B6:
\tjp hl
"""


class Counts(unittest.TestCase):
    def test_only_the_compiled_codes_sections_count(self):
        self.assertEqual(jump_pairs.jumps(jump_pairs.code_lines(CODE)), (5, 1, 1))

    def test_pairs_are_counted_by_shape(self):
        self.assertEqual(
            dict(jump_pairs.pairs(CODE)),
            {"A next": 1, "A elsewhere": 1, "A next, jp B labeled": 1},
        )

    def test_a_label_named_elsewhere_is_marked(self):
        text = CODE + '\nSECTION "d", ROM0\n\tdw S0_B7\n'
        self.assertEqual(jump_pairs.pairs(text)["A next, jp B labeled (named elsewhere)"], 1)


if __name__ == "__main__":
    unittest.main()
