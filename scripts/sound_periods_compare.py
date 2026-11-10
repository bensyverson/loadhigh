"""Compares std.sound's computed period table with hUGEDriver's note table.

Run: python3 -B -I scripts/sound_periods_compare.py ../gbcli/crates/build/data/hUGEDriver/hUGE_note_table.inc
"""

import pathlib
import re
import sys


def period(n: int) -> int:
    f = 440.0 * 2.0 ** ((n - 33) / 12.0)
    return round(2048 - 131072 / f)


def main() -> None:
    text = pathlib.Path(sys.argv[1]).read_text(encoding="utf-8")
    theirs = [int(v) for v in re.findall(r"^dw (\d+)", text, re.MULTILINE)]
    ours = [period(n) for n in range(73)]
    print("hUGEDriver entries", len(theirs), "ours", len(ours))
    shared = min(len(theirs), len(ours))
    diffs = [(n, ours[n], theirs[n]) for n in range(shared) if ours[n] != theirs[n]]
    print("entries compared", shared, "differing", len(diffs))
    for n, a, b in diffs:
        print(f"  n={n} ours={a} theirs={b}")


if __name__ == "__main__":
    main()
