"""Tests for untyped_survey.py's row parsing, grouping and classes.

    python3 -I -m unittest discover -s scripts -k Untyped
"""

import unittest

import untyped_survey as u

ROWS = "\n".join([
    "file\ta.ldh\t0\tyes",
    "file\tb.ldh\t0\tno",
    "file\tc.ldh\t2\tno",
    "skip\td.ldh\tsyntax: expected }",
    "untyped\tb.ldh\tdefect\t[blocks.get(f)] not yet elaborated: a std module's member",
    "untyped\tb.ldh\tdefect\t[f] no type for f",
    "untyped\te.ldh\tnone\t-",
    "noise",
])


class Untyped(unittest.TestCase):
    def test_files_and_reasons(self):
        files, reasons = u.parse_rows(ROWS)
        self.assertEqual(files, {"a.ldh": (0, True), "b.ldh": (0, False),
                                 "c.ldh": (2, False), "d.ldh": None})
        self.assertEqual(len(reasons["b.ldh"]), 2)
        self.assertEqual(reasons["e.ldh"], [("none", "-")])

    def test_key_drops_the_source_text(self):
        _, reasons = u.parse_rows(ROWS)
        self.assertEqual(u.key(reasons["b.ldh"]),
                         "defect: not yet elaborated: a std module's member")

    def test_a_known_reason_is_classed_and_an_unknown_one_is_not(self):
        _, reasons = u.parse_rows(ROWS)
        self.assertEqual(u.classify(reasons["b.ldh"])[0], "blocked")
        self.assertEqual(u.classify(reasons["e.ldh"]), ("?", ""))

    def test_the_undefined_oam_observer_is_todays_to_refuse(self):
        rows = [("diag", "D-UNKNOWN-NAME [drawn_within] oam.drawn_within is not declared")]
        self.assertEqual(u.classify(rows)[0], "today")


if __name__ == "__main__":
    unittest.main()
