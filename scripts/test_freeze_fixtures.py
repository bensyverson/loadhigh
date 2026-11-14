"""Tests for freeze_fixtures.py's helpers and its syntax sets (what it writes is
also checked by crates/ldh/tests/it/fixtures.rs and crates/ldh-syntax/tests/it/fixtures.rs).

Run with the scripts suite:
  python3 -B -I -m unittest discover -s scripts
"""

import os
import pathlib
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import freeze_fixtures as ff  # noqa: E402


class ExtractBlocks(unittest.TestCase):
    def test_finds_an_ldh_block_with_its_first_code_line(self):
        text = "# Title\n\n```ldh\nvar x: u8 = 1\n```\n"
        blocks = ff.extract_blocks(text, "d.md")
        self.assertEqual(len(blocks), 1)
        self.assertEqual(blocks[0].line, 4)
        self.assertEqual(blocks[0].code, "var x: u8 = 1\n")

    def test_ignores_other_languages(self):
        text = "```python\nx = 1\n```\n```ldh\nvar y: u8 = 2\n```\n```\nplain\n```\n"
        blocks = ff.extract_blocks(text, "d.md")
        self.assertEqual([b.code for b in blocks], ["var y: u8 = 2\n"])

    def test_two_blocks_keep_their_own_lines(self):
        text = "```ldh\na = 1\n```\ntext\n```ldh\nb = 2\nc = 3\n```\n"
        blocks = ff.extract_blocks(text, "d.md")
        self.assertEqual([b.line for b in blocks], [2, 6])
        self.assertEqual(blocks[1].code, "b = 2\nc = 3\n")

    def test_indented_fence_is_dedented(self):
        text = "- item\n\n  ```ldh\n  var x: u8 = 1\n    y = 2\n  ```\n"
        blocks = ff.extract_blocks(text, "d.md")
        self.assertEqual(blocks[0].code, "var x: u8 = 1\n  y = 2\n")
        self.assertEqual(blocks[0].line, 4)

    def test_unterminated_fence_is_an_error(self):
        with self.assertRaises(ff.FenceError) as cm:
            ff.extract_blocks("```ldh\nvar x: u8 = 1\n", "d.md")
        self.assertIn("d.md:1", str(cm.exception))

    def test_a_malformed_ldh_fence_is_skipped_with_a_warning(self):
        for opener in ("~~~ldh", "````ldh", "```ldh title"):
            with self.subTest(opener=opener):
                warnings = []
                blocks = ff.extract_blocks(f"text\n{opener}\nlet A: u8 = 1\n```\n", "d.md", warnings)
                self.assertEqual(blocks, [])
                self.assertEqual(len(warnings), 1)
                self.assertIn("d.md:2", warnings[0])

    def test_design_block_name_is_the_part_and_its_first_code_line(self):
        self.assertEqual(ff.design_block_name("/r/project/design/01-language.md", 42), "01-language.L42")


class WriteSyntax(unittest.TestCase):
    """`syntax` rewrites parse/s4 and parse/design from their sources and leaves the
    sets frozen from the retired Lark suites (parse/checker, diagnostics/) alone."""

    def make_repo(self, d):
        repo = pathlib.Path(d, "repo")
        (repo / "spikes" / "s4").mkdir(parents=True)
        (repo / "spikes" / "s4" / "a.ldh").write_text("let A: u8 = 1\n", encoding="utf-8")
        (repo / "project" / "design").mkdir(parents=True)
        (repo / "project" / "design" / "01-x.md").write_text(
            "# X\n\n```ldh\nvar x: u8 = 1\n```\n", encoding="utf-8")
        fixtures = repo / "fixtures"
        for sub in ("parse/s4", "parse/design", "parse/checker", "diagnostics/checker"):
            (fixtures / sub).mkdir(parents=True)
        (fixtures / "parse" / "design" / "01-x.L3.ldh").write_text("stale\n", encoding="utf-8")
        (fixtures / "parse" / "checker" / "T.a.ldh").write_text("kept\n", encoding="utf-8")
        (fixtures / "diagnostics" / "checker" / "T.b.ldh").write_text("kept\n", encoding="utf-8")
        (fixtures / "MANIFEST.json").write_text(
            '{"parse": {"s4": 0, "design": 9, "checker": 1}, "diagnostics": {"checker": {"cases": 1}}}\n',
            encoding="utf-8")
        return repo, fixtures

    def test_rewrites_s4_and_design_and_keeps_the_frozen_sets(self):
        import json
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            repo, fixtures = self.make_repo(d)
            ff.write_syntax(str(repo), str(fixtures))
            design = sorted(os.listdir(fixtures / "parse" / "design"))
            s4 = (fixtures / "parse" / "s4" / "a.ldh").read_text(encoding="utf-8")
            block = (fixtures / "parse" / "design" / "01-x.L4.ldh").read_text(encoding="utf-8")
            kept = [(fixtures / "parse" / "checker" / "T.a.ldh").read_text(encoding="utf-8"),
                    (fixtures / "diagnostics" / "checker" / "T.b.ldh").read_text(encoding="utf-8")]
            manifest = json.loads((fixtures / "MANIFEST.json").read_text(encoding="utf-8"))
        self.assertEqual(design, ["01-x.L4.ldh"])
        self.assertEqual(s4, "let A: u8 = 1\n")
        self.assertEqual(block, "var x: u8 = 1\n")
        self.assertEqual(kept, ["kept\n", "kept\n"])
        self.assertEqual(manifest["parse"], {"s4": 1, "design": 1, "checker": 1})
        self.assertEqual(manifest["diagnostics"], {"checker": {"cases": 1}})


class DesignFixturesAreCurrent(unittest.TestCase):
    """fixtures/parse/design is every ```ldh block of project/design/*.md, named by
    its line: a design edit that moves or changes a block needs a re-freeze."""

    def test_the_frozen_design_blocks_match_the_design_parts(self):
        want = ff.design_blocks(ff.REPO)
        directory = os.path.join(ff.FIXTURES, "parse", "design")
        have = {f[:-len(".ldh")]: pathlib.Path(directory, f).read_text(encoding="utf-8")
                for f in os.listdir(directory) if f.endswith(".ldh")}
        hint = "re-run python3 -B -I scripts/freeze_fixtures.py syntax"
        self.assertEqual(sorted(have), sorted(want), hint)
        for name, code in want.items():
            self.assertEqual(have[name], code, f"{name}: {hint}")


class NoThirdPartyImports(unittest.TestCase):
    def test_the_freeze_runs_on_plain_python(self):
        text = pathlib.Path(ff.__file__).read_text(encoding="utf-8")
        self.assertNotIn("dependencies", text.split('"""', 1)[0])
        self.assertNotIn("lark", text)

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


class NumericRomAgrees(unittest.TestCase):
    """rom_agrees for the numeric vectors comes from the record num.py writes of
    the vectors whose bytes rom/num matched, not from a constant."""

    A = {"kind": "arith", "row": "a", "want": [1]}
    B = {"kind": "arith", "row": "b", "want": [2]}
    REFUSED = {"kind": "mixed-types", "row": "m"}

    def test_every_rom_vector_checked_agrees(self):
        checked = {ff.vector_key(self.A), ff.vector_key(self.B)}
        self.assertEqual(ff.numeric_rom_check([self.A, self.B, self.REFUSED], checked), (True, []))

    def test_an_unchecked_vector_does_not_agree_and_is_named(self):
        checked = {ff.vector_key(self.A)}
        self.assertEqual(ff.numeric_rom_check([self.A, self.B], checked), (False, ["b"]))

    def test_a_changed_vector_is_unchecked(self):
        checked = {ff.vector_key(self.A)}
        moved = dict(self.A, want=[9])
        self.assertEqual(ff.numeric_rom_check([moved], checked), (False, ["a"]))

    def test_no_record_checks_nothing(self):
        self.assertEqual(ff.numeric_rom_check([self.A], set()), (False, ["a"]))

    def test_a_vector_with_no_rom_side_needs_no_check(self):
        self.assertEqual(ff.numeric_rom_check([self.REFUSED], set()), (True, []))


if __name__ == "__main__":
    unittest.main()
