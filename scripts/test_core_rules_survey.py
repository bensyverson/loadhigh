"""Tests for core_rules_survey.py's row parsing and the sites it counts.

    python3 -I -m unittest discover -s scripts -k CoreRules
"""

import unittest

import core_rules_survey as c

ROWS = "\n".join([
    "file\ta.ldh\t0",
    "file\tb.ldh\t1",
    "skip\tc.ldh\tsyntax: expected }",
    "cond\ta.ldh\t3\tif\tu8\tx",
    "ifarm\ta.ldh\t4\t+\tlit,u16\tu8\tpartner\tx + (if c { 1 } else { w })",
    "ifarm\ta.ldh\t5\t+\tlit,u8\tu8\tno\tx + (if c { 1 } else { x })",
    "bound\ta.ldh\t6\tcall\ttake.a\tu16\tu8\tyes\ttake(w)",
    "bound\ta.ldh\t7\tcall\ttake.a\tlit\tu8\tno\ttake(1)",
    "event\ta.ldh\t8\tEv\t1\tyes\t1",
    "event\ta.ldh\t9\tOther\t2\tno\t0",
    "expr\ta.ldh\t3\tNameRef\tunknown\theld",
    "expr\tb.ldh\t3\tNameRef\tunknown\theld",
    "noise",
])


def parsed():
    sites, files = c.parse_rows(ROWS)
    for s in sites:
        s.update(group="g", file=s["path"], clean=files[s["path"]] == 0)
    return sites, files


class CoreRules(unittest.TestCase):
    def test_files_and_skips(self):
        _, files = c.parse_rows(ROWS)
        self.assertEqual(files, {"a.ldh": 0, "b.ldh": 1, "c.ldh": None})

    def test_each_rule_counts_only_what_the_new_checker_would_refuse(self):
        sites, _ = parsed()
        self.assertEqual(len(c.select(sites, "cond")), 1)
        self.assertEqual([s["line"] for s in c.select(sites, "ifarm")], [4])
        self.assertEqual([s["line"] for s in c.select(sites, "wider")], [6])
        self.assertEqual([s["name"] for s in c.select(sites, "event")], ["Ev"])

    def test_unknown_expressions_count_only_in_clean_files(self):
        sites, _ = parsed()
        self.assertEqual([s["path"] for s in c.select(sites, "unknown")], ["a.ldh"])


if __name__ == "__main__":
    unittest.main()
