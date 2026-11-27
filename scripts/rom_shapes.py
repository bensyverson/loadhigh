#!/usr/bin/env python3
"""How often step 4's candidate shapes appear in a built ROM's compiled code, statically.

  python3 -I scripts/rom_shapes.py ROM [ROM ...]

Each ROM is built by `ldh build GAME --out DIR/NAME.gb` (its .sym and .map beside it). Every
compiled section (tick_shapes.compiled: a declaration's, not the hand-written runtime's) is
disassembled straight through from the ROM's bytes (sm83_disasm.py), its instructions sorted into
tick_shapes.classify's shapes, and the shapes tick_candidates.py counts on a traced tick counted
here as sites: an instruction's M-cycles are its taken cost. A site count says how widely a rule
would apply; only a traced tick (tick_shapes.py) says what it saves. Prints a row per ROM, and
the same-bank calls through a trampoline (a `call FarN` from a section in the bank FarN switches to).
"""
import collections
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sm83_disasm  # noqa: E402
import tick_candidates  # noqa: E402
import tick_shapes  # noqa: E402


def sweep(rom_path):
    """(rows as tick_shapes.analyse gives them, their shapes, same-bank and other trampoline call sites)."""
    rom = open(rom_path, "rb").read()
    base = os.path.splitext(rom_path)[0]
    secs = tick_shapes.map_sections(open(base + ".map").read())
    syms = {a: n for b, a, n in tick_shapes.load_sym(base + ".sym") if a < 0x4000}
    rows = []
    far = collections.Counter()
    for k, (bank, lo, hi, name) in enumerate(secs):
        if not tick_shapes.compiled(name):
            continue
        pc = lo
        while pc <= hi:
            text, n = sm83_disasm.decode(rom, bank, pc)
            rows.append((text, name, sm83_disasm.cycles(text)[0], (name,), pc, k))
            m = re.fullmatch(r"call \$([0-9A-F]{4})", text)
            if m and syms.get(int(m.group(1), 16), "").startswith("Far"):
                t = int(m.group(1), 16)
                into = sm83_disasm.decode(rom, 0, t + 3)[0]  # Far<r>: ldh a, [hCurBank] / push af / ld a, BANK
                same = into == "ld a, $%02X" % bank and lo >= 0x4000
                far["same bank" if same else "another bank or from ROM0"] += 1
            pc += n
    tags = tick_shapes.classify([(r[0], r[1], None) for r in rows])
    return rows, tags, far


def main():
    for rom in sys.argv[1:]:
        rows, tags, far = sweep(rom)
        c = tick_candidates.candidates(rows, tags, {}, {})
        print("%s: %d instructions in compiled sections; trampoline calls: %s" % (
            os.path.basename(rom), len(rows), ", ".join("%s %d" % kv for kv in sorted(far.items())) or "none"))
        keep = ("prologue: all", "copy:", "const via reg", "cp $00", "jp in jr", "jp after", "compare through",
                "temps: store", "temps: load", "inc|dec hl")
        for key in sorted(c):
            if key.startswith(keep):
                print("  %5d sites %6d M  %s" % (c[key][0], c[key][1], key))


if __name__ == "__main__":
    sys.exit(main())
