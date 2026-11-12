"""Checks the question numbers and links of design part 11.

Part 11 is two files: `project/design/11-open-questions.md` holds the open
questions, and `project/design/11-answered-questions.md` the ruled, decided,
settled or withdrawn ones, moved there whole (rulings ▸ Fifty-second round 7).
The open file keeps a one-line stub per moved question, so every number stays
visible there. This script checks that:

- every question number has exactly one full section across the two files;
- the open file lists every number once, as a section or a stub, and every
  stub points to the answered file's section of the same number;
- the answered file holds sections only, in number order;
- every markdown link with an anchor to either file, from anywhere in the
  repo's docs, code and scripts, names a heading that exists.

Numbers are handed out in ranges, so gaps between them are expected.

Run: python3 -I scripts/question_refs.py   (exit 1 and a list on failure)
"""

from __future__ import annotations

import os
import re
import sys
import unicodedata
from dataclasses import dataclass
from pathlib import Path

DESIGN = Path("project/design")
OPEN_FILE = DESIGN / "11-open-questions.md"
ANSWERED_FILE = DESIGN / "11-answered-questions.md"
QUESTION_FILES = (OPEN_FILE, ANSWERED_FILE)

# Where links to the two files are looked for, relative to the repo root.
LINK_SOURCES = (
    ("project", "*.md"),
    ("crates", "*.rs"),
    ("crates", "*.md"),
    ("scripts", "*.py"),
    ("scripts", "*.sh"),
    ("scripts", "*.md"),
)
LINK_SOURCE_FILES = (Path("AGENTS.md"), Path("README.md"), Path("fixtures/README.md"))

HEADING = re.compile(r"^(#{1,6})\s+(.*?)(?:\s+#+)?\s*$")
QUESTION = re.compile(r"^(\d+)\. (.*)$")
STUB = re.compile(
    r"^(?P<title>.*) — answered, see "
    r"\[11-answered-questions\.md\]\(11-answered-questions\.md#(?P<anchor>[^)\s]+)\)$"
)
INLINE_LINK = re.compile(r"!?\[([^\]]*)\]\([^)]*\)")
ANCHORED_LINK = re.compile(r"\]\(([^)\s#]*)#([^)\s]+)\)")
FENCE = re.compile(r"^\s*(```|~~~)")


@dataclass(frozen=True)
class Question:
    """A `### N. title` heading: a full section, or a stub when it has an anchor."""

    number: int
    title: str
    stub_anchor: str | None
    line: int


def anchor(heading: str) -> str:
    """The anchor GitHub gives a heading's text, before any duplicate suffix."""
    text = INLINE_LINK.sub(r"\1", heading).strip().lower()
    kept = []
    for ch in text:
        if ch in " -":
            kept.append(ch)
        elif unicodedata.category(ch)[0] in "LMN" or unicodedata.category(ch) == "Pc":
            kept.append(ch)
    return "".join(kept).replace(" ", "-")


@dataclass(frozen=True)
class Heading:
    line: int
    level: int
    text: str
    anchor: str


def headings(text: str) -> list[Heading]:
    """Each heading outside code fences, its anchor made unique as GitHub does."""
    seen: dict[str, int] = {}
    out = []
    fenced = False
    for i, line in enumerate(text.split("\n"), start=1):
        if FENCE.match(line):
            fenced = not fenced
            continue
        m = None if fenced else HEADING.match(line)
        if not m:
            continue
        base = anchor(m.group(2))
        count = seen.get(base, 0)
        seen[base] = count + 1
        unique = base if count == 0 else f"{base}-{count}"
        out.append(Heading(i, len(m.group(1)), m.group(2), unique))
    return out


def anchors(text: str) -> set[str]:
    """Every anchor a file's headings give."""
    return {h.anchor for h in headings(text)}


def _question_headings(text: str) -> list[Heading]:
    return [h for h in headings(text) if h.level == 3]


def parse(text: str) -> list[Question]:
    """The file's `### N.` headings in file order."""
    out = []
    for h in _question_headings(text):
        m = QUESTION.match(h.text)
        if not m:
            continue
        rest = m.group(2)
        s = STUB.match(rest)
        title, stub_anchor = (s.group("title"), s.group("anchor")) if s else (rest, None)
        out.append(Question(int(m.group(1)), title, stub_anchor, h.line))
    return out


def _odd_headings(text: str, name: str) -> list[str]:
    return [
        f"{name}:{h.line}: a ### heading without a question number: {h.text}"
        for h in _question_headings(text)
        if not QUESTION.match(h.text)
    ]


def check_split(open_text: str, answered_text: str) -> list[str]:
    """Problems with the numbers and stubs of the two files, empty if none."""
    o_name, a_name = OPEN_FILE.name, ANSWERED_FILE.name
    problems = _odd_headings(open_text, o_name) + _odd_headings(answered_text, a_name)
    opens, answered = parse(open_text), parse(answered_text)

    sections: dict[int, list[str]] = {}
    for name, qs in ((o_name, opens), (a_name, answered)):
        for q in qs:
            if q.stub_anchor is None:
                sections.setdefault(q.number, []).append(f"{name}:{q.line}")
    for n, places in sorted(sections.items()):
        if len(places) > 1:
            problems.append(f"question {n} has {len(places)} sections: {', '.join(places)}")

    listed: dict[int, list[int]] = {}
    for q in opens:
        listed.setdefault(q.number, []).append(q.line)
    for n, lines in sorted(listed.items()):
        if len(lines) > 1:
            where = ", ".join(f"{o_name}:{x}" for x in lines)
            problems.append(f"question {n} is listed {len(lines)} times in the open file: {where}")

    anchor_at = {h.line: h.anchor for h in headings(answered_text)}
    answered_anchor = {
        q.number: anchor_at[q.line] for q in answered if q.stub_anchor is None
    }
    for q in opens:
        if q.stub_anchor is None:
            continue
        if q.number not in answered_anchor:
            problems.append(
                f"{o_name}:{q.line}: question {q.number}'s stub has no section in {a_name}"
            )
        elif q.stub_anchor != answered_anchor[q.number]:
            problems.append(
                f"{o_name}:{q.line}: question {q.number}'s stub points to "
                f"#{q.stub_anchor}, not #{answered_anchor[q.number]}"
            )

    stubbed = {q.number for q in opens if q.stub_anchor is not None}
    for q in answered:
        if q.stub_anchor is not None:
            problems.append(
                f"{a_name}:{q.line}: question {q.number} is a stub; "
                "the answered file holds sections only"
            )
        elif q.number not in stubbed:
            problems.append(
                f"{a_name}:{q.line}: question {q.number} has no stub in {o_name}"
            )

    numbers = [q.number for q in answered if q.stub_anchor is None]
    for prev, cur in zip(numbers, numbers[1:]):
        if cur <= prev:
            problems.append(f"{a_name}: question {cur} is out of number order (after {prev})")
    return problems


def _norm(path: Path) -> str:
    return os.path.normpath(str(path))


def check_links(sources: dict[Path, str], targets: dict[Path, str]) -> list[str]:
    """Links with an anchor into a target file whose anchor no heading gives.

    Paths are relative to one root; a link resolves relative to its source.
    """
    known = {_norm(p): anchors(t) for p, t in targets.items()}
    problems = []
    for source, text in sources.items():
        for i, line in enumerate(text.split("\n"), start=1):
            for m in ANCHORED_LINK.finditer(line):
                href, frag = m.group(1), m.group(2)
                target = _norm(source) if href == "" else _norm(source.parent / href)
                if target not in known:
                    continue
                if frag not in known[target]:
                    problems.append(f"{source}:{i}: no heading #{frag} in {target}")
    return problems


def _sources(root: Path) -> dict[Path, str]:
    paths: set[Path] = set()
    for folder, pattern in LINK_SOURCES:
        for p in (root / folder).rglob(pattern):
            # A Python test's links are fixtures, not references.
            if p.name.startswith("test_") and p.suffix == ".py":
                continue
            if "target" not in p.relative_to(root).parts:
                paths.add(p.relative_to(root))
    paths.update(p for p in LINK_SOURCE_FILES if (root / p).exists())
    out = {}
    for p in sorted(paths):
        try:
            out[p] = (root / p).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
    return out


def main(argv: list[str]) -> int:
    root = Path(argv[1]) if len(argv) > 1 else Path(__file__).resolve().parent.parent
    targets = {p: (root / p).read_text(encoding="utf-8") for p in QUESTION_FILES}
    problems = check_split(targets[OPEN_FILE], targets[ANSWERED_FILE])
    problems += check_links(_sources(root), targets)
    for p in problems:
        print(p)
    if problems:
        print(f"question_refs: {len(problems)} problem(s)", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
