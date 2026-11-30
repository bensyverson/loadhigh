"""Design part 04's cost note on sprite parts gives the index kept by slot (review rv92).

    python3 -B -I -m unittest discover -s scripts -p 'test_design_04_cost.py'
"""

import os
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SEMANTICS = os.path.join(ROOT, "project", "design", "04-semantics.md")


class Docs04(unittest.TestCase):
    def test_04s_cost_note_gives_the_slot_index_bytes(self):
        with open(SEMANTICS) as f:
            text = f.read()
        cost = [line for line in text.splitlines() if line.lstrip().startswith("- *Cost* (measured on placeholder art")]
        self.assertEqual(len(cost), 1)
        # 09 Revision 26: the index kept by slot is 3,696 bytes; 6,480 was by cell.
        self.assertNotIn("plus 6,480 bytes of index", cost[0])


if __name__ == "__main__":
    unittest.main()
