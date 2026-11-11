"""Tests for file_lengths.py, the gate's warning for long source files.

Run: python3 -B -I -m unittest discover -s scripts -k file_lengths
"""

import tempfile
import unittest
from pathlib import Path

import file_lengths


def lines(n: int, head: str = "") -> str:
    """A file body of `n` lines, the first being `head` when given."""
    body = [f"let x{i} = {i};" for i in range(n)]
    if head:
        body[0] = head
    return "\n".join(body) + "\n"


class Exemption(unittest.TestCase):
    def test_a_file_with_no_marker_is_not_exempt(self):
        self.assertIsNone(file_lengths.exemption(lines(10)))

    def test_a_marker_gives_its_reason(self):
        text = lines(10, "// file-length: exempt (one row per code, a table)")
        self.assertEqual(
            file_lengths.exemption(text), "one row per code, a table"
        )

    def test_a_marker_in_a_doc_comment_or_a_python_comment_counts(self):
        for head in (
            "//! file-length: exempt (generated)",
            "# file-length: exempt (generated)",
        ):
            self.assertEqual(file_lengths.exemption(lines(10, head)), "generated")

    def test_a_marker_without_a_reason_gives_an_empty_reason(self):
        for head in ("// file-length: exempt", "// file-length: exempt ()"):
            self.assertEqual(file_lengths.exemption(lines(10, head)), "")

    def test_a_marker_below_the_head_of_the_file_does_not_count(self):
        body = lines(60).splitlines()
        body[40] = "// file-length: exempt (hidden mid-file)"
        self.assertIsNone(file_lengths.exemption("\n".join(body) + "\n"))

    def test_the_words_inside_code_do_not_count(self):
        text = lines(10, 'let s = "file-length: exempt (no)";')
        self.assertIsNone(file_lengths.exemption(text))


class Report(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)

    def tearDown(self):
        self.dir.cleanup()

    def write(self, name: str, text: str) -> Path:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def test_a_file_at_the_limit_is_not_reported(self):
        self.write("a.rs", lines(500))
        self.assertEqual(file_lengths.report(self.root, [self.root], 500), [])

    def test_a_file_past_the_limit_is_reported_with_its_length(self):
        self.write("src/long.rs", lines(501))
        self.assertEqual(
            file_lengths.report(self.root, [self.root], 500),
            ["src/long.rs: 501 lines, over the 500-line limit"],
        )

    def test_an_exempt_file_is_not_reported(self):
        self.write("table.rs", lines(900, "// file-length: exempt (a table)"))
        self.assertEqual(file_lengths.report(self.root, [self.root], 500), [])

    def test_an_exemption_without_a_reason_is_reported(self):
        self.write("table.rs", lines(900, "// file-length: exempt"))
        self.assertEqual(
            file_lengths.report(self.root, [self.root], 500),
            ["table.rs: 900 lines, exempt without a reason: write file-length: exempt (why)"],
        )

    def test_a_short_file_with_an_exemption_is_reported_as_stale(self):
        self.write("small.rs", lines(40, "// file-length: exempt (a table)"))
        self.assertEqual(
            file_lengths.report(self.root, [self.root], 500),
            ["small.rs: 40 lines, within the limit: remove its file-length exemption"],
        )

    def test_reports_come_longest_first(self):
        self.write("b.rs", lines(600))
        self.write("a.rs", lines(700))
        self.assertEqual(
            [r.split(":")[0] for r in file_lengths.report(self.root, [self.root], 500)],
            ["a.rs", "b.rs"],
        )

    def test_only_rust_files_are_read(self):
        self.write("notes.md", lines(900))
        self.assertEqual(file_lengths.report(self.root, [self.root], 500), [])

    def test_exemptions_lists_each_exempt_file_with_its_reason(self):
        self.write("table.rs", lines(900, "// file-length: exempt (a table)"))
        self.write("long.rs", lines(900))
        self.assertEqual(
            file_lengths.exemptions(self.root, [self.root]),
            ["table.rs: 900 lines, exempt (a table)"],
        )


class Roots(unittest.TestCase):
    def test_the_default_roots_are_each_crates_src_and_no_tests(self):
        with tempfile.TemporaryDirectory() as d:
            repo = Path(d)
            for sub in ("crates/a/src", "crates/a/tests/it", "crates/b/src/x", "target/debug"):
                (repo / sub).mkdir(parents=True)
            got = sorted(
                p.relative_to(repo).as_posix() for p in file_lengths.default_roots(repo)
            )
            self.assertEqual(got, ["crates/a/src", "crates/b/src"])


if __name__ == "__main__":
    unittest.main()
