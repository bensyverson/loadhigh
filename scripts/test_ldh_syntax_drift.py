"""Tests for ldh_syntax_drift.py's sample generator and verdicts (no Lark needed)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import ldh_syntax_drift as drift  # noqa: E402


class Mutants(unittest.TestCase):
    SOURCES = [("a", "proc f() {\n  x = 1 + 2\n}\n"), ("b", "let X = (1, 2)\n")]

    def test_the_sample_is_deterministic_for_a_seed(self):
        self.assertEqual(drift.mutants(self.SOURCES, 50, seed=3), drift.mutants(self.SOURCES, 50, seed=3))
        self.assertNotEqual(drift.mutants(self.SOURCES, 50, seed=3), drift.mutants(self.SOURCES, 50, seed=4))

    def test_every_mutant_differs_from_its_source_and_is_named_for_it(self):
        sources = dict(self.SOURCES)
        cases = drift.mutants(self.SOURCES, 200, seed=1)
        self.assertEqual(len(cases), 200)
        for name, text in cases:
            base = name.split("#")[0]
            self.assertIn(base, sources)
            self.assertNotEqual(text, sources[base])

    def test_a_string_with_a_hole_is_damaged_inside_its_quotes(self):
        """Template holes are parsed (rulings ▸ Forty-second round 5), so the sample damages
        a string's text as well as whole tokens."""
        import random

        src = 'let A = "hp {a.b:3} left"\n'
        span = (src.index('"'), src.rindex('"') + 1)
        for seed in range(40):
            new = drift.damage_hole(src, span, random.Random(seed))
            self.assertNotEqual(new, src)
            self.assertTrue(new.startswith('let A = "') and new.endswith('"\n'), new)

    def test_the_sample_damages_holes(self):
        cases = drift.mutants([("h", 'let A = "{a:3}"\n')], 200, seed=1)
        inside = [t for _, t in cases if t.startswith('let A = "') and t.endswith('"\n')]
        self.assertTrue(any("{" in t[9:] and t != 'let A = "{a:3}"\n' for t in inside), inside[:5])

    def test_the_sample_puts_each_hole_body_in_a_sources_first_hole(self):
        """A hole body only a post-parse check judges, in the source's own context, inside
        a scene's body or not (review rv15 M3)."""
        src = [("h", 'scene S {\n  let A = "x {a:3} {b}"\n}\n'), ("n", "let B = 1\n")]
        cases = drift.hole_bodies(src)
        self.assertEqual([t for _, t in cases],
                         ['scene S {\n  let A = "x {' + body + '} {b}"\n}\n' for body in drift.HOLE_BODIES])
        self.assertIn(cases[0], drift.sample(src, 0, seed=1))

    def test_the_sample_puts_brace_escapes_around_and_inside_a_sources_first_hole(self):
        """`\\{` and `\\}` (rulings ▸ Forty-third round 7) beside a real hole and inside one,
        where the random damage rarely lands (gotchas, 2026-11-10)."""
        src = [("h", 'let A = "x {a:3} {b}"\n'), ("n", "let B = 1\n")]
        texts = [t for _, t in drift.brace_escapes(src)]
        self.assertEqual(texts, ['let A = "x ' + e.replace("<hole>", "{a:3}").replace("<body>", "a:3")
                                 + ' {b}"\n' for e in drift.BRACE_ESCAPES])
        self.assertIn('let A = "x \\{{a:3}\\} {b}"\n', texts)
        self.assertIn('let A = "x {a:3\\}} {b}"\n', texts)
        self.assertIn(drift.brace_escapes(src)[0], drift.sample(src, 0, seed=1))

    def test_the_sample_puts_a_brace_escape_in_a_sources_first_string_with_no_brace(self):
        src = [("s", 'sprite s 8x8 from "s.png" (a)\nlet A = "{a}"\n')]
        texts = [t for _, t in drift.brace_escapes(src)]
        self.assertIn('sprite s 8x8 from "\\{x\\}s.png" (a)\nlet A = "{a}"\n', texts)

    def test_the_sample_keeps_the_sources_themselves(self):
        cases = drift.sample(self.SOURCES, 10, seed=1)
        self.assertEqual(cases[:2], self.SOURCES)
        self.assertEqual(len(cases), 12 + len(drift.CONDITION_STMTS) + len(drift.CHAIN_STMTS)
                         + len(drift.BITMIX_STMTS) + len(drift.WRAP_STMTS))

    def test_the_sample_holds_each_condition_statement_in_a_proc(self):
        """Chained conditions, `if let b` and `guard` (rulings ▸ Forty-seventh round 8, 9
        and 13), whole and half-written, where the random damage rarely lands."""
        cases = drift.sample([], 0, seed=1)
        conditions = [c for c in cases if c[0].startswith("condition#")]
        self.assertEqual(conditions, [(f"condition#{i}", "proc p() {\n  " + s + "\n  y = 2\n}\n")
                                      for i, s in enumerate(drift.CONDITION_STMTS)])
        for stmt in ("if let b { x = 1 }", "if a, b { x = 1 }", "guard let b, b < 3 else { return }",
                     "if a, { x = 1 }", "guard let b { x = 1 }"):
            self.assertIn(stmt, drift.CONDITION_STMTS)

    def test_the_sample_holds_each_chain_statement_in_a_proc(self):
        """Optional chaining and `??` (rulings ▸ Fifty-first round 12 and 16), whole and
        half-written, and `??` beside every operator it does or does not mix with."""
        cases = drift.sample([], 0, seed=1)
        chains = [c for c in cases if c[0].startswith("chain#")]
        self.assertEqual(chains, [(f"chain#{i}", "proc p() {\n  " + s + "\n  y = 2\n}\n")
                                  for i, s in enumerate(drift.CHAIN_STMTS)])
        for stmt in ("x = b?.vx", "walkers[0]?.squashed = true", "b?.hist.push(3)",
                     "x = a ?? b ?? c", "x = p?.hp ?? 0 + 1", "x = a + 1 ?? 0", "x = b?.(1)"):
            self.assertIn(stmt, drift.CHAIN_STMTS)

    def test_the_tokens_damage_takes_keep_chains_whole(self):
        self.assertEqual([m.group() for m in drift._TOKEN.finditer("b?.vx ?? 0")],
                         ["b", "?.", "vx", "??", "0"])


class Verdict(unittest.TestCase):
    def test_no_message_accepts(self):
        self.assertIs(drift.accepts(None), True)

    def test_a_check_left_to_ldh_check_accepts(self):
        self.assertIs(drift.accepts("6:5: D-PATTERN-MISSING-PAYLOAD: pattern Heal matches no value"), True)

    def test_any_other_message_rejects(self):
        self.assertIs(drift.accepts("1:5: D-RESERVED-NAME: `loop` is a reserved word; rename it"), False)
        self.assertIs(drift.accepts("1:9: unexpected `=` (UnexpectedToken)"), False)


class Report(unittest.TestCase):
    """--report: where the two parsers' first diagnostics differ in code or position."""

    def test_a_python_message_keys_by_position_and_code(self):
        self.assertEqual(drift.python_key("2:3: D-SYNTAX: unexpected `)`; expected NAME"), "2:3:D-SYNTAX")
        self.assertIsNone(drift.python_key(None))
        self.assertIsNone(drift.python_key("6:5: D-PATTERN-MISSING-PAYLOAD: pattern Heal matches no value"))

    def test_a_message_without_a_position_keys_as_itself(self):
        self.assertEqual(drift.python_key("RecursionError: too deep"), "RecursionError: too deep")

    def test_agreement_has_no_kind(self):
        self.assertIsNone(drift.disagreement(None, None))
        self.assertIsNone(drift.disagreement("2:3: D-SYNTAX: unexpected `)`", "2:3:D-SYNTAX"))
        self.assertIsNone(drift.disagreement("6:5: D-PATTERN-MISSING-PAYLOAD: x", None))

    def test_each_kind_of_disagreement_is_named(self):
        self.assertEqual(drift.disagreement(None, "1:1:D-SYNTAX"), "python accepts, rust D-SYNTAX")
        self.assertEqual(drift.disagreement("1:1: D-SYNTAX: x", None), "python D-SYNTAX, rust accepts")
        self.assertEqual(drift.disagreement("1:1: D-RESERVED-NAME: x", "1:1:D-SYNTAX"),
                         "python D-RESERVED-NAME, rust D-SYNTAX")
        self.assertEqual(drift.disagreement("1:1: D-SYNTAX: x", "1:4:D-SYNTAX"),
                         "D-SYNTAX at another position")

    def test_the_report_counts_by_kind_most_first(self):
        pythons = ["1:1: D-SYNTAX: x", "1:1: D-SYNTAX: x", None, "2:2: D-SYNTAX: y"]
        rusts = ["1:2:D-SYNTAX", "1:3:D-SYNTAX", None, "2:2:D-SYNTAX"]
        lines = drift.report_lines(pythons, rusts)
        self.assertEqual(lines[0], "2 of 4 programs disagree on code or position")
        self.assertEqual(lines[1:], ["  2  D-SYNTAX at another position"])


if __name__ == "__main__":
    unittest.main()
