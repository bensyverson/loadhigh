"""Lists every test of an optional against `none` whose branch or continuation
uses the value as unwrapped (rulings ▸ Seventy-sixth round 1: a comparison
with `none` no longer narrows; only `if let` and `guard let` unwrap).

A test is `s != none`, `s == none` (either side) or `s.alive` on a lowercase
subject (a local, a parameter, a field path or a pool subscript; `Ball.alive`
on a single kind is a different rule and is skipped). A use as unwrapped is
`s.f` (not `s?.f`, not `s.alive`) or `kill s` after the test, on the rest of
its line or later in the block the test stands in. This is a text heuristic:
it lists candidates for a person to read, over-approximating, so a line it
names may need no rewrite.

Places searched: the Rust tests (`crates/*/tests`), the corpus
(`fixtures/programs`, `spikes/s2/programs.py`, `spikes/s4`, `fixtures/parse/s4`),
the std modules (`crates/ldh-std`), the design parts' blocks
(`project/design/*.md`) and the help text (`crates/ldh-help/text`).

    python3 -I scripts/narrowing_survey.py           # counts by place
    python3 -I scripts/narrowing_survey.py --list    # every candidate
"""

import argparse
import collections
import glob
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

PLACES = (
    ("tests", ("crates/*/tests/**/*.rs",)),
    (
        "corpus",
        (
            "fixtures/programs/*.ldh",
            "spikes/s2/programs.py",
            "spikes/s4/*.ldh",
            "fixtures/parse/s4/*.ldh",
        ),
    ),
    ("std", ("crates/ldh-std/**/*.ldh",)),
    ("design", ("project/design/*.md",)),
    ("help", ("crates/ldh-help/text/**/*.md",)),
)

SUBJECT = r"[a-z_][\w]*(?:\.[a-z_]\w*|\[[^\]\n]*\])*"
TESTS = (
    re.compile(r"(?<![\w.?])(" + SUBJECT + r")\s*(!=|==)\s*none\b"),
    re.compile(r"\bnone\s*(!=|==)\s*(" + SUBJECT + r")"),
    re.compile(r"(?<![\w.?])(" + SUBJECT + r")\.alive\b"),
)


def lines_of(text):
    """The text's lines, with a Rust or Python string's `\\n` escapes split
    too, so a one-line program in a test reads as its lines."""
    out = []
    for n, line in enumerate(text.splitlines(), 1):
        for part in line.split("\\n"):
            out.append((n, part))
    return out


def tests_in(line):
    """The (subject, op, end) of each test on `line`: op is `!=`, `==` or
    `alive`, end the offset just past the test."""
    found = []
    for m in TESTS[0].finditer(line):
        found.append((m.group(1), m.group(2), m.end()))
    for m in TESTS[1].finditer(line):
        found.append((m.group(2), m.group(1), m.end()))
    for m in TESTS[2].finditer(line):
        if m.group(1).split(".")[-1] == "self":
            continue
        found.append((m.group(1), "alive", m.end()))
    return found


def uses(subject, text):
    """Whether `text` reads through `subject` as unwrapped: `s.f` with `f`
    not `alive`, or `kill s`."""
    s = re.escape(subject)
    read = re.compile(r"(?<![\w.?])" + s + r"\.(?!alive\b)[a-z_]\w*")
    kill = re.compile(r"\bkill\s+" + s + r"(?![\w.\[?])")
    return bool(read.search(text) or kill.search(text))


def depth_change(text):
    return text.count("{") - text.count("}")


def candidates(text):
    """Each (line, subject, op, use_line) where a test's block or
    continuation uses its subject as unwrapped."""
    rows = lines_of(text)
    out = []
    for i, (n, line) in enumerate(rows):
        for subject, op, end in tests_in(line):
            use_at = None
            if uses(subject, line[end:]):
                use_at = n
            else:
                depth = 0
                for m, later in rows[i + 1 :]:
                    if uses(subject, later):
                        use_at = m
                        break
                    depth += depth_change(later)
                    if depth < 0:
                        break
            if use_at is not None:
                out.append((n, subject, op, use_at))
    return out


def ldh_blocks(text):
    """A Markdown file's ```ldh blocks alone, every other line blanked so
    line numbers hold: its prose is design text, not a program."""
    out, inside = [], False
    for line in text.splitlines():
        fence = line.strip().startswith("```")
        if fence:
            inside = not inside and line.strip()[3:].startswith("ldh")
            out.append("")
        else:
            out.append(line if inside else "")
    return "\n".join(out)


def files_of(patterns):
    seen = []
    for p in patterns:
        for f in sorted(glob.glob(os.path.join(ROOT, p), recursive=True)):
            if f not in seen:
                seen.append(f)
    return seen


def survey():
    """{place: [(path, line, subject, op, use_line)]}."""
    found = collections.OrderedDict()
    for place, patterns in PLACES:
        rows = []
        for f in files_of(patterns):
            with open(f, encoding="utf-8") as fh:
                text = fh.read()
            if f.endswith(".md"):
                text = ldh_blocks(text)
            for n, subject, op, use_at in candidates(text):
                rows.append((os.path.relpath(f, ROOT), n, subject, op, use_at))
        found[place] = rows
    return found


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--list", action="store_true", help="every candidate")
    args = ap.parse_args(argv)
    found = survey()
    total = 0
    for place, rows in found.items():
        total += len(rows)
        files = len({r[0] for r in rows})
        print(f"{place}: {len(rows)} candidates in {files} files")
        if args.list:
            for path, n, subject, op, use_at in rows:
                test = f"{subject}.alive" if op == "alive" else f"{subject} {op} none"
                print(f"  {path}:{n}: {test} (used at :{use_at})")
    print(f"total: {total}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
