#!/usr/bin/env python3
"""Count bytes, lines and tokens of the files under the given paths.

Usage: python3 -I scripts/tokcount.py [--group] PATH...

With ANTHROPIC_API_KEY set, tokens come from the Anthropic count_tokens API
(model claude-opus-5-5, the file's text as one user message, minus the count
for an empty message). Without it, tokens are a regex approximation; the
output's header says which method produced the figures, and the two must
never be mixed in one table.

The approximation: letter runs count one token per 4 letters (rounded up),
digit runs one per 3 digits, every other non-space character one each,
whitespace free. It overcounts symbol-heavy text relative to BPE tokenizers,
which merge common pairs like `":` and `);` — so it is biased against JSON
and C. Use it for rough ranking only.

--group sums rows by the file's parent directory (game) and by extension
(notation) as well as listing every file.
"""

import math
import os
import re
import sys
from collections import defaultdict
from dataclasses import dataclass

MODEL = "claude-opus-5-5"
_PIECE = re.compile(r"[A-Za-z]+|\d+|\S")


@dataclass
class Row:
    path: str
    bytes: int
    lines: int
    tokens: int


def approx_tokens(text):
    n = 0
    for m in _PIECE.finditer(text):
        s = m.group()
        if s[0].isalpha():
            n += math.ceil(len(s) / 4)
        elif s[0].isdigit():
            n += math.ceil(len(s) / 3)
        else:
            n += 1
    return n


def _api_counter():
    import anthropic

    client = anthropic.Anthropic()

    def count(text):
        def c(t):
            return client.messages.count_tokens(
                model=MODEL, messages=[{"role": "user", "content": t or " "}]
            ).input_tokens

        return c(text) - c(" ")

    return count


def choose_counter(env=os.environ):
    if env.get("ANTHROPIC_API_KEY"):
        return _api_counter(), f"api count_tokens ({MODEL})"
    return approx_tokens, "approx regex (see tokcount.py docstring; not a real tokenizer)"


def measure(path, counter):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    return Row(path, len(text.encode("utf-8")), text.count("\n"), counter(text))


def _files(paths):
    for p in paths:
        if os.path.isdir(p):
            for root, _, names in os.walk(p):
                for n in sorted(names):
                    if not n.startswith("."):
                        yield os.path.join(root, n)
        else:
            yield p


def main(argv):
    group = "--group" in argv
    paths = [a for a in argv if a != "--group"]
    if not paths:
        print(__doc__)
        return 2
    counter, label = choose_counter()
    rows = [measure(p, counter) for p in sorted(_files(paths))]
    print(f"# tokens: {label}")
    print(f"{'tokens':>7} {'lines':>6} {'bytes':>7}  path")
    for r in rows:
        print(f"{r.tokens:>7} {r.lines:>6} {r.bytes:>7}  {r.path}")
    if group:
        for title, key in (
            ("by directory", lambda r: os.path.dirname(r.path)),
            ("by extension", lambda r: os.path.splitext(r.path)[1] or "(none)"),
        ):
            sums = defaultdict(int)
            for r in rows:
                sums[key(r)] += r.tokens
            print(f"\n## {title}")
            for k, v in sorted(sums.items()):
                print(f"{v:>7}  {k}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
