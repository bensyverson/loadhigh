"""An SM83 (Game Boy CPU) disassembler for one instruction at a time, in RGBDS spelling.

`decode(rom, bank, pc)` reads the instruction at `pc` (bank `bank` when pc is in $4000-$7FFF)
from the ROM's bytes and returns (text, length). Immediates print as `$XX`/`$XXXX`; a relative
jump prints its target address. Used by tick_shapes.py to name what each traced step ran.
"""

REGS = ["b", "c", "d", "e", "h", "l", "[hl]", "a"]
ALU = ["add", "adc", "sub", "sbc", "and", "xor", "or", "cp"]
CB = ["rlc", "rrc", "rl", "rr", "sla", "sra", "swap", "srl"]
CC = ["nz", "z", "nc", "c"]
RP = ["bc", "de", "hl", "sp"]
RP2 = ["bc", "de", "hl", "af"]

# The opcodes outside the regular blocks, by byte: (text with N for a byte, NN for a word, E for
# a relative jump's displacement).
SINGLE = {
    0x00: "nop", 0x07: "rlca", 0x08: "ld [NN], sp", 0x0F: "rrca", 0x10: "stop N", 0x17: "rla",
    0x18: "jr E", 0x1F: "rra", 0x27: "daa", 0x2F: "cpl", 0x37: "scf", 0x3F: "ccf",
    0x02: "ld [bc], a", 0x12: "ld [de], a", 0x22: "ld [hl+], a", 0x32: "ld [hl-], a",
    0x0A: "ld a, [bc]", 0x1A: "ld a, [de]", 0x2A: "ld a, [hl+]", 0x3A: "ld a, [hl-]",
    0x76: "halt", 0xC3: "jp NN", 0xC9: "ret", 0xCD: "call NN", 0xD9: "reti",
    0xE0: "ldh [N], a", 0xE2: "ldh [c], a", 0xE8: "add sp, N", 0xE9: "jp hl", 0xEA: "ld [NN], a",
    0xF0: "ldh a, [N]", 0xF2: "ldh a, [c]", 0xF3: "di", 0xF8: "ld hl, sp + N", 0xF9: "ld sp, hl",
    0xFA: "ld a, [NN]", 0xFB: "ei",
}


def _byte(rom, bank, pc):
    if pc < 0x4000:
        return rom[pc]
    return rom[bank * 0x4000 + pc - 0x4000]


def _form(op):
    """The text form of opcode `op` (without its CB second byte), with N/NN/E placeholders."""
    if op in SINGLE:
        return SINGLE[op]
    hi, mid, lo = op >> 6, (op >> 3) & 7, op & 7
    if hi == 1:
        return "ld %s, %s" % (REGS[mid], REGS[lo])
    if hi == 2:
        return "%s %s" % (ALU[mid], REGS[lo])
    if hi == 0:
        if lo == 0:
            return "jr %s, E" % CC[mid - 4]
        if lo == 1:
            return "add hl, %s" % RP[mid >> 1] if mid & 1 else "ld %s, NN" % RP[mid >> 1]
        if lo == 3:
            return ("dec %s" if mid & 1 else "inc %s") % RP[mid >> 1]
        if lo == 4:
            return "inc %s" % REGS[mid]
        if lo == 5:
            return "dec %s" % REGS[mid]
        if lo == 6:
            return "ld %s, N" % REGS[mid]
    if hi == 3:
        if lo == 0 and mid < 4:
            return "ret %s" % CC[mid]
        if lo == 1 and not mid & 1:
            return "pop %s" % RP2[mid >> 1]
        if lo == 2 and mid < 4:
            return "jp %s, NN" % CC[mid]
        if lo == 4 and mid < 4:
            return "call %s, NN" % CC[mid]
        if lo == 5 and not mid & 1:
            return "push %s" % RP2[mid >> 1]
        if lo == 6:
            return "%s N" % ALU[mid]
        if lo == 7:
            return "rst $%02X" % (mid * 8)
    return "db $%02X" % op


def decode(rom, bank, pc):
    """(text, length) of the instruction at pc; code running from RAM (pc $8000 up) is not in the ROM."""
    if pc >= 0x8000:
        return "(code in RAM)", 1
    op = _byte(rom, bank, pc)
    if op == 0xCB:
        x = _byte(rom, bank, pc + 1)
        hi, mid, lo = x >> 6, (x >> 3) & 7, x & 7
        if hi == 0:
            return "%s %s" % (CB[mid], REGS[lo]), 2
        return "%s %d, %s" % (["", "bit", "res", "set"][hi], mid, REGS[lo]), 2
    form = _form(op)
    if form.startswith("db "):
        return form, 1                 # a byte no opcode reads: its $XX must not
                                       # be taken for a placeholder, as $E3 once was
    if "NN" in form:
        v = _byte(rom, bank, pc + 1) | _byte(rom, bank, pc + 2) << 8
        return form.replace("NN", "$%04X" % v), 3
    if "N" in form:
        return form.replace("N", "$%02X" % _byte(rom, bank, pc + 1)), 2
    if "E" in form:
        d = _byte(rom, bank, pc + 1)
        d = d - 256 if d > 127 else d
        return form.replace("E", "$%04X" % (pc + 2 + d)), 2
    return form, 1


def cycles(text):
    """(M-cycles taken, M-cycles not taken) of an instruction as decode() spells it."""
    op = text.split()[0]
    args = text[len(op):].strip()
    mem = "[$" in args
    if text == "(code in RAM)":
        return 1, 1
    if op in ("rlc", "rrc", "rl", "rr", "sla", "sra", "swap", "srl", "bit", "res", "set"):
        if "[hl]" in args:
            return (3, 3) if op == "bit" else (4, 4)
        return 2, 2
    if op == "jp":
        if args == "hl":
            return 1, 1
        return (4, 3) if "," in args else (4, 4)
    if op == "jr":
        return (3, 2) if "," in args else (3, 3)
    if op == "call":
        return (6, 3) if "," in args else (6, 6)
    if op == "ret":
        return (5, 2) if args else (4, 4)
    if op in ("reti", "rst", "push"):
        return 4, 4
    if op == "pop":
        return 3, 3
    if op == "ldh":
        return (2, 2) if "[c]" in args else (3, 3)
    if op in ("inc", "dec"):
        if args == "[hl]":
            return 3, 3
        return (2, 2) if args in ("bc", "de", "hl", "sp") else (1, 1)
    if op == "add" and args.startswith("hl,"):
        return 2, 2
    if op == "add" and args.startswith("sp,"):
        return 4, 4
    if op in ("add", "adc", "sub", "sbc", "and", "xor", "or", "cp"):
        return (2, 2) if args == "[hl]" or args.startswith("$") else (1, 1)
    if op == "ld":
        d, s = [x.strip() for x in args.split(",", 1)]
        if d.startswith("[$") and s == "sp":
            return 5, 5
        if mem:
            return 4, 4
        if d in ("bc", "de", "hl", "sp") and s.startswith("$"):
            return 3, 3
        if d == "sp":
            return 2, 2
        if d == "hl":
            return 3, 3
        if d == "[hl]" and s.startswith("$"):
            return 3, 3
        if d.startswith("[") or s.startswith("["):
            return 2, 2
        if s.startswith("$"):
            return 2, 2
        return 1, 1
    if op == "stop":
        return 1, 1
    return 1, 1
