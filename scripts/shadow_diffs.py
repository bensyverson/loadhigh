#!/usr/bin/env python3
"""Group shadow mode's failing tests by the diagnostic codes in their failure text.

Shadow mode is `cargo test --workspace --features ldh-check/core-typing
--no-fail-fast`: each failing test is a difference between today's checker and
the elaborator (project/2026-11-12-core-language-plan.md, step 3). This reads a
saved run's output and prints one line per failing test (crate, test, the codes
its failure block names, and the left/right of a count assertion when there is
one), then the counts by code, so the convergence leaf can split by family.

Usage:
    cargo test --workspace --features ldh-check/core-typing --no-fail-fast > run.txt 2>&1
    python3 -I scripts/shadow_diffs.py run.txt [--tsv]
"""

import re
import sys
from collections import Counter

CODE = re.compile(r"\bD-[A-Z0-9-]+[A-Z0-9]\b")
HEADER = re.compile(r"^---- (\S+) stdout ----$")
RUNNING = re.compile(r"Running tests/it/main\.rs \(target/debug/deps/it-[0-9a-f]+\)")
CRATE_HINT = re.compile(r"panicked at crates/([^/]+)/")


def blocks(lines):
    """Yields (test name, block lines) for each failure's stdout block."""
    name, body = None, []
    for line in lines:
        m = HEADER.match(line)
        if m:
            if name:
                yield name, body
            name, body = m.group(1), []
        elif name is not None:
            if line.startswith("failures:") or line.startswith("test result:"):
                yield name, body
                name, body = None, []
            else:
                body.append(line)
    if name:
        yield name, body


def summarize(name, body):
    text = "\n".join(body)
    crate = CRATE_HINT.search(text)
    left = re.search(r"^\s*left: (.*)$", text, re.M)
    right = re.search(r"^\s*right: (.*)$", text, re.M)
    codes = sorted(set(CODE.findall(text)))
    count = ""
    if left and right and len(left.group(1)) < 12 and len(right.group(1)) < 12:
        count = f"{left.group(1)}->{right.group(1)}"
    return {
        "crate": crate.group(1) if crate else "?",
        "test": name,
        "codes": codes,
        "count": count,
    }


def main(argv):
    if len(argv) < 2:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    with open(argv[1], encoding="utf-8", errors="replace") as f:
        lines = f.read().splitlines()
    rows = [summarize(n, b) for n, b in blocks(lines)]
    tsv = "--tsv" in argv
    for r in rows:
        codes = ",".join(r["codes"]) or "-"
        if tsv:
            print(f"{r['crate']}\t{r['test']}\t{codes}\t{r['count']}")
        else:
            print(f"{r['crate']:<10} {r['test']:<80} {codes} {r['count']}")
    if not tsv:
        by_code = Counter(c for r in rows for c in (r["codes"] or ["(none)"]))
        print(f"\n{len(rows)} failing tests")
        for code, n in by_code.most_common():
            print(f"{n:5} {code}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
