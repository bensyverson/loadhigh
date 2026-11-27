"""Freezes the code lines the oracle corpus emits as a fixture for the typed
SM83 parse's round trip (ldh tests/it/sm83_corpus.rs).

The oracle's programs are written inline in ~170 test files, so no list of
them exists to emit from. Instead ldh-gb is patched to append each line of
the code text it emits (before and after the register tracker) to the file
named by LDH_DUMP_CODE, once per line per test process:

    git apply scripts/oracle_code_lines.patch
    rm -f /tmp/code-lines.txt
    LDH_GBCLI=$(command -v gbcli) LDH_DUMP_CODE=/tmp/code-lines.txt \\
        cargo test --workspace --no-fail-fast -- --include-ignored
    git apply -R scripts/oracle_code_lines.patch
    python3 -B -I scripts/oracle_code_lines.py /tmp/code-lines.txt \\
        crates/ldh/tests/it/data/oracle-code-lines.txt

(--include-ignored runs the pre-release tests, which hold most of the
corpus; failures among the red probes do not matter, since a program is
dumped when it is emitted.) This step keeps one line for each shape: a
line's digit runs collapsed to one, so `ld [$C00F], a` and `ld [$C010], a`
are one, but every distinct spelling (`LOW(x)`, `x + 3`, `@+3`) stays.
`SECTION` lines, which hold the machine's paths, are dropped.
"""

import re
import sys


def shape(line: str) -> str:
    return re.sub(r"\d+", "0", line)


def main() -> None:
    src, dst = sys.argv[1], sys.argv[2]
    seen: set[str] = set()
    kept: list[str] = []
    with open(src, encoding="utf-8") as f:
        for raw in f:
            line = raw.rstrip("\n")
            if line.startswith("SECTION") or not line.strip():
                continue
            k = shape(line)
            if k not in seen:
                seen.add(k)
                kept.append(line)
    kept.sort()
    with open(dst, "w", encoding="utf-8") as out:
        out.write(
            "; The code lines the oracle corpus emits, one per shape\n"
            "; (scripts/oracle_code_lines.py, which says how this was made).\n"
        )
        out.write("\n".join(kept) + "\n")
    print(f"{len(kept)} lines of {len(seen)} shapes")


if __name__ == "__main__":
    main()
