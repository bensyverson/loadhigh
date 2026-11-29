#!/usr/bin/env python3
"""sm83_disasm.py against gbcli's opcode table, every opcode at once (leaf L5J4we).

Every plain and CB opcode is built into a 32 KB ROM at $0000 with distinctive
immediates (n8 = $12, n16 = $3412, r8/e8 = +2), decoded by scripts/sm83_disasm.py,
and compared with `gbcli opcode $XX` on length and taken M-cycles, and on text
after gbcli's generic operand names are filled in. The undefined $E? opcodes are
the ones that once read as two bytes, so they are the point.

  LDH_GBCLI=/opt/homebrew/bin/gbcli python3 -I scripts/opcode_crosscheck.py

Exit 1 on a mismatch, with a line naming the opcode. Needs gbcli; it is not in
the suites because of that, and `python3 -I -m unittest discover -s scripts`
freezes a sample of the same forms (test_tick_shapes.py ▸ Decode).
"""

import json
import os
import re
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import sm83_disasm as d  # noqa: E402

GB = os.environ.get("LDH_GBCLI") or "gbcli"


def gbcli(code):
    """gbcli's row for one opcode."""
    out = subprocess.run([GB, "opcode", code, "--json"], capture_output=True, text=True)
    if out.returncode != 0:
        raise SystemExit(f"gbcli opcode {code}: {out.stderr.strip() or out.stdout.strip()}")
    body = json.loads(out.stdout.splitlines()[0])
    rows = body["result"]["opcodes"]
    return rows[0] if rows else None


def rom_for(op):
    """A ROM with `op` at $0000 and its immediates behind it."""
    rom = bytearray(0x8000)
    if op <= 0xFF:
        rom[0] = op
        rom[1], rom[2], rom[3] = 0x12, 0x34, 0x12
    else:
        rom[0], rom[1] = 0xCB, op & 0xFF
        rom[2], rom[3] = 0x34, 0x12
    return bytes(rom)


def filled(text, op):
    """gbcli's asm with its placeholders filled, in the form sm83_disasm prints."""
    text = text.lower()
    if text == "illegal":
        return "db $%02X" % op
    text = (text.replace("n16", "$3412").replace("a16", "$3412")
            .replace("e8", "$12").replace("r8", "$12")
            .replace("n8", "$12").replace("a8", "$12"))
    # gbcli spells an ALU result's A; the disassembler writes RGBDS's short form.
    text = re.sub(r"^(add|adc|sub|sbc|and|xor|or|cp) a, ", r"\1 ", text)
    # A relative jump's displacement is printed as its target by the disassembler.
    text = re.sub(r"^(jr(?: [a-z]+)?),? .*$", r"\1", text)
    return " ".join(text.replace("sp+", "sp + ").split())


def mine(text):
    """The disassembler's text with the same spellings and no jump targets."""
    text = text.lower()
    if text.startswith("db "):
        return "db $%02X" % int(text[4:], 16)
    text = re.sub(r"^(jr(?: [a-z]+)?),? \$[0-9a-f]+$", r"\1", text)
    return " ".join(text.replace("sp + ", "sp + ").split())


def main():
    bad = []
    for op in list(range(0x100)) + [0xCB00 | b for b in range(0x100)]:
        if op == 0xCB:
            continue                    # the CB prefix itself; its second byte is each opcode below
        code = "$%02X" % op if op <= 0xFF else "$CB%02X" % (op & 0xFF)
        row = gbcli(code)
        if row is None:
            continue
        text, n = d.decode(rom_for(op), 0, 0)
        taken, _ = d.cycles(text)
        if row["bytes"] != n or row["t"] // 4 != taken:
            bad.append("%s: gbcli %r %d bytes %d T; mine %r %d bytes %d M"
                       % (code, row["asm"], row["bytes"], row["t"], text, n, taken))
            continue
        if op <= 0xFF and filled(row["asm"], op) != mine(text):
            bad.append("%s: gbcli %r; mine %r" % (code, filled(row["asm"], op), mine(text)))
    for line in bad:
        print(line)
    print("%d mismatches of 511 opcodes" % len(bad))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
