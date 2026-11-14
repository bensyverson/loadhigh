"""Tests for strict_types_survey.py's row parsing, the sites it counts, and
its reading of Rust string literals.

    python3 -I -m unittest discover -s scripts -k StrictTypes
"""

import unittest

import strict_types_survey as s

ROWS = "\n".join([
    "file\ta.ldh\t0\tyes",
    "file\tb.ldh\t2\tno",
    "skip\tc.ldh\tsyntax: expected }",
    "local\ta.ldh\t3\tu8\tu16\tu16\tlit\t0\tvar k = 0",
    "global\ta.ldh\t1\tLIM\tu16\tu16\tlet LIM = 300",
    "global\ta.ldh\t2\tB\t?\tBody\tlet B = Body(1)",
    "emit\ta.ldh\t8\tping\tlit;lit\temit ping(1, 2)",
    "emit\ta.ldh\t9\tbonk\tu8\temit bonk(x)",
    "emit\ta.ldh\t10\tbonk\tu16\temit bonk(w)",
    "event\ta.ldh\t8\tping\tu8,u8",
    "event\ta.ldh\t9\tbonk\tu16",
    "event\tb.ldh\t9\tbonk\tu16",
    "noise",
])


def parsed():
    files, rows = s.parse_rows(ROWS)
    for r in rows:
        r.update(group="g", source="g", file=r["path"])
    return files, rows


class StrictTypes(unittest.TestCase):
    def test_files_and_skips(self):
        files, _ = s.parse_rows(ROWS)
        self.assertEqual(files, {"a.ldh": (0, True), "b.ldh": (2, False), "c.ldh": None})

    def test_only_accepted_programs_count(self):
        files, rows = parsed()
        self.assertEqual({r["path"] for r in s.accepted(rows, files)}, {"a.ldh"})

    def test_refused_programs_are_apart_and_skipped_ones_nowhere(self):
        files, rows = parsed()
        self.assertEqual({r["path"] for r in s.refused(rows, files)}, {"b.ldh"})

    def test_literal_only_locals_are_no_kind_since_item_2_is_built(self):
        # Rulings ▸ Eighty-first round 2 is built (leaf D84rlV): no local is
        # widened, so a `local` row is noise and `local` no kind to list.
        files, rows = parsed()
        self.assertEqual({r["kind"] for r in rows}, {"global", "emit", "event"})
        self.assertNotIn("local", s.KINDS)

    def test_a_global_counts_only_when_its_literal_type_differs(self):
        files, rows = parsed()
        self.assertEqual(s.select(s.accepted(rows, files), "global"), [])
        g = [r for r in rows if r["kind"] == "global"]
        g[0]["ty"] = "u32"
        self.assertEqual([r["name"] for r in s.select(s.accepted(rows, files), "global")], ["LIM"])

    def test_events_that_carry_values_count_with_their_emits(self):
        files, rows = parsed()
        ev = s.select(s.accepted(rows, files), "event")
        self.assertEqual(sorted(r["name"] for r in ev), ["bonk", "ping"])
        emits = s.emits_of(s.accepted(rows, files))
        self.assertEqual(len(emits[("a.ldh", "bonk")]), 2)

    def test_an_event_whose_emits_pass_two_types_is_ambiguous(self):
        files, rows = parsed()
        amb = s.ambiguous(s.accepted(rows, files))
        self.assertEqual([r["name"] for r in amb if r["kind"] == "event"], ["bonk"])

    def test_an_event_emitted_only_with_literals_is_counted_apart(self):
        files, rows = parsed()
        lit = s.literal_only_events(s.accepted(rows, files))
        self.assertEqual([r["name"] for r in lit], ["ping"])


    def test_rust_strings_reads_raw_and_escaped_literals_with_their_lines(self):
        src = 'fn t() {\n    f(r#"scene S {\n}"#);\n    g("a\\nb \\"q\\"");\n    h(\'"\');\n}\n'
        self.assertEqual(s.rust_strings(src),
                         [(2, "scene S {\n}"), (4, 'a\nb "q"')])

    def test_rust_strings_skips_comments(self):
        self.assertEqual(s.rust_strings('// "not this"\nlet x = "this";\n'), [(2, "this")])


if __name__ == "__main__":
    unittest.main()
