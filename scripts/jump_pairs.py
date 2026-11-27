#!/usr/bin/env python3
"""Static jumps in the compiled code of an emitted assembly (leaf Y0tol5).

  python3 -I scripts/jump_pairs.py ASM

ASM is `cargo run -q -p ldh --example emit_asm -- GAME > ASM`. Only the scripts' and routines'
sections count (headers ending `ROMX, BANK[1]`, where the compiler puts them before placement).
Prints the `jp`s (not `jp hl`), the `jr`s to a label and the `@`-relative `jr`s, then each
`jp cc, A` / `jp B` pair (either may be `jr`) by its shape: A's label just after `jp B` ("A
next") or elsewhere, and whether `jp B` has a label of its own and, if so, whether any other line
of the file names that label. Step 4.5's layout rewrites the A-next pairs in place and moves A's
code next to the others (project/2026-11-27-typed-backend-design.md ▸ Step 4.5).
"""
import collections
import re
import sys

COND = re.compile(r"\tj[pr] (nz|z|nc|c), (\S+)$")
PLAIN = re.compile(r"\tj[pr] ([^,\s]+)$")
LABEL = re.compile(r"^(\S+):$")
WORD = re.compile(r"[A-Za-z_.][A-Za-z0-9_.]*")


def code_lines(text):
    """Each line, comment stripped, or None outside the compiled code's sections."""
    out = []
    inside = False
    for line in text.split("\n"):
        if line.startswith("SECTION"):
            inside = line.endswith("ROMX, BANK[1]")
            out.append(None)
        else:
            out.append(line.split(";")[0].rstrip() if inside else None)
    return out


def jumps(lines):
    """(jp, jr to a label, relative jr) in the compiled code."""
    jp = jr = rel = 0
    for line in lines:
        if line is None:
            continue
        if line.startswith("\tjp ") and line != "\tjp hl":
            jp += 1
        elif line.startswith("\tjr "):
            if "@" in line:
                rel += 1
            else:
                jr += 1
    return jp, jr, rel


def pairs(text):
    """Counts of conditional pairs by shape."""
    lines = code_lines(text)
    words = collections.Counter(WORD.findall(text))

    def after(i):
        i += 1
        while i < len(lines) and lines[i] is not None and not lines[i].strip():
            i += 1
        return i

    counts = collections.Counter()
    for i, line in enumerate(lines):
        m = line is not None and COND.match(line)
        if not m:
            continue
        a = m.group(2)
        j = after(i)
        own = None
        if j < len(lines) and lines[j] is not None and LABEL.match(lines[j]):
            own = LABEL.match(lines[j]).group(1)
            j = after(j)
        if j >= len(lines) or lines[j] is None or not PLAIN.match(lines[j]):
            continue
        k = after(j)
        nxt = k < len(lines) and lines[k] == a + ":"
        key = "A next" if nxt else "A elsewhere"
        if own:
            key += ", jp B labeled" + (" (named elsewhere)" if words[own] > 1 else "")
        counts[key] += 1
    return counts


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    text = open(sys.argv[1]).read()
    jp, jr, rel = jumps(code_lines(text))
    print(f"jp {jp}, jr to a label {jr}, relative jr {rel}")
    for key, n in sorted(pairs(text).items()):
        print(f"{n:6} {key}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
