"""Where emitted code uses B, C, D and E: the instruction shapes that name
them in the compiled bank-1 sections (scripts' and routines', not the
runtime's), and the routine sections that touch D or E
(project/2026-11-27-typed-backend-design.md ▸ Step 4.6 ▸ What B, C, D and E
hold today; leaf UUXfDd).

Usage:
  target/debug/examples/emit_asm GAME_DIR > GAME.asm
  python3 -I scripts/reg_census.py [--top N] GAME.asm...

A section is compiled code when its header ends `ROMX, BANK[1]` and names a
`.ldh` file or `<std>`; it is a script when its owner part (after the
second colon) starts with a capital (a kind's or scene's), else a routine.
Numbers are shown as N, temporaries as T, jump and call targets as L."""
import argparse
import re
import sys
from collections import Counter

REG = re.compile(r'\b(b|c|d|e|bc|de)\b|\[(bc|de)\]')
DE = re.compile(r'\b(d|e|de)\b|\[de\]')


def norm(t):
    t = re.sub(r'\$[0-9A-Fa-f]+', 'N', t)
    t = re.sub(r'\b\d+\b', 'N', t)
    t = re.sub(r'hT0 \+ N|hT0|hWide \+ N|hWide', 'T', t)
    return t


def instructions(text):
    """(section, instruction text, operands) of the compiled bank-1 code."""
    sec = None
    for line in text.splitlines():
        if line.startswith('SECTION'):
            keep = line.rstrip().endswith('ROMX, BANK[1]') and ('.ldh:' in line or '<std>' in line)
            sec = line.split('"')[1].rsplit('/', 1)[-1] if keep else None
            continue
        if sec is None or not line.startswith('\t'):
            continue
        t = line.strip().split(';')[0].strip()
        if not t or t.startswith('ASSERT'):
            continue
        op, _, rest = t.partition(' ')
        yield sec, t, op, rest


def census(text):
    """(shape counts, code lines, {routine section: Counter of its D/E lines}, scripts, routines)."""
    shapes = Counter()
    lines = 0
    de = {}
    for sec, t, op, rest in instructions(text):
        lines += 1
        de.setdefault(sec, Counter())
        # `c` after a jump, call or return is a condition, not a register
        if op in ('call', 'jp', 'jr', 'ret'):
            continue
        if REG.search(rest):
            shapes[norm(t)] += 1
        if DE.search(rest):
            de[sec][t] += 1
    scripts = {s for s in de if re.match(r'[A-Z]', s.split(':', 2)[-1])}
    routines = {s: c for s, c in de.items() if s not in scripts}
    return shapes, lines, routines, scripts


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('asm', nargs='+')
    ap.add_argument('--top', type=int, default=30, help='shapes to show per file')
    a = ap.parse_args()
    for path in a.asm:
        shapes, lines, routines, scripts = census(open(path).read())
        print(f'{path}: {lines} code lines in compiled bank-1 sections, '
              f'{len(scripts)} script and {len(routines)} routine sections')
        for s, n in shapes.most_common(a.top):
            print(f'{n:6} {s}')
        touching = {s: c for s, c in routines.items() if c}
        print(f'  routines touching D or E: {len(touching)} of {len(routines)}')
        for s, c in sorted(touching.items()):
            print(f'    {s}: {dict(c.most_common(6))}')


if __name__ == '__main__':
    sys.exit(main())
