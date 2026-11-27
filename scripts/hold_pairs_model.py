"""Holding frame bytes and temporaries in spare registers within a call-free
stretch, on one traced tick: a replay of the run that ran, assigned greedily
pair by pair (project/2026-11-27-typed-backend-design.md ▸ Step 4.6; leaf
UUXfDd).

Usage:
  python3 -I scripts/hold_pairs_model.py TRACE.json [--regs bc|bcde] [--strict] [--straight]

TRACE.json is `tick_shapes.py ROM … --json TRACE.json`. A pair is two accesses
of one byte in one stretch (an activation between calls or returns), the
second a load. Holding the byte in r over the pair needs r neither read nor
written by the original code between them, and r not read after the second
before the original code writes it (on the run). Costs: a copy `ld r, a`
(1 M) at the pair's first access, unless that access was itself a reuse
served from r; a frame reuse `ld a, [nn]` (4 M) as `ld a, r` (1 M) saves 3; a
temporary reuse `ldh a, [n]` (3 M) saves 2, and a temporary store every later
read of which in the stretch is served, with the stretch's last access a
served read, goes (3 M). D or E used in a stretch costs push de / pop de
(7 M) once.

--strict refuses B or C where the register is not written again before the
stretch's end (no contract that B and C are dead at a call, return or jump
out); --straight refuses pairs across a taken jump. The last line is the
estimated saving in M. Being a replay, it is an upper bound wherever a join
is crossed."""
import argparse
import json
import os
import re
import sys
from collections import Counter, defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sm83_disasm  # noqa: E402

ALL = 'bcde'


def names(o):
    s = set()
    if o in ('b', 'c', 'd', 'e'):
        s.add(o)
    if o in ('bc', '[bc]'):
        s |= {'b', 'c'}
    if o in ('de', '[de]'):
        s |= {'d', 'e'}
    if o in ('[c]', '[$ff00+c]'):
        s.add('c')
    return s


def regs_of(text):
    """(reads, writes) of B, C, D, E by an instruction's decoded text."""
    op, _, rest = text.partition(' ')
    ops = [o.strip() for o in rest.split(',')] if rest else []
    if op in ('call', 'rst'):
        return set(ALL), set(ALL)
    if op in ('jp', 'jr', 'reti', 'ret'):
        return set(), set()
    if op == 'ld' and len(ops) == 2:
        d, s = ops
        r = names(s)
        w = set()
        if d.startswith('['):
            r |= names(d)
        else:
            w |= names(d)
        return r, w
    if op == 'pop':
        return set(), names(ops[0])
    if op == 'push':
        return names(ops[0]), set()
    if op in ('inc', 'dec', 'rl', 'rr', 'rlc', 'rrc', 'sla', 'sra', 'srl', 'swap'):
        n = names(ops[0])
        return n, (n if not ops[0].startswith('[') else set())
    if op in ('set', 'res') and len(ops) == 2:
        n = names(ops[1])
        return n, n
    r = set()
    for o in ops:
        r |= names(o)
    return r, set()


def model(rows, regs, strict=False, straight=False):
    """The result rows (label, what) -> count or M, and the total saving."""
    n = len(rows)
    stretch = [None] * n
    sid = defaultdict(int)
    taken = [False] * n
    for i, (text, sec, m, st, pc, act, tag) in enumerate(rows):
        stretch[i] = (act, sid[act])
        if not tag.startswith('kernel') and tag != 'trampoline' and (
                (text.startswith('call') and m >= 6) or text.startswith('ret')):
            sid[act] += 1
        if re.match(r'j[pr] ', text) and not tag.startswith('kernel') and m == sm83_disasm.cycles(text)[0]:
            t = re.fullmatch(r'j[pr] (?:(?:n?z|n?c), )?\$([0-9A-F]{4})', text)
            if not (t and int(t.group(1), 16) == pc + 3):
                taken[i] = True
    acc = defaultdict(list)
    for i, (text, sec, m, st, pc, act, tag) in enumerate(rows):
        if tag in ('frame load/store', 'pass value'):
            mm = re.fullmatch(r'ld (?:a, \[\$([0-9A-F]{4})\]|\[\$([0-9A-F]{4})\], a)', text)
            if mm:
                acc[(stretch[i], 'x' + (mm.group(1) or mm.group(2)))].append((i, 'frame', bool(mm.group(1))))
        if tag == 'temps':
            mm = re.fullmatch(r'ldh (?:\[\$([0-9A-F]{2})\], a|a, \[\$([0-9A-F]{2})\])', text)
            if mm:
                acc[(stretch[i], 't' + (mm.group(1) or mm.group(2)))].append((i, 'temp', bool(mm.group(2))))
    by_act = defaultdict(list)
    for i, row in enumerate(rows):
        by_act[row[5]].append(i)
    pos = {}
    for act, idx in by_act.items():
        for k, j in enumerate(idx):
            pos[j] = k
    rw = [regs_of(r[0]) for r in rows]

    def free(r, act, lo, hi, st):
        idx = by_act[act]
        for j in idx[pos[lo] + 1:pos[hi]]:
            if r in rw[j][0] or r in rw[j][1]:
                return None
        for j in idx[pos[hi] + 1:]:
            if stretch[j] != st:
                return 'exit'
            if r in rw[j][0] and not rows[j][0].startswith('call'):
                return None
            if r in rw[j][1] and not rows[j][0].startswith('call'):
                return 'write'
            if rows[j][0].startswith('call') or rows[j][0].startswith('ret'):
                return 'exit'
        return 'exit'

    held = defaultdict(list)
    served = {}  # access index -> reg
    de_used = set()
    de_save = Counter()
    res = Counter()
    pairs = []
    for (st, key), xs in acc.items():
        for k in range(1, len(xs)):
            if xs[k][2]:
                pairs.append((st, key, xs, k))
    # earliest first, so a chain can continue in its register
    pairs.sort(key=lambda p: p[2][p[3]][0])
    for st, key, xs, k in pairs:
        lo, hi = xs[k - 1][0], xs[k][0]
        kind = xs[k][1]
        act = st[0]
        across = any(taken[j] for j in by_act[act][pos[lo]:pos[hi]])
        label = f"{kind}{' across a jump' if across else ''}"
        res[(label, 'reuses')] += 1
        order = [served[lo]] if lo in served else []
        order += [r for r in regs if r not in order]
        for r in order:
            if any(not (hi <= a or b <= lo) for a, b in held[(act, r)]):
                continue
            f = free(r, act, lo, hi, st)
            if f is None or (strict and f == 'exit' and r in 'bc'):
                continue
            if straight and across:
                continue
            save = 3 if kind == 'frame' else 2
            if served.get(lo) != r:
                save -= 1
            if r in 'de':
                de_save[st] += save
                de_used.add(st)
            held[(act, r)].append((lo, hi))
            served[hi] = r
            res[(label, 'held')] += 1
            res[(label, 'saving M')] += save
            res[(label, 'needs dead at an exit' if f == 'exit' else 'no contract')] += 1
            break
    # temp stores that went: every later read in the stretch served, last access served
    for (st, key), xs in acc.items():
        if xs[0][1] != 'temp':
            continue
        for k in range(len(xs)):
            if xs[k][2]:
                continue
            later = xs[k + 1:]
            if later and all(a[2] and a[0] in served for a in later[:next((q for q, a in enumerate(later) if not a[2]), len(later))]) \
                    and xs[-1][2] and xs[-1][0] in served:
                res[('temp store', 'goes, M')] += 3
    res[('push/pop de', 'stretches')] = len(de_used)
    res[('d/e', 'net M (stretches paying)')] = sum(max(0, v - 7) for v in de_save.values())
    res[('d/e', 'gross M')] = sum(de_save.values())
    total = sum(v for (a, b), v in res.items() if b in ('saving M', 'goes, M')) \
        - res[('d/e', 'gross M')] + res[('d/e', 'net M (stretches paying)')]
    return res, total


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('trace')
    ap.add_argument('--regs', default='bc', help='the registers that may hold a byte: bc or bcde')
    ap.add_argument('--strict', action='store_true')
    ap.add_argument('--straight', action='store_true')
    a = ap.parse_args()
    res, total = model(json.load(open(a.trace)), a.regs, a.strict, a.straight)
    for kk in sorted(res):
        print(f'{res[kk]:6}  {kk[0]:24} {kk[1]}')
    print('total M (b, c, temp stores; plus d/e net)', total)


if __name__ == '__main__':
    main()
