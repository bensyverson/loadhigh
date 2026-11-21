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
    """`syntax` rewrites parse/design and the example games' twins in parse/s4 from
    their sources and leaves the static sets alone: parse/s4's other programs, and
    those frozen from the retired Lark suites (parse/checker, diagnostics/)."""

    def make_repo(self, d):
        repo = pathlib.Path(d, "repo")
        for game in ff.EXAMPLES:
            (repo / "examples" / game).mkdir(parents=True)
            (repo / "examples" / game / f"{game}.ldh").write_text(f"// {game}\n", encoding="utf-8")
        (repo / "project" / "design").mkdir(parents=True)
        (repo / "project" / "design" / "01-x.md").write_text(
            "# X\n\n```ldh\nvar x: u8 = 1\n```\n", encoding="utf-8")
        fixtures = repo / "fixtures"
        for sub in ("parse/s4", "parse/design", "parse/checker", "diagnostics/checker"):
            (fixtures / sub).mkdir(parents=True)
        (fixtures / "parse" / "design" / "01-x.L3.ldh").write_text("stale\n", encoding="utf-8")
        (fixtures / "parse" / "s4" / "pong.ldh").write_text("old\n", encoding="utf-8")
        (fixtures / "parse" / "s4" / "rpg.ldh").write_text("static\n", encoding="utf-8")
        (fixtures / "parse" / "checker" / "T.a.ldh").write_text("kept\n", encoding="utf-8")
        (fixtures / "diagnostics" / "checker" / "T.b.ldh").write_text("kept\n", encoding="utf-8")
        (fixtures / "MANIFEST.json").write_text(
            '{"parse": {"s4": 0, "design": 9, "checker": 1}, "diagnostics": {"checker": {"cases": 1}}}\n',
            encoding="utf-8")
        return repo, fixtures

    def test_rewrites_the_games_and_design_and_keeps_the_static_sets(self):
        import json
        import tempfile

        with tempfile.TemporaryDirectory() as d:
            repo, fixtures = self.make_repo(d)
            ff.write_syntax(str(repo), str(fixtures))
            design = sorted(os.listdir(fixtures / "parse" / "design"))
            s4 = {f: (fixtures / "parse" / "s4" / f).read_text(encoding="utf-8")
                  for f in os.listdir(fixtures / "parse" / "s4")}
            block = (fixtures / "parse" / "design" / "01-x.L4.ldh").read_text(encoding="utf-8")
            kept = [(fixtures / "parse" / "checker" / "T.a.ldh").read_text(encoding="utf-8"),
                    (fixtures / "diagnostics" / "checker" / "T.b.ldh").read_text(encoding="utf-8")]
            manifest = json.loads((fixtures / "MANIFEST.json").read_text(encoding="utf-8"))
        self.assertEqual(design, ["01-x.L4.ldh"])
        self.assertEqual(s4, {"platformer.ldh": "// platformer\n", "pong.ldh": "// pong\n",
                              "scroller.ldh": "// scroller\n", "sokoban.ldh": "// sokoban\n",
                              "rpg.ldh": "static\n"})
        self.assertEqual(block, "var x: u8 = 1\n")
        self.assertEqual(kept, ["kept\n", "kept\n"])
        self.assertEqual(manifest["parse"], {"s4": 5, "design": 1, "checker": 1})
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


if __name__ == "__main__":
    unittest.main()
