#!/usr/bin/env python3
"""One tick's M-cycles, instruction by instruction, by routine and by code shape.

  python3 -I scripts/tick_shapes.py ROM --from F [--frames N] [--routine NAME] [--json OUT]

ROM is built by `ldh build GAME --out DIR/NAME.gb` (its .sym and .map beside it). F and N are a
tick's first frame and span, from `rom_ticks.py ticks ROM --worst K`. The tool steps every
instruction of frames F..F+N-1 through `gbcli serve`, charges each the M-cycles until the next
step, reads what it was from the ROM's bytes (sm83_disasm.py, the placed code the cartridge runs,
not emit_asm's unplaced text) and prints:

  - the tick's active M-cycles, beside --frame-budget's (they must agree within an interrupt
    entry or two; the steps a HALT waits are idle and left out);
  - by routine (the .map section a step's code lies in): own M, and with callees (a call's
    cycles charged to every routine on the stack, the caller's `call` included);
  - by shape (`SHAPES`), a compiled routine's cycles split by what the code is doing, and the
    hand-written runtime's by routine;
  - the counts behind the step 4 candidates (tick_candidates.py).

--routine NAME limits the shape table to the sections whose name ends with NAME.
"""
import argparse
import collections
import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sm83_disasm  # noqa: E402
import tick_candidates  # noqa: E402

TEMPS = (0xFFAB, 0xFFB6)
# What sets HL up for a field: a prologue's or a step's instructions, none of which reads B to E.
HL_SETUP = re.compile(r"ld hl, \$[0-9A-F]{4}|ld a, \[hl\+\]|ld h, \[hl\]|(add|sub) \$[0-9A-F]{2}|ld [lh], a|ld a, [lh]"
                      r"|jr n?c, \$[0-9A-F]{4}|(inc|dec) (h|l|hl)")  # hT0..hT7 and hWide (runtime.asm): the expression temporaries

SHAPES = [
    ("trampoline", "a far call's ROM0 trampoline: bank save, switch, call, restore"),
    ("call/return", "call, ret, push, pop outside trampolines"),
    ("pass pointer", "`ld a, l / ld [F], a / ld a, h / ld [F+1], a` into the callee's frame"),
    ("pass value", "any other store into the next callee's frame, and the load that fed it"),
    ("prologue", "HL from a pointer in memory: `ld hl, P / ld a, [hl+] / ld h, [hl] / (add n) / ld l, a / (jr nc / inc h)`"),
    ("hl step", "HL moved between fields: `ld a, l / add|sub n / ld l, a (/ jr / inc|dec h)`, `inc|dec l|hl`"),
    ("index x2 in memory", "a 16-bit doubling done on hT0: `ld hl, hT0 / sla [hl] / inc l / rl [hl]`"),
    ("temps", "ldh to and from the expression temporaries hT0..hWide"),
    ("const via reg", "`ld a, n|xor a / ld r, a` whose r is only stored: `ld [hl], n` would do"),
    ("compare/test", "cp, `and a`/`or a` before a jump"),
    ("jump", "jp, jr, conditional or not"),
    ("reg move", "ld r, r'"),
    ("frame load/store", "ld a, [nn] / ld [nn], a on a frame or global"),
    ("field load/store", "through HL, BC or DE"),
    ("alu", "the arithmetic and logic left"),
    ("constant", "ld r, n; ld rr, nn left"),
    ("io", "ldh to and from the hardware registers"),
    ("other", "anything else"),
]


def read_json(path):
    with open(path) as f:
        return json.load(f)


def load_sym(path):
    """[(bank, addr, name)] from a .sym, sorted by address."""
    out = []
    with open(path) as f:
        lines = f.read().splitlines()
    for line in lines:
        m = re.match(r"([0-9a-f]{2}):([0-9a-f]{4}) (\S+)", line)
        if m:
            out.append((int(m.group(1), 16), int(m.group(2), 16), m.group(3)))
    return sorted(out, key=lambda s: (s[1], s[0]))


def frames_of(syms):
    """{frame name (the part after wFrN_): (start, end exclusive)} from the .sym's wFrN_ labels."""
    wram = sorted({(a, n) for b, a, n in syms if 0xC000 <= a < 0xE000})
    out = {}
    for i, (a, n) in enumerate(wram):
        m = re.match(r"wFr\d+_(.*)", n)
        if m:
            out[m.group(1)] = (a, wram[i + 1][0] if i + 1 < len(wram) else 0xE000)
    return out


def map_sections(map_text):
    """The .map's ROM sections as (bank, start, end inclusive, name)."""
    out, bank = [], 0
    for line in map_text.splitlines():
        t = line.strip()
        m = re.match(r"(ROMX|ROM0) bank #(\d+):", t)
        if m:
            bank = int(m.group(2))
            continue
        if re.match(r"(WRAM|HRAM|SRAM|VRAM|OAM)", t):
            bank = None
        m = re.match(r'SECTION: \$([0-9a-f]+)-\$([0-9a-f]+).*\["(.*)"\]', t)
        if m and bank is not None:
            out.append((bank, int(m.group(1), 16), int(m.group(2), 16), m.group(3)))
    return out


def compiled(section):
    """A section the compiler made from a declaration (FILE.ldh:LINE:WHAT, LINE past 1, or <std>)."""
    m = re.search(r"(\.ldh|<std>):(\d+):", section)
    return bool(m) and (m.group(1) == "<std>" or m.group(2) != "1")


def owner(section):
    """The declaration a compiled section is named for: `sequencer.begin`, `high`."""
    return section.rsplit(":", 1)[-1]


def addr_of(text):
    m = re.search(r"\[\$([0-9A-F]{4})\]", text) or re.search(r"^ld (?:hl|bc|de), \$([0-9A-F]{4})$", text)
    return int(m.group(1), 16) if m else None


def classify(ins):
    """Each step's shape, given [(text, section, callee frame range or None)] in run order.

    Multi-instruction shapes are matched first, then each instruction alone. `callee` is the
    frame of the routine this step's routine calls next (None when it calls nothing more).
    """
    n = len(ins)
    tag = [None] * n
    t = [x[0] for x in ins]

    def is_(i, pat):
        return i < n and re.fullmatch(pat, t[i]) is not None

    def mark(lo, hi, shape):
        for k in range(lo, hi):
            if tag[k] is None:
                tag[k] = shape

    for i in range(n):
        if tag[i] is not None:
            continue
        sec, callee = ins[i][1], ins[i][2]
        if not compiled(sec):
            if "trampolines" in sec:
                tag[i] = "trampoline"
            else:
                tag[i] = "kernel: " + sec.rsplit("/", 1)[-1]
            continue
        a = addr_of(t[i])
        in_callee = lambda x: callee is not None and x is not None and callee[0] <= x < callee[1]
        # The callee's pointer argument: ld a, l / ld [F], a / ld a, h / ld [F+1], a
        if t[i] == "ld a, l" and is_(i + 1, r"ld \[\$[0-9A-F]{4}\], a") and in_callee(addr_of(t[i + 1])) \
                and is_(i + 2, "ld a, h") and is_(i + 3, r"ld \[\$[0-9A-F]{4}\], a"):
            mark(i, i + 4, "pass pointer")
            continue
        if re.fullmatch(r"ld \[\$[0-9A-F]{4}\], a", t[i]) and in_callee(a):
            tag[i] = "pass value"
            if i > 0 and tag[i - 1] in ("frame load/store", "constant", "field load/store", "reg move"):
                tag[i - 1] = "pass value"
            continue
        # A prologue: ld hl, P / ld a, [hl+] / ld h, [hl] / (add n) / ld l, a / (jr nc / inc h)
        if re.fullmatch(r"ld hl, \$[0-9A-F]{4}", t[i]) and is_(i + 1, r"ld a, \[hl\+\]") and is_(i + 2, r"ld h, \[hl\]"):
            j = i + 3
            if is_(j, r"add \$[0-9A-F]{2}"):
                j += 1
            if is_(j, "ld l, a"):
                j += 1
                if is_(j, r"jr nc, \$[0-9A-F]{4}"):
                    j += 1
                    if is_(j, "inc h"):
                        j += 1
                mark(i, j, "prologue")
                continue
        # HL moved between fields
        if t[i] == "ld a, l" and is_(i + 1, r"(add|sub) \$[0-9A-F]{2}") and is_(i + 2, "ld l, a"):
            j = i + 3
            if is_(j, r"jr n?c, \$[0-9A-F]{4}"):
                j += 1
                if is_(j, "(inc|dec) h"):
                    j += 1
            mark(i, j, "hl step")
            continue
        if re.fullmatch(r"(inc|dec) (l|hl)", t[i]):
            tag[i] = "hl step"
            continue
        if t[i] == "ld hl, $FFAB" and is_(i + 1, r"sla \[hl\]") and is_(i + 2, "inc l") and is_(i + 3, r"rl \[hl\]"):
            mark(i, i + 4, "index x2 in memory")
            continue
        m = re.fullmatch(r"ldh (?:\[\$([0-9A-F]{2})\], a|a, \[\$([0-9A-F]{2})\])", t[i])
        if m:
            x = 0xFF00 + int(m.group(1) or m.group(2), 16)
            tag[i] = "temps" if TEMPS[0] <= x <= TEMPS[1] else "io"
            continue
        if re.fullmatch(r"ld a, \$[0-9A-F]{2}|xor a", t[i]) and i + 2 < n:
            m = re.fullmatch(r"ld ([bcde]), a", t[i + 1])
            # the register is only stored, through HL, after at most HL's own setting up
            j = i + 2
            while j < n and j < i + 14 and HL_SETUP.fullmatch(t[j]):
                j += 1
            if m and j < n and t[j] == "ld [hl], %s" % m.group(1):
                mark(i, i + 2, "const via reg")
                continue
        op = t[i].split()[0]
        if op in ("call", "ret", "reti", "push", "pop", "rst"):
            tag[i] = "call/return"
        elif op in ("jp", "jr"):
            tag[i] = "jump"
        elif op == "cp" or (t[i] in ("and a", "or a") and is_(i + 1, r"j[pr] .*")):
            tag[i] = "compare/test"
        elif re.fullmatch(r"ld [abcdehl], [abcdehl]", t[i]):
            tag[i] = "reg move"
        elif re.fullmatch(r"ld (\[\$[0-9A-F]{4}\], a|a, \[\$[0-9A-F]{4}\])", t[i]):
            tag[i] = "frame load/store"
        elif "[hl" in t[i] or "[bc]" in t[i] or "[de]" in t[i]:
            tag[i] = "field load/store" if op == "ld" else "alu"
        elif re.fullmatch(r"ld [a-z]+, \$[0-9A-F]+", t[i]):
            tag[i] = "constant"
        elif op in ("add", "adc", "sub", "sbc", "and", "or", "xor", "inc", "dec", "sla", "sra", "srl", "rl", "rr",
                    "rlc", "rrc", "rla", "rra", "rlca", "rrca", "swap", "bit", "res", "set", "cpl", "scf", "ccf", "daa"):
            tag[i] = "alu"
        else:
            tag[i] = "other"
    return tag


class Serve:
    def __init__(self, rom):
        folder, name = os.path.split(os.path.abspath(rom))
        self.p = subprocess.Popen(["gbcli", "serve", "--ephemeral", "--session", "ts", "--rom", name, "--dir", folder],
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
        self.n = 0

    def ask(self, op, args=None):
        self.n += 1
        self.p.stdin.write(json.dumps({"id": str(self.n), "op": op, "args": args or {}}) + "\n")
        r = json.loads(self.p.stdout.readline())
        if not r["ok"]:
            raise SystemExit("gbcli %s: %s" % (op, r["error"]["message"]))
        return r["result"]

    def close(self):
        self.p.stdin.close()
        self.p.wait()


def trace(rom, first, frames):
    """[(pc, bank, T)] for each instruction run in frames first..first+frames-1, and the budget's frames."""
    s = Serve(rom)
    stop = s.ask("run", {"frames": first, "checkpoint": "start"})["stop"]
    budget = s.ask("run", {"frames": frames, "frame_budget": True})["frame_budget"]["frames"]
    s.ask("restore", {"name": "start"})
    steps, end = [], stop["time"]["frame"] + frames
    pc, bank, t = stop["pc"], stop["bank"], stop["time"]["t"]
    while True:
        nxt = s.ask("step")["stop"]
        steps.append((pc, bank, nxt["time"]["t"] - t))
        pc, bank, t = nxt["pc"], nxt["bank"], nxt["time"]["t"]
        if nxt["time"]["frame"] >= end:
            break
    s.close()
    return steps, budget


def ticks_is(rom, n):
    """gbcli's test that the layout's tick counter reads n (a u16 or u32 at its address)."""
    layout = read_json(os.path.splitext(rom)[0] + ".layout.json")
    a = int(layout["ticks"]["address"].lstrip("$"), 16)
    if layout["ticks"]["type"] == "u32":
        return "u16[$%04X] == %d && u16[$%04X] == %d" % (a, n & 0xFFFF, a + 2, n >> 16)
    return "u16[$%04X] == %d" % (a, n)


def tick_writes(rom, input_, tick):
    """The pokes input.json (crates/ldh/examples/tick_costs.rs's input) makes as `tick` begins, as gbcli writes."""
    layout = read_json(os.path.splitext(rom)[0] + ".layout.json")
    width = {"u8": 1, "i8": 1, "bool": 1, "u16": 2, "i16": 2, "px": 2, "fx": 2}
    out = []
    for t, pokes in input_.get("pokes", []):
        if t != tick:
            continue
        for path, raw in pokes:
            f = layout[path]
            out.append({"kind": "poke", "target": f["address"],
                        "bytes": (raw & 0xFFFFFFFF).to_bytes(4, "little")[:width[f["type"]]].hex()})
    return out


def tick_keys(input_, tick):
    """The key tokens that change the held set as `tick` begins."""
    held, now = set(), None
    for t, buttons in input_.get("keys", []):
        if t > tick:
            break
        prev, held = held, set(buttons)
        now = (prev, held) if t == tick else None
    if not now:
        return []
    prev, held = now
    return ["%s@0" % b.upper() for b in sorted(held - prev)] + ["-%s@0" % b.upper() for b in sorted(prev - held)]


def trace_tick(rom, input_path, tick):
    """[(pc, bank, T)] for each instruction of tick `tick`, driven as ldh measure drives it: from the
    stop where the tick counter reads `tick` to the one where it reads one more, each tick's pokes and
    keys applied as it begins; and that tick's --frame-budget."""
    input_ = read_json(input_path) if input_path else {}
    s = Serve(rom)
    s.ask("run", {"until": ticks_is(rom, 0), "frames": 600})
    for k in range(tick):
        s.ask("run", {"until": ticks_is(rom, k + 1), "frames": 120, "writes": tick_writes(rom, input_, k),
                      "keys": tick_keys(input_, k)})
    if tick_writes(rom, input_, tick):
        s.ask("write", {"writes": tick_writes(rom, input_, tick)})
    stop = s.ask("run", {"instructions": 1, "keys": tick_keys(input_, tick), "checkpoint": "start"})["stop"]
    budget = s.ask("run", {"until": ticks_is(rom, tick + 1), "frames": 120, "frame_budget": True})["frame_budget"]["frames"]
    s.ask("restore", {"name": "start"})
    # The instruction the one-instruction run made is the tick's first; its cost is not known,
    # so the tick is traced from the second, and the first is charged by the budget's difference.
    steps = []
    pc, bank, t = stop["pc"], stop["bank"], stop["time"]["t"]
    while True:
        nxt = s.ask("step")["stop"]
        steps.append((pc, bank, nxt["time"]["t"] - t))
        pc, bank, t = nxt["pc"], nxt["bank"], nxt["time"]["t"]
        if s.ask("read", {"reads": [ticks_is(rom, tick + 1)]})["reads"][0]["value"]:
            break
    s.close()
    return steps, budget


def drop_idle(steps, texts):
    """The steps with the ones a HALT waits taken out: after a `halt`, the steps at the next address until it moves on."""
    out, halted = [], None
    for (pc, bank, t), text in zip(steps, texts):
        if halted is not None and pc == halted:
            continue
        halted = pc + 1 if text == "halt" else None
        out.append(((pc, bank, t), text))
    return out


def analyse(rom_path, steps):
    """Each active step as (text, section, M, stack of sections), and the call structure resolved."""
    rom = open(rom_path, "rb").read()
    base = os.path.splitext(rom_path)[0]
    secs = map_sections(open(base + ".map").read())
    frames = frames_of(load_sym(base + ".sym"))

    def where(bank, pc):
        bank = 0 if pc < 0x4000 else bank
        for b, lo, hi, name in secs:
            if b == bank and lo <= pc <= hi:
                return name
        return "?"

    texts = [sm83_disasm.decode(rom, b, pc)[0] for pc, b, _ in steps]
    live = drop_idle(steps, texts)
    rows, stack, acts, entered = [], ["(tick)"], [0], False
    for (pc, bank, t), text in live:
        sec = where(bank, pc)
        if entered or pc in (0x40, 0x48, 0x50, 0x58, 0x60):
            stack.append(sec)
            acts.append(len(rows))
        stack[-1] = sec
        m = t // 4
        rows.append((text, sec, m, tuple(stack), pc, acts[-1]))
        # A taken call (6 M) or a restart enters; a taken return (ret 4, reti 4, ret cc 5) leaves.
        entered = (text.startswith("call") and m >= 6) or text.startswith("rst")
        if (text in ("ret", "reti") or (text.startswith("ret ") and m >= 5)) and len(stack) > 1:
            stack.pop()
            acts.pop()
    # The routine each compiled step's routine calls next, through any trampoline: its frame.
    nxt_callee = [None] * len(rows)
    pending = {}
    for i in range(len(rows) - 1, -1, -1):
        text, sec, _, st = rows[i][:4]
        depth = len(st)
        nxt_callee[i] = pending.get(depth)
        if i + 1 < len(rows) and text.startswith("call") and len(rows[i + 1][3]) == depth + 1:
            callee = rows[i + 1][1]
            k = i + 1
            while "trampolines" in callee and k + 1 < len(rows):
                k += 1
                callee = rows[k][1]
            pending[depth] = frames.get(owner(callee)) if compiled(callee) else None
        # leaving the routine: what it called after this point is not this entry's
        if i > 0 and len(rows[i - 1][3]) < depth:
            pending.pop(depth, None)
    tags = classify([(r[0], r[1], c) for r, c in zip(rows, nxt_callee)])
    return rows, tags, {name: b for b, lo, hi, name in secs}, frames


def report(rows, tags, budget, only=None):
    active = sum(f["active_t"] for f in budget) // 4
    print("active: %d M by the steps, %d M by --frame-budget (%d instructions)" % (sum(r[2] for r in rows), active, len(rows)))
    own, incl = collections.Counter(), collections.Counter()
    for text, sec, m, st in (r[:4] for r in rows):
        own[sec] += m
        for s in set(st):
            incl[s] += m
    print("\nby routine (own, with callees):")
    for sec, m in own.most_common(30):
        print("  %6d %6d  %s" % (m, incl[sec], sec.rsplit("/", 1)[-1]))
    shape = collections.Counter()
    by_sec = collections.defaultdict(collections.Counter)
    for (text, sec, m, st), tag in zip((r[:4] for r in rows), tags):
        if only and not sec.endswith(only):
            continue
        k = tag if not tag.startswith("kernel") else "kernel (hand-written runtime)"
        shape[k] += m
        by_sec[k][sec.rsplit("/", 1)[-1] if tag.startswith("kernel") else owner(sec)] += m
    total = sum(shape.values())
    print("\nby shape%s (M, share, top routines):" % (" in " + only if only else ""))
    for k, m in shape.most_common():
        top = ", ".join("%s %d" % (s, v) for s, v in by_sec[k].most_common(4))
        print("  %6d %5.1f%%  %-30s %s" % (m, 100 * m / max(total, 1), k, top))
    print("  %6d        total" % total)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("rom")
    ap.add_argument("--from", dest="first", type=int, help="the tick's first frame (a frame-counted tick)")
    ap.add_argument("--tick", type=int, help="or the tick by the layout's counter, driven as ldh measure drives it")
    ap.add_argument("--input", help="with --tick: an input.json of keys and pokes (scripts/r7_figures.py writes them)")
    ap.add_argument("--frames", type=int, default=2)
    ap.add_argument("--routine", help="the shape table for the sections whose name ends with this only")
    ap.add_argument("--json", help="write every active step (text, section, M, stack, shape) to this file")
    a = ap.parse_args()
    steps, budget = trace_tick(a.rom, a.input, a.tick) if a.tick is not None else trace(a.rom, a.first, a.frames)
    rows, tags, bank_of, frames = analyse(a.rom, steps)
    report(rows, tags, budget, a.routine)
    tick_candidates.show(tick_candidates.candidates(rows, tags, bank_of, frames))
    if a.json:
        json.dump([list(r) + [t] for r, t in zip(rows, tags)], open(a.json, "w"))


if __name__ == "__main__":
    sys.exit(main())
