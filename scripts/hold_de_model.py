"""What a second pointer held in DE within a call-free stretch would save on
one traced tick (project/2026-11-27-typed-backend-design.md ▸ Step 4.6; leaf
UUXfDd).

Usage:
  python3 -I scripts/hold_de_model.py TRACE.json

TRACE.json is `tick_shapes.py ROM … --json TRACE.json`.

A stretch is an activation's run between calls (or its entry) and the next
call or return. For each stretch and each pointer cell X it prologues more
than once, model holding X in DE for the stretch:

  - overhead: push de / pop de (7 M), and the first prologue of X loads DE
    as well: `ld a, [X] / ld e, a / ld a, [X+1] / ld d, a` (10 M) then A1
    from DE, against the prologue it replaces;
  - each later prologue of X becomes A1 from DE: `ld h, d / ld a, e /
    add k / ld l, a` (5 M), `ld h, d / ld l, e` for offset 0 (2 M), and for
    a wide cell the carry `jr nc, @+3 / inc h` as it ran (+2 or +3 M);
  - (copy) a byte copied from X to another pointer Y (prologue X, ld a,
    [hl], ld c, a, prologue Y, ld [hl], c) becomes: step DE to the byte
    (`inc e` or `ld a, e / add n / ld e, a`: 1 to 4 M), `ld a, [de]` (2),
    Y's prologue as a re-offset of HL (4 M; 2 if the next byte), ld [hl],
    a (2): about 9 M against what ran.

Prints, per routine, the best cell's saving summed over its stretches, the
number of stretches with a positive saving, and the total."""
import json
import re
import sys
from collections import defaultdict


def prologues(rows):
    """Per activation, a list of stretches, each a list of
    (index, cell, cost, offset, wide, next_index) for its prologues; and
    the indexes of copies X->Y (index of X's prologue, its cost through the
    Y store)."""
    out = defaultdict(list)
    cur = {}
    n = len(rows)
    i = 0
    while i < n:
        text, sec, m, st, pc, act, tag = rows[i]
        if tag.startswith('kernel') or tag == 'trampoline':
            i += 1
            continue
        if (text.startswith('call') and m >= 6) or text.startswith('ret'):
            if act in cur:
                out[(act, sec)].append(cur.pop(act))
            i += 1
            continue
        mm = re.fullmatch(r'ld hl, \$([0-9A-F]{4})', text)
        if mm and tag == 'prologue':
            j, cost, off, wide = i, 0, 0, False
            while j < n and rows[j][6] == 'prologue' and (j == i or not rows[j][0].startswith('ld hl, $')):
                cost += rows[j][2]
                a = re.fullmatch(r'add (\d+)', rows[j][0])
                if a:
                    off = int(a.group(1))
                if rows[j][0].startswith('jr nc'):
                    wide = True
                j += 1
            cur.setdefault(act, []).append((i, mm.group(1), cost, off, wide, j, sec))
            i = j
            continue
        i += 1
    for act, s in cur.items():
        out[(act, '?')].append(s)
    return out


def copy_at(rows, p, nxt):
    """When a copy starts at prologue p (ending before nxt): the Y prologue's
    end index and the M the copy ran (X prologue to the Y store)."""
    n = len(rows)
    if nxt + 1 >= n or rows[nxt][0] != 'ld a, [hl]':
        return None
    k = nxt + 1
    if re.fullmatch(r'ld [bcde], a', rows[k][0]):
        k += 1
    if rows[k][6] != 'prologue' or not rows[k][0].startswith('ld hl, $'):
        return None
    q = k + 1
    while q < n and rows[q][6] == 'prologue' and not rows[q][0].startswith('ld hl, $'):
        q += 1
    if q < n and re.fullmatch(r'ld \[hl\], [abcde]', rows[q][0]):
        return k, sum(r[2] for r in rows[p:q + 1])
    return None


def a1_cost(off, wide, ran):
    base = 2 if off == 0 else 5
    if wide and off:
        base += 3 if ran >= 13 else 2
    return base


def model(rows):
    """Per routine section, [saving M, stretches holding, stretches]; the
    total; and [copies from the held cell, M they ran]."""
    per = prologues(rows)
    by_routine = defaultdict(lambda: [0, 0, 0])
    total = 0
    copies_total = [0, 0, 0]
    for (act, _), stretches in per.items():
        for s in stretches:
            cells = defaultdict(list)
            for p in s:
                cells[p[1]].append(p)
            best, best_cell = 0, None
            for x, ps in cells.items():
                if len(ps) < 2:
                    continue
                save = -7
                first = ps[0]
                save -= 10 + a1_cost(first[3], first[4], first[2]) - first[2]
                for p in ps[1:]:
                    save += p[2] - a1_cost(p[3], p[4], p[2])
                # copies from x: the Y prologue goes too (HL stays on Y)
                cx = 0
                for p in ps:
                    c = copy_at(rows, p[0], p[5])
                    if c:
                        k, ran = c
                        # X's prologue already counted above as A1; replace the
                        # whole copy's cost by about 9 M instead
                        y = next((q for q in s if q[0] == k), None)
                        if y:
                            save += y[2] - 4 + a1_cost(p[3], p[4], p[2]) - 5
                            cx += 1
                            copies_total[0] += 1
                            copies_total[1] += ran
                if save > best:
                    best, best_cell = save, x
            if best_cell:
                sec = s[0][6]
                by_routine[sec][0] += best
                by_routine[sec][1] += 1
                total += best
            if s:
                by_routine[s[0][6]][2] += 1
    return by_routine, total, copies_total


def main(path):
    by_routine, total, copies_total = model(json.load(open(path)))
    for sec, (save, k, nst) in sorted(by_routine.items(), key=lambda kv: -kv[1][0]):
        if save:
            print(f'{save:6} M  {k:3} of {nst:3} stretches  {sec}')
    print(f'total {total} M; copies from the held cell {copies_total[0]} (ran {copies_total[1]} M)')


if __name__ == '__main__':
    main(sys.argv[1])
