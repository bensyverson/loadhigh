"""Warns about Rust source files past a line limit (the pre-commit gate).

A file a reader can hold in their head is a few hundred lines; past the
limit the gate names it at every commit, so growth is seen when it happens.
A file that is long for a reason (a table with one row per code) declares
so in a comment within its first lines:

    // file-length: exempt (one row per diagnostic code)

The reason is required, and an exemption on a file within the limit is
reported as stale, so the list of exemptions stays true.

Run: python3 -B -I scripts/file_lengths.py [--limit N] [--exemptions] [DIR…]
With no DIR it reads every crate's src/ (tests have no limit). It prints one
line per finding and exits 0: a warning, not a gate.
"""

import argparse
import re
import sys
from pathlib import Path

LIMIT = 500

# The marker must stand in the file's head, where a reader meets it.
HEAD_LINES = 20

# A whole comment line, so the words inside code or a string do not count.
MARKER = re.compile(r"^\s*(?://[/!]?|#)\s*file-length:\s*exempt\b\s*(?:\((.*)\))?\s*$")


def exemption(text: str) -> str | None:
    """The reason `text`'s head gives for its exemption: None when it
    declares none, "" when it declares one without saying why."""
    for line in text.splitlines()[:HEAD_LINES]:
        found = MARKER.match(line)
        if found:
            return (found.group(1) or "").strip()
    return None


def sources(repo: Path, roots: list[Path]) -> list[tuple[int, str, str | None]]:
    """Each Rust file under `roots`: its line count, its path from `repo`
    and its exemption, longest first, then by path."""
    out = []
    for root in roots:
        for path in root.rglob("*.rs"):
            text = path.read_text(encoding="utf-8")
            name = path.relative_to(repo).as_posix()
            out.append((len(text.splitlines()), name, exemption(text)))
    return sorted(out, key=lambda f: (-f[0], f[1]))


def report(repo: Path, roots: list[Path], limit: int) -> list[str]:
    """One line per file past `limit` with no exemption, per exemption
    with no reason, and per exemption on a file within the limit."""
    out = []
    for count, name, reason in sources(repo, roots):
        if count > limit and reason is None:
            out.append(f"{name}: {count} lines, over the {limit}-line limit")
        elif count > limit and reason == "":
            out.append(
                f"{name}: {count} lines, exempt without a reason: "
                "write file-length: exempt (why)"
            )
        elif count <= limit and reason is not None:
            out.append(
                f"{name}: {count} lines, within the limit: "
                "remove its file-length exemption"
            )
    return out


def exemptions(repo: Path, roots: list[Path]) -> list[str]:
    """One line per exempt file, with its reason."""
    return [
        f"{name}: {count} lines, exempt ({reason})"
        for count, name, reason in sources(repo, roots)
        if reason is not None
    ]


def default_roots(repo: Path) -> list[Path]:
    """Every crate's `src`: production code, not its tests."""
    return sorted(p for p in (repo / "crates").glob("*/src") if p.is_dir())


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--limit", type=int, default=LIMIT)
    parser.add_argument(
        "--exemptions", action="store_true", help="list the exempt files instead"
    )
    parser.add_argument("dirs", nargs="*", type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parent.parent
    roots = [d.resolve() for d in args.dirs] or default_roots(repo)
    found = exemptions(repo, roots) if args.exemptions else report(repo, roots, args.limit)
    for line in found:
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main())
