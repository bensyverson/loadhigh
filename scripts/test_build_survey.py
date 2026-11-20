"""Tests for build_survey.py's row parsing, normalizing and ranking.

    python3 -I -m unittest discover -s scripts -k Build
"""

import unittest

import build_survey as b

ROWS = "\n".join([
    "ok\ta.ldh",
    "untyped\tb.ldh",
    "skip\tc.ldh\tchecker errors",
    "refuse\td.ldh\tan `emit` with a payload\t12:3",
    "refuse\te.ldh\tan `emit` with a payload\t40:1",
    "refuse\tf.ldh\tthis `kill`\t5:5",
    "refuse\tg.ldh\ta 3-byte thing in scene \"Play\"\t9:1",
    "refuse\th.ldh\ta 5-byte thing in scene \"Menu\"\t9:1",
    "other\ti.ldh\tinternal lowering error: x",
    "noise",
])


class Build(unittest.TestCase):
    def test_rows(self):
        rows = b.parse_rows(ROWS)
        self.assertEqual(rows["a.ldh"][0], "ok")
        self.assertEqual(rows["b.ldh"][0], "untyped")
        self.assertEqual(rows["c.ldh"], ("skip", "checker errors", ""))
        self.assertEqual(rows["d.ldh"], ("refuse", "an `emit` with a payload", "12:3"))
        self.assertEqual(rows["i.ldh"][0], "other")
        self.assertNotIn("noise", rows)

    def test_normalize_folds_numbers_and_quoted_names(self):
        self.assertEqual(b.normalize('a 3-byte thing in scene "Play"'),
                         'a N-byte thing in scene "_"')

    def test_rank_orders_by_programs_then_key(self):
        rows = b.parse_rows(ROWS)
        ranked = b.rank(rows, {})
        self.assertEqual([(k, len(v)) for k, v in ranked],
                         [('a N-byte thing in scene "_"', 2),
                          ("an `emit` with a payload", 2),
                          ("this `kill`", 1)])
        self.assertEqual(ranked[1][1], ["d.ldh", "e.ldh"])


if __name__ == "__main__":
    unittest.main()
