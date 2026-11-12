"""Tests for question_refs.py, the check of design part 11's question numbers.

Run: python3 -B -I -m unittest discover -s scripts -k QuestionRefs
"""

import unittest
from pathlib import Path

import question_refs

OPEN = Path("project/design/11-open-questions.md")
ANSWERED = Path("project/design/11-answered-questions.md")


def stub(n: int, title: str, target: str = "") -> str:
    """The one-line stub the open file keeps for a moved question."""
    anchor = target or question_refs.anchor(f"{n}. {title}")
    return (
        f"### {n}. {title} — answered, see "
        f"[11-answered-questions.md](11-answered-questions.md#{anchor})"
    )


def section(n: int, title: str, body: str = "Options: (a), (b).") -> str:
    return f"### {n}. {title}\n\n{body}\n"


def doc(head: str, *parts: str) -> str:
    return head + "\n\n" + "\n\n".join(parts) + "\n"


def split(open_parts, answered_parts):
    return (
        doc("# Open questions\n\n## Open", *open_parts),
        doc("# Answered questions", *answered_parts),
    )


class QuestionRefsAnchor(unittest.TestCase):
    def test_lowercases_and_turns_spaces_into_hyphens(self):
        self.assertEqual(question_refs.anchor("Two Words"), "two-words")

    def test_drops_punctuation_and_keeps_hyphens_and_underscores(self):
        self.assertEqual(
            question_refs.anchor("4. Two `suspend others` issuers (found 2026-11-08)"),
            "4-two-suspend-others-issuers-found-2026-11-08",
        )
        self.assertEqual(question_refs.anchor("a_b: c?"), "a_b-c")

    def test_a_dash_or_symbol_between_spaces_leaves_two_hyphens(self):
        self.assertEqual(
            question_refs.anchor("x — ruled (rulings ▸ Fourth round)"),
            "x--ruled-rulings--fourth-round",
        )

    def test_a_link_in_a_heading_counts_by_its_text(self):
        self.assertEqual(question_refs.anchor("See [a b](c.md#d)"), "see-a-b")

    def test_keeps_letters_outside_ascii(self):
        self.assertEqual(question_refs.anchor("Céu-style"), "céu-style")

    def test_a_repeated_heading_gets_a_numbered_suffix(self):
        text = "# A\n\n## A\n\n### A\n"
        self.assertEqual(question_refs.anchors(text), {"a", "a-1", "a-2"})

    def test_a_heading_inside_a_code_fence_is_not_one(self):
        text = "# A\n\n```\n# B\n```\n"
        self.assertEqual(question_refs.anchors(text), {"a"})


class QuestionRefsParse(unittest.TestCase):
    def test_reads_sections_and_stubs_with_their_numbers(self):
        text = doc("# Q", section(4, "Four"), stub(5, "Five"))
        got = question_refs.parse(text)
        self.assertEqual([q.number for q in got], [4, 5])
        self.assertIsNone(got[0].stub_anchor)
        self.assertEqual(got[1].stub_anchor, "5-five")

    def test_a_stub_keeps_its_title(self):
        (got,) = question_refs.parse(stub(7, "Seven (found 2026-11-09) — ruled"))
        self.assertEqual(got.title, "Seven (found 2026-11-09) — ruled")


class QuestionRefsSplit(unittest.TestCase):
    def test_a_clean_split_has_no_problems(self):
        o, a = split(
            [section(3, "Three"), stub(4, "Four"), section(9, "Nine")],
            [section(4, "Four")],
        )
        self.assertEqual(question_refs.check_split(o, a), [])

    def test_gaps_between_numbers_are_allowed(self):
        o, a = split([section(3, "Three"), section(30, "Thirty")], [])
        self.assertEqual(question_refs.check_split(o, a), [])

    def test_a_number_with_a_section_in_both_files_is_reported(self):
        o, a = split([section(4, "Four")], [section(4, "Four")])
        problems = question_refs.check_split(o, a)
        self.assertTrue(any("question 4" in p for p in problems), problems)

    def test_a_number_twice_in_one_file_is_reported(self):
        o, a = split([section(4, "Four"), section(4, "Also four")], [])
        problems = question_refs.check_split(o, a)
        self.assertTrue(any("question 4" in p for p in problems), problems)

    def test_a_stub_whose_section_is_missing_is_reported(self):
        o, a = split([stub(4, "Four")], [])
        problems = question_refs.check_split(o, a)
        self.assertTrue(any("question 4" in p for p in problems), problems)

    def test_a_stub_whose_anchor_names_another_question_is_reported(self):
        o, a = split(
            [stub(4, "Four", target="5-five"), stub(5, "Five")],
            [section(4, "Four"), section(5, "Five")],
        )
        problems = question_refs.check_split(o, a)
        self.assertTrue(any("question 4" in p for p in problems), problems)

    def test_an_answered_section_with_no_stub_in_the_open_file_is_reported(self):
        o, a = split([section(3, "Three")], [section(4, "Four")])
        problems = question_refs.check_split(o, a)
        self.assertTrue(any("question 4" in p for p in problems), problems)

    def test_a_stub_in_the_answered_file_is_reported(self):
        o, a = split([stub(4, "Four")], [section(4, "Four"), stub(4, "Four")])
        problems = question_refs.check_split(o, a)
        self.assertTrue(problems)

    def test_answered_sections_out_of_number_order_are_reported(self):
        o, a = split(
            [stub(4, "Four"), stub(5, "Five")],
            [section(5, "Five"), section(4, "Four")],
        )
        problems = question_refs.check_split(o, a)
        self.assertTrue(any("order" in p for p in problems), problems)

    def test_a_question_heading_without_a_number_is_reported(self):
        o, a = split([section(3, "Three"), "### Untitled\n\ntext\n"], [])
        problems = question_refs.check_split(o, a)
        self.assertTrue(any("Untitled" in p for p in problems), problems)


class QuestionRefsLinks(unittest.TestCase):
    def setUp(self):
        self.open_text, self.answered_text = split(
            [section(3, "Three"), stub(4, "Four")], [section(4, "Four")]
        )
        self.targets = {OPEN: self.open_text, ANSWERED: self.answered_text}

    def check(self, source: Path, text: str):
        return question_refs.check_links({source: text}, self.targets)

    def test_a_link_to_an_existing_anchor_resolves(self):
        text = "See [q4](design/11-answered-questions.md#4-four)."
        self.assertEqual(self.check(Path("project/notes.md"), text), [])

    def test_a_link_to_the_stub_heading_in_the_open_file_resolves(self):
        anchor = question_refs.anchor(stub(4, "Four")[4:])
        text = f"See [q4](design/11-open-questions.md#{anchor})."
        self.assertEqual(self.check(Path("project/notes.md"), text), [])

    def test_a_link_to_a_moved_anchor_is_reported(self):
        text = "See [q4](design/11-open-questions.md#4-four)."
        problems = self.check(Path("project/notes.md"), text)
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("4-four", problems[0])
        self.assertIn("project/notes.md:1", problems[0])

    def test_a_link_is_resolved_relative_to_its_file(self):
        text = "[q4](../project/design/11-answered-questions.md#4-four)"
        self.assertEqual(self.check(Path("crates/README.md"), text), [])
        text = "[q4](11-answered-questions.md#4-four)"
        self.assertEqual(self.check(Path("project/design/04-semantics.md"), text), [])

    def test_a_link_without_an_anchor_is_not_checked(self):
        text = "[part 11](design/11-open-questions.md)"
        self.assertEqual(self.check(Path("project/notes.md"), text), [])

    def test_a_same_file_anchor_in_a_question_file_is_checked(self):
        problems = question_refs.check_links(
            {OPEN: self.open_text + "\n[q](#no-such)\n"}, self.targets
        )
        self.assertEqual(len(problems), 1, problems)

    def test_the_stub_links_themselves_resolve(self):
        problems = question_refs.check_links({OPEN: self.open_text}, self.targets)
        self.assertEqual(problems, [])


if __name__ == "__main__":
    unittest.main()
