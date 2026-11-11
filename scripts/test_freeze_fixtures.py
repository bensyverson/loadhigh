"""Tests for freeze_fixtures.py's helpers (the extraction itself is checked by
re-running it and by crates/ldh/tests/fixtures.rs over what it writes).

Run with the scripts suite:
  uv run --no-cache --with lark==1.3.1 --with interegular==0.3.3 python -B -I -m unittest discover -s scripts
These tests need no lark.
"""

import os
import pathlib
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import freeze_fixtures as ff  # noqa: E402


class Position(unittest.TestCase):
    def test_line_and_column(self):
        self.assertEqual(ff.parse_position("2:3:"), (2, 3))

    def test_line_only(self):
        self.assertEqual(ff.parse_position("2:"), (2, None))

    def test_multi_digit(self):
        self.assertEqual(ff.parse_position("12:345:"), (12, 345))

    def test_not_a_position_is_refused(self):
        with self.assertRaises(ValueError):
            ff.parse_position("D-RESERVED-NAME")


class Expectation(unittest.TestCase):
    """What a test asserted about one check_code result, as a sidecar."""

    def test_code_needle_becomes_the_code_and_others_stay_needles(self):
        rec = ff.Record("T.test_x", "x\n", "2:3: D-RESERVED-NAME: `hud` is reserved")
        rec.contains = [("D-RESERVED-NAME", True), ("`hud`", True), ("D-CONST-SPELLING", False)]
        rec.prefixes = [("2:3:", True)]
        self.assertEqual(ff.expectation(rec), {
            "test": "T.test_x",
            "code": "D-RESERVED-NAME",
            "line": 2,
            "column": 3,
            "contains": ["`hud`"],
            "lacks": ["D-CONST-SPELLING"],
            "checker_message": "2:3: D-RESERVED-NAME: `hud` is reserved",
        })

    def test_nothing_asserted_but_an_error_leaves_code_and_position_null(self):
        rec = ff.Record("T.test_y", "x\n", "1:5: unexpected `x`")
        exp = ff.expectation(rec)
        self.assertIsNone(exp["code"])
        self.assertIsNone(exp["line"])
        self.assertIsNone(exp["column"])
        self.assertEqual(exp["contains"], [])

    def test_a_line_only_prefix_leaves_the_column_null(self):
        rec = ff.Record("T.test_z", "x\n", "2:3: D-SCENE-SETTING-IN-ACTOR: …")
        rec.prefixes = [("2:", True)]
        exp = ff.expectation(rec)
        self.assertEqual((exp["line"], exp["column"]), (2, None))

    def test_two_codes_asserted_is_an_error(self):
        rec = ff.Record("T.test_w", "x\n", "1:1: D-A and D-B")
        rec.contains = [("D-A", True), ("D-B", True)]
        with self.assertRaises(ValueError):
            ff.expectation(rec)


class RecordedStr(unittest.TestCase):
    def test_membership_and_prefix_tests_are_logged_on_the_record(self):
        rec = ff.Record("T.t", "x\n", "1:2: D-X: msg")
        s = ff.RecordedStr(rec.message, rec)
        self.assertIn("D-X", s)
        self.assertNotIn("D-Y", s)
        self.assertTrue(s.startswith("1:2:"))
        self.assertEqual(rec.contains, [("D-X", True), ("D-Y", False)])
        self.assertEqual(rec.prefixes, [("1:2:", True)])

    def test_it_is_still_the_message(self):
        rec = ff.Record("T.t", "x\n", "1:2: D-X: msg")
        s = ff.RecordedStr(rec.message, rec)
        self.assertEqual(s, "1:2: D-X: msg")
        self.assertEqual(f"{s}", "1:2: D-X: msg")


class CaseNames(unittest.TestCase):
    def test_a_single_call_drops_the_index_and_the_test_prefix(self):
        self.assertEqual(ff.case_names(["A.test_one", "B.test_two"]), ["A.one", "B.two"])

    def test_several_calls_in_one_test_are_numbered_from_one(self):
        self.assertEqual(ff.case_names(["A.test_x", "A.test_x", "B.test_y"]), ["A.x.1", "A.x.2", "B.y"])

    def test_design_block_name_is_the_part_and_its_first_code_line(self):
        self.assertEqual(ff.design_block_name("/r/project/design/01-language.md", 42), "01-language.L42")


class GrammarTestFiles(unittest.TestCase):
    def test_every_grammar_test_file_is_listed_in_name_order(self):
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            for name in ["test_ldh_grammar_check.py", "test_ldh_grammar_b_round.py",
                         "test_ldh_grammar_a_round.py", "test_freeze_fixtures.py",
                         "test_rv12_probes.py", "ldh_grammar_check.py", "test_ldh_grammar_x.txt"]:
                pathlib.Path(d, name).write_text("", encoding="utf-8")
            self.assertEqual(ff.grammar_test_files(d), [
                os.path.join(d, "test_ldh_grammar_a_round.py"),
                os.path.join(d, "test_ldh_grammar_b_round.py"),
                os.path.join(d, "test_ldh_grammar_check.py"),
            ])

    def test_the_scripts_folder_includes_the_first_file_and_a_later_round(self):
        names = [os.path.basename(p) for p in ff.grammar_test_files(ff.HERE)]
        self.assertIn("test_ldh_grammar_check.py", names)
        self.assertIn("test_ldh_grammar_twenty_eighth.py", names)

    def test_a_record_names_the_file_its_test_lives_in(self):
        rec = ff.Record("T.test_x", "x\n", "1:1: bad", source="scripts/test_ldh_grammar_a.py")
        self.assertEqual(rec.source, "scripts/test_ldh_grammar_a.py")


class KeyChanges(unittest.TestCase):
    def test_only_changes_are_listed_in_button_order(self):
        script = lambda t: {"a", "right"} if 2 <= t < 4 else set()  # noqa: E731
        self.assertEqual(ff.key_changes(script, 6), [[2, ["a", "right"]], [4, []]])

    def test_keys_held_at_tick_zero_are_a_change(self):
        self.assertEqual(ff.key_changes(lambda t: {"start"}, 3), [[0, ["start"]]])

    def test_no_keys_is_an_empty_list(self):
        self.assertEqual(ff.key_changes(lambda t: set(), 3), [])


class Pokes(unittest.TestCase):
    def test_pokes_before_the_last_tick_sorted_by_tick(self):
        pokes = {9: [("vars.p1", 4)], 2: [("a.b", 1), ("c", -2)]}
        self.assertEqual(ff.poke_list(pokes, 9), [[2, [["a.b", 1], ["c", -2]]]])

    def test_no_pokes(self):
        self.assertEqual(ff.poke_list(None, 9), [])


class RowsJson(unittest.TestCase):
    def test_round_trips_with_one_list_element_per_line(self):
        import json
        import tempfile

        obj = {"ticks": 3, "keys": [[0, ["a"]], [2, []]], "pokes": []}
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "input.json")
            ff.write_rows_json(path, obj)
            text = pathlib.Path(path).read_text(encoding="utf-8")
        self.assertEqual(json.loads(text), obj)
        self.assertIn('\n    [0, ["a"]],\n    [2, []]\n', text)


class Manifest(unittest.TestCase):
    def test_diagnostic_summary_counts_codes_and_positions(self):
        sidecars = {
            "A.full": {"code": "D-X", "line": 2, "column": 3},
            "A.line": {"code": "D-X", "line": 2, "column": None},
            "B.none": {"code": None, "line": None, "column": None},
        }
        self.assertEqual(ff.diagnostic_summary(sidecars), {
            "cases": 3, "with_code": 2, "without_code": 1,
            "line_and_column": 1, "line_only": 1, "no_position": 1,
            "line_only_cases": ["A.line"], "no_position_cases": ["B.none"],
            "no_code_cases": ["B.none"],
        })

    def test_update_keeps_the_sections_it_was_not_given(self):
        import json
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "MANIFEST.json")
            ff.update_manifest(path, parse={"s4": 1})
            ff.update_manifest(path, traces={"cases": {}})
            ff.update_manifest(path, parse={"s4": 2})
            got = json.loads(pathlib.Path(path).read_text(encoding="utf-8"))
        self.assertEqual(got["parse"], {"s4": 2})
        self.assertEqual(got["traces"], {"cases": {}})
        self.assertEqual(got["generated_by"], "scripts/freeze_fixtures.py")


S6_BLOCK = """intro

```
01.ldh:8:1 in task add_coin: error[D-TASK-NEVER-WAITS]: task add_coin never reaches a wait on any path
  remedy: declare it proc; call it without await
  fix: 01.ldh:8 task → proc; 01.ldh:15 delete await
02.ldh:7:3 in fn bump: error[D-FN-IMPURE]: fn bump writes Play.hits at :7
  remedy: make it a proc
```
"""


class S6Rendering(unittest.TestCase):
    def test_each_finding_with_its_remedy_and_fix(self):
        got = ff.parse_s6_rendering(S6_BLOCK)
        self.assertEqual(sorted(got), ["01", "02"])
        self.assertEqual(got["01"], {
            "code": "D-TASK-NEVER-WAITS", "line": 8, "column": 1, "item": "task add_coin",
            "message": "task add_coin never reaches a wait on any path",
            "remedy": "declare it proc; call it without await",
            "fix": "01.ldh:8 task → proc; 01.ldh:15 delete await",
        })
        self.assertIsNone(got["02"]["fix"])

    def test_no_rendering_block_is_an_error(self):
        with self.assertRaises(ValueError):
            ff.parse_s6_rendering("no fence here\n")


if __name__ == "__main__":
    unittest.main()
