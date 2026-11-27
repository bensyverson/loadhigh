"""The counts behind step 4's candidates, read off one tick's placed steps (tick_shapes.py).

`candidates(rows, tags, bank_of)` walks the steps as tick_shapes.analyse gives them, (text,
section, M, stack, pc, activation), with each step's shape, and returns a Counter of
"what: detail" -> (count, M-cycles). Each estimate in project/2026-11-27-typed-backend-design.md
▸ Step 4 multiplies one of these by a per-instance saving from the SM83 cost table.
"""
import collections
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sm83_disasm  # noqa: E402

A_WRITERS = re.compile(r"ld a, .*|ldh a, .*|(add|adc|sub|sbc|and|or|xor) .*|(inc|dec) a|pop af|r[lr]c?a|cpl|daa"
                       r"|(rlc|rrc|rl|rr|sla|sra|srl|swap) a|call .*|rst .*")
HL_WRITERS = re.compile(r"ld (h|l|hl), .*|add hl, .*|pop hl|inc h|dec h|ld hl, sp.*")


def _jump_target(text):
    m = re.fullmatch(r"j[pr] (?:(?:n?z|n?c), )?\$([0-9A-F]{4})", text)
    return int(m.group(1), 16) if m else None


def candidates(rows, tags, bank_of, frames):
    c = collections.defaultdict(lambda: [0, 0])

    def kind(x, sec):
        """Whose byte x is, from the routine in section sec: its own frame, another's, or a global."""
        for name, (lo, hi) in frames.items():
            if lo <= x < hi:
                return "its own frame" if sec.endswith(":" + name) else "another routine's frame"
        return "a global"

    def add(key, m, n=1):
        c[key][0] += n
        c[key][1] += m

    state = {}
    n = len(rows)
    a_holds = None
    for i in range(n):
        text, sec, m, st, pc, act = rows[i]
        tag = tags[i]
        s = state.setdefault(act, {"hl": None, "why": "entry", "loaded": set(), "since_call": set(),
                                   "frame": set(), "temps": set(), "jumps": 0, "at": {}})
        # A taken jump, other than a one-byte skip (`jr nc, @+3` over an `inc h`), which joins no path
        # a register's value could differ on.
        if re.match(r"j[pr] ", text) and m == sm83_disasm.cycles(text)[0] and not tag.startswith("kernel") \
                and _jump_target(text) != pc + 3:
            s["jumps"] += 1

        def across(key):
            """' (across a taken jump)' when this run jumped since it last touched key."""
            was, s["at"][key] = s["at"].get(key), s["jumps"]
            return "" if was is None or was == s["jumps"] else " (across a taken jump)"

        # A trampoline entered from code in the bank it switches to.
        if "trampolines" in sec and re.fullmatch(r"ld a, \$[0-9A-F]{2}", text) and i + 1 < n \
                and rows[i + 1][0] == "ldh [$E1], a":
            caller = next((x for x in reversed(st[:-1]) if "trampolines" not in x), "?")
            same = bank_of.get(caller) == int(text[-2:], 16)
            add("trampoline: %s" % ("same bank as the caller" if same else "another bank"), 36)
        mm = re.fullmatch(r"ld a, (\$[0-9A-F]{2})|xor a", text)
        if mm:
            k = mm.group(1) or "$00"
            if a_holds == k and not tag.startswith("kernel"):
                add("ld a, n|xor a when A already held n", m)
            a_holds = k
        elif A_WRITERS.fullmatch(text) or i == 0 or rows[i - 1][5] != act:
            a_holds = None
        if tag.startswith("kernel") or tag == "trampoline":
            continue
        if re.fullmatch(r"(sla|sra|srl|rl|rr) \[hl\]", text):
            add("a shift done in memory (sla|sra|srl|rl|rr [hl], 4 M; on a register, 2 M)", m)
        if text.startswith("call") and m >= 6:
            s.update(hl=None, why="call", since_call=set(), frame=set(), temps=set())
            continue
        if tag == "prologue" and text.startswith("ld hl, $"):
            p = int(text[-4:], 16)
            j, cost = i, 0
            while j < n and tags[j] == "prologue" and (j == i or not rows[j][0].startswith("ld hl, $")):
                cost += rows[j][2]
                j += 1
            where = across(("p", p))
            if s["hl"] == p:
                why = "HL already held it" + where
            elif p in s["since_call"]:
                why = "HL taken by %s since" % s["why"] + where
            elif p in s["loaded"]:
                why = "a call since it was loaded"
            else:
                why = "first use in the routine's run"
            add("prologue: " + why, cost)
            add("prologue: all", cost)
            # A copy between two pointers: a field read through one, stored through another.
            if j + 1 < n and rows[j][0] == "ld a, [hl]":
                k = j + 1
                if k < n and re.fullmatch(r"ld [bcde], a", rows[k][0]):
                    k += 1
                if k < n and tags[k] == "prologue" and rows[k][0].startswith("ld hl, $") and rows[k][0] != text:
                    q = k
                    while q < n and tags[q] == "prologue" and (q == k or not rows[q][0].startswith("ld hl, $")):
                        q += 1
                    if q < n and re.fullmatch(r"ld \[hl\], [abcde]", rows[q][0]):
                        add("copy: a byte read through one pointer and stored through another",
                            sum(r[2] for r in rows[i:q + 1]))
            s["hl"], s["why"] = p, "another pointer"
            s["loaded"].add(p)
            s["since_call"].add(p)
            continue
        if tag not in ("prologue", "hl step") and HL_WRITERS.fullmatch(text):
            s["hl"], s["why"] = None, "other code"
        if tag in ("frame load/store", "pass value"):
            mm = re.fullmatch(r"ld (?:a, \[\$([0-9A-F]{4})\]|\[\$([0-9A-F]{4})\], a)", text)
            if mm and mm.group(1):
                x = int(mm.group(1), 16)
                where = across(("x", x))
                add("frame load: of a byte loaded or stored since the last call" + where if x in s["frame"]
                    else "frame load: first since the last call", m)
                add("frame load: from " + kind(x, sec), m)
                s["frame"].add(x)
            elif mm:
                s["frame"].add(int(mm.group(2), 16))
                across(("x", int(mm.group(2), 16)))
                add("frame store: to " + kind(int(mm.group(2), 16), sec), m)
        if tag == "temps":
            mm = re.fullmatch(r"ldh (?:\[\$([0-9A-F]{2})\], a|a, \[\$([0-9A-F]{2})\])", text)
            if mm.group(1):
                add("temps: store", m)
            else:
                add("temps: load", m)
        if text == "cp $00":
            add("cp $00 (and a is 1 M less)", m)
        if text in ("inc hl", "dec hl") and tag == "hl step":
            add("inc|dec hl stepping a field (inc|dec l is 1 M less)", m)
        if tag == "const via reg":
            add("const via reg: ld a, n|xor a / ld r, a before ld [hl], r", m)
        t = _jump_target(text)
        if t is not None and text.startswith("jp"):
            if -128 <= t - (pc + 2) <= 127:
                add("jp in jr's reach (jr is 1 M less taken or not)", m)
        if re.fullmatch(r"jp \$[0-9A-F]{4}", text) and i > 0 and re.fullmatch(r"j[pr] (n?z|n?c), .*", rows[i - 1][0]):
            add("jp after a not-taken conditional jump", m + rows[i - 1][2])
        if re.fullmatch(r"jp \$[0-9A-F]{4}", text) and i > 0 and re.fullmatch(r"jp \$[0-9A-F]{4}", rows[i - 1][0]):
            add("jp landing on a jp", m)
        # A compare through B and C: ld b, a / ld a, X / ld c, a / ld a, b / cp c
        if text == "cp c" and i >= 4 and rows[i - 1][0] == "ld a, b" and rows[i - 2][0] == "ld c, a" \
                and rows[i - 4][0] == "ld b, a":
            add("compare through B and C (ld b, a / ld a, X / ld c, a / ld a, b / cp c)",
                sum(r[2] for r in rows[i - 4:i + 1]))
    store_fates(rows, tags, c, kind)
    return c


ACCESS = re.compile(r"ldh? (?:a, \[\$([0-9A-F]{2,4})\]|\[\$([0-9A-F]{2,4})\], a)")


def store_fates(rows, tags, c, frames_kind):
    """What became of each store to a fixed address (a frame, a global, a temporary).

    Its fate is the next access to the same byte anywhere in the tick: overwritten first (dead
    on this path), read by the same run of the same routine before it calls anything (a register
    could have held it), or read later (after a call, or by another routine). Only direct
    accesses by address are seen; a byte read through a pointer is missed, so "dead" is an upper bound.
    """
    n = len(rows)
    acc = []
    for i, (row, tag) in enumerate(zip(rows, tags)):
        mm = ACCESS.fullmatch(row[0])
        if mm:
            x = int(mm.group(1) or mm.group(2), 16)
            x = x + 0xFF00 if x < 0x100 else x
            acc.append((i, x, mm.group(2) is not None))
        mm = re.fullmatch(r"ld hl, \$([0-9A-F]{4})", row[0])
        if mm and i + 1 < n:
            # HL named a fixed byte: what the next instruction does through it
            x, after = int(mm.group(1), 16), rows[i + 1][0]
            if after == "ld a, [hl+]":
                acc += [(i, x, False), (i, x + 1, False)]
            elif after.startswith("ld [hl"):
                acc.append((i, x, True))
            elif "[hl" in after:
                acc.append((i, x, False))
    nxt = {}
    fate = [None] * len(acc)
    for k in range(len(acc) - 1, -1, -1):
        i, x, store = acc[k]
        fate[k] = nxt.get(x)
        nxt[x] = k
    for k, (i, x, store) in enumerate(acc):
        if not store or tags[i].startswith("kernel") or tags[i] == "trampoline":
            continue
        what = "temps" if 0xFF80 <= x else "frame store to " + frames_kind(x, rows[i][1])
        f = fate[k]
        if f is None:
            why = "never read again in the tick"
        elif acc[f][2]:
            why = "overwritten before it is read"
        else:
            j = acc[f][0]
            called = any(r[0].startswith("call") and r[2] >= 6 for r in rows[i:j])
            same = rows[j][5] == rows[i][5]
            why = "read by the same run before a call" if same and not called else "read after a call or by another routine"
        c["fate: %s: %s" % (what, why)][0] += 1
        c["fate: %s: %s" % (what, why)][1] += rows[i][2]


def show(c):
    print("\ncandidates (count, M on this tick):")
    for k in sorted(c):
        print("  %5d %6d  %s" % (c[k][0], c[k][1], k))
