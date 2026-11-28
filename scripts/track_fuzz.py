"""Differential fuzz of ldh-gb's register tracker against a small SM83 model.

Generates random bank-1 sections (loads and stores of work RAM and HRAM,
A1 and pointer prologues, `inc hl`/`dec hl`, forward branches, loops with
back edges, nested loops, layout-only back jumps, `@+3` skips, labels a
table names, the expression temporaries: stores and loads of hT0 and
hWide under every spelling the emitter writes, through HL and `[c]`, and
calls of a routine that reads every one, `jp cc, A` / `jp B` pairs with A
next or out of line, chains of jumps to jumps, byte copies between two
pointers, reads and writes of D and E and through `[de]`, `push`/`pop`
pairs, F1's `pop hl` / `push hl`, reads and writes of B and C, bytes
and temporaries loaded or stored and loaded again, straight and across a
join of plain labels, and, where the switches
hold the contract at exits (`temps-exits`), `ret cc`, jumps to another
bank-1 section's label and to a ROM0 label that reads every temporary),
runs each through the
tracker and the jump rewrites (crates/ldh/examples/track_probe.rs) and
runs the original and the rewritten text on the model
from the same random memory and registers. A HARD mismatch (memory, B
to L at the end, or a stack pointer not back where it began at the
return) is a bug; a soft one (A or the flags at the end) is the
generator breaking the lowering's promise that neither is live where an
LIR block's label begins, which the tracker relies on. Under the contract
at exits (06 ▸ LIR, Revision 1938) the model reads no temporary at a
return or at a jump into another bank-1 section, so the temporaries are
left out of the final comparison; a ROM0 target still reads them all.
The generator keeps patterns.md §1's promise of B and C (step 4.6b):
after every LIR block label they are written before anything reads
them, right after the label or after its first line when that line
leaves them alone, so a reload the tracker serves from B across the
label reads it before the write.

Ported from the tracker reviewer's scratch fuzzer (leaf g1BPEM).

usage: python3 -I scripts/track_fuzz.py SEED COUNT [SWITCHES]
SWITCHES as track_probe takes them: default, off, all, or a comma list of
meet, loops, relations, hl, reoffset, live, a-holds, temps, temps-exits,
layout, thread, relax, hold-de, hold-bytes (`default,hold-de` starts from
the default).
Exits 1 on any hard mismatch.

Pointer cells: $CC00 holds a pointee that may cross a page (the wide
form, offsets up to 255); $CC02 one low in its page (flat, offsets up to
$BF); $CC04 one at its page's end (flat, offsets up to 3, so a few
`inc hl` past the last one cross the page, which the flat form forbids
a step of `L` alone to follow).
"""
import random
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target" / "debug" / "examples" / "track_probe"

VARS = [0xC010, 0xC011, 0xC012]
# runtime.asm's layout: hWide's four bytes follow hT0's eight.
HT0, HWIDE = 0xFF90, 0xFF98
# Where the model's `call Peek` leaves what it read of the temporaries.
PEEK = 0xC0FE
HEADER = '\nSECTION "t", ROMX, BANK[1]\nS0_B0:'
STEPS = 100_000
# The stack starts here and grows down into a page nothing else uses,
# which the comparison leaves out: a push the original did not make
# writes there.
SP0 = 0xE000
STACK_PAGE = 0xDF00


def contract(switches):
    """Whether the switches hold the contract at exits (Switches::DEFAULT
    and `all` do)."""
    return switches in ("default", "all") or "temps-exits" in switches.split(",")


# Under the contract: another bank-1 section's label, where no temporary
# is live, and a ROM0 label, which reads every one (the model runs it as
# `call Peek` and stops). The sections' names start with "d", which the
# model's parse leaves out.
EXIT_SECTIONS = '\n\nSECTION "du", ROMX, BANK[1]\nU0:\n\tret\n\nSECTION "dk", ROM0\nOut0:\n\tret'


def gen(rng, exits=False):
    lines = []
    pending = []  # labels jumped to, not yet placed
    placed = []  # labels placed, for layout-only back jumps
    nxt = [1]
    named = []
    depth = [0]
    outline = []  # labels of out-of-line blocks a pair or a chain jumps to

    def newlabel(plain=False):
        n = nxt[0]
        nxt[0] += 1
        return f"Lp{n}" if plain else f"S0_B{n}"

    def jump_to():
        if pending and rng.random() < 0.5:
            return rng.choice(pending)
        lab = newlabel()
        pending.append(lab)
        return lab

    def flat(cell=None):
        """A flat prologue: offsets the cell's pointee keeps on its page."""
        if cell is None:
            cell, top = rng.choice([(0xCC02, 14), (0xCC02, 0xC0), (0xCC04, 4)])
        else:
            top = 4 if cell == 0xCC04 else rng.choice([14, 0xC0])
        k = rng.randrange(0, top)
        if k == 0:
            return [f"\tld hl, ${cell:04X}", "\tld a, [hl+]", "\tld h, [hl]", "\tld l, a"]
        return [f"\tld hl, ${cell:04X}", "\tld a, [hl+]", "\tld h, [hl]", f"\tadd {k}", "\tld l, a"]

    def wide():
        """A prologue for a pointee that may cross a page."""
        k = rng.randrange(0, 14) if rng.random() < 0.6 else rng.randrange(0, 256)
        if k == 0:
            return ["\tld hl, $CC00", "\tld a, [hl+]", "\tld h, [hl]", "\tld l, a"]
        return ["\tld hl, $CC00", "\tld a, [hl+]", "\tld h, [hl]", f"\tadd {k}", "\tld l, a", "\tjr nc, @+3", "\tinc h"]

    def prologue(cell, k):
        """A prologue for offset `k` of the pointer in `cell`, in its form."""
        if cell == 0xCC00:
            head = ["\tld hl, $CC00", "\tld a, [hl+]", "\tld h, [hl]"]
            return head + (["\tld l, a"] if k == 0 else [f"\tadd {k}", "\tld l, a", "\tjr nc, @+3", "\tinc h"])
        head = [f"\tld hl, ${cell:04X}", "\tld a, [hl+]", "\tld h, [hl]"]
        return head + (["\tld l, a"] if k == 0 else [f"\tadd {k}", "\tld l, a"])

    def offset(cell, k=None):
        """An offset the cell's form allows, near `k` when given."""
        top = {0xCC00: 256, 0xCC02: 0xC0, 0xCC04: 4}[cell]
        if k is not None and rng.random() < 0.7:
            return max(0, min(top - 1, k + rng.choice([1, 1, 1, 2, 3, -1, -2, 5, 30])))
        return rng.randrange(0, 14 if top > 14 and rng.random() < 0.6 else top)

    def hold():
        """What step 4.6a holds a pointer in DE for, and what ends it."""
        r = rng.random()
        if r < 0.5:
            # Bytes copied from one pointer's pointee to another's, with
            # now and then something between that ends or spoils a region.
            src, dst = rng.choice([(0xCC02, 0xCC00), (0xCC00, 0xCC02), (0xCC00, 0xCC04), (0xCC04, 0xCC00), (0xCC02, 0xCC04)])
            ks, kd = offset(src), offset(dst)
            out = []
            for _ in range(rng.randrange(2, 6)):
                out += prologue(src, ks) + ["\tld a, [hl]", "\tld c, a"] + prologue(dst, kd) + ["\tld [hl], c"]
                if rng.random() < 0.3:
                    out += rng.choice([
                        ["\tcall Peek"],
                        ["\tld a, e", "\tld [$C012], a"],
                        ["\tld h, d", "\tld a, e", "\tadd 2", "\tld l, a", "\tld a, [hl]", "\tld [$C011], a"],
                        [f"\tld a, {rng.randrange(0x40)}", f"\tld [${src:04X}], a"],
                        prologue(src, offset(src, ks)) + ["\tinc [hl]"],
                        prologue(src, offset(src, ks)) + ["\tld [hl], b"],
                        prologue(src, offset(src, ks)) + ["\tld a, [hl]", "\tinc hl", "\tld b, [hl]"],
                        ["\tpush hl", "\tld hl, $C010", "\tpop hl"],
                        ["\tld a, [hl]", "\tcp 1", "\tjr z, @+3", "\tinc a"],
                    ])
                ks, kd = offset(src, ks), offset(dst, kd)
            return out
        if r < 0.6:  # F1's walk: DE saved, walked and restored
            return ["\tpush de", "\tld de, $C010", "\tld a, [de]", "\tinc de", "\tld [de], a", "\tpop de"]
        if r < 0.7:  # F1's owner field through the saved base
            return ["\tld hl, $C010", "\tpush hl"] + prologue(0xCC02, offset(0xCC02)) + ["\tld a, [hl]", "\tld c, a"] + \
                ["\tpop hl", "\tpush hl", "\tld a, l", "\tadd 1", "\tld l, a", "\tld [hl], c", "\tpop hl"]
        if r < 0.9:
            return rng.choice([["\tld a, [de]"], ["\tld [de], a"], ["\tld a, e"], ["\tld a, d"], ["\tinc de"],
                               ["\tinc e"], ["\tdec de"], ["\tld e, a"], ["\tld de, $C011"]])
        return rng.choice([["\tpush bc", "\tld b, 1", "\tpop bc"], ["\tpush de", "\tpop de"]])

    def reuse():
        """A byte or temporary accessed and loaded again (step 4.6b), straight
        or across a join of plain labels, with things between that write
        B or C, read them, store the byte or end what is known."""
        v = rng.choice([f"${a:04X}" for a in VARS] + ["hT0 + 1", "hT0 + 2", "hWide + 0", "hT0 + 8"])
        ld = "ldh" if v.startswith("h") else "ld"

        def mid():
            return rng.choice([["\tadd 1"], ["\tld a, 2"], [f"\tld [${rng.choice(VARS):04X}], a"], ["\tld b, 1"],
                               ["\tld c, a"], ["\tld a, [hl]"], ["\tld [hl], a"], ["\tcall Peek"], ["\tinc b"],
                               [f"\t{ld} [{v}], a"], ["\tld a, c"], ["\tadd b"], ["\tld [hl], c"], ["\tnop"]])
        out = [rng.choice([f"\t{ld} a, [{v}]", f"\t{ld} [{v}], a"])]
        if rng.random() < 0.5:
            for _ in range(rng.randrange(1, 4)):
                out += mid()
            return out + [f"\t{ld} a, [{v}]", f"\tld [${rng.choice(VARS):04X}], a"]
        a, j = newlabel(True), newlabel(True)
        again = lambda: [f"\t{ld} a, [{v}]"] if rng.random() < 0.7 else []
        out += [f"\tcp {rng.randrange(3)}", f"\tjr z, {a}"] + mid() + again() + mid()
        out += [f"\tjr {j}", a + ":"] + again() + mid()
        return out + [j + ":", f"\t{ld} a, [{v}]", f"\tld [${rng.choice(VARS):04X}], a"]

    def straight():
        """An op with no jump to a label."""
        if rng.random() < 0.15:
            return hold()
        if rng.random() < 0.12:
            return reuse()
        r = rng.random()
        if r < 0.08:
            return [f"\tld a, [${rng.choice(VARS):04X}]"]
        if r < 0.16:
            return [f"\tld [${rng.choice(VARS):04X}], a"]
        if r < 0.20:
            return [f"\tld b, {rng.randrange(4)}"]
        if r < 0.24:
            return [f"\tld a, {rng.randrange(4)}"]
        if r < 0.28:
            return [rng.choice(["\tld a, b", "\tld b, a", "\tld a, c", "\tld c, a", "\tadd b", "\tadd c",
                                "\tinc c", "\tdec b", f"\tld c, {rng.randrange(4)}"])]
        if r < 0.34:  # A1
            return ["\tld h, d", "\tld a, e", f"\tadd {rng.randrange(0, 12)}", "\tld l, a"]
        if r < 0.42:  # wide prologue
            return wide()
        if r < 0.50:  # flat prologue
            return flat()
        if r < 0.53:  # a walk off a record and a prologue for it again
            cell = rng.choice([0xCC00, 0xCC02, 0xCC04])
            first = wide() if cell == 0xCC00 else flat(cell)
            moves = [rng.choice(["\tinc hl", "\tdec hl"]) for _ in range(rng.randrange(1, 5))]
            then = wide() if cell == 0xCC00 else flat(cell)
            return first + moves + ["\tld [hl], b"] + then + ["\tld a, [hl]", "\tld [$C012], a", "\tld a, h", "\tld [$C011], a"]
        if r < 0.57:
            return [rng.choice(["\tld a, [hl]", "\tld [hl], a", f"\tld [hl], {rng.randrange(4)}", "\tld b, [hl]", "\tld [hl], b"])]
        if r < 0.63:
            return [rng.choice(["\tinc l", "\tdec l", "\tinc hl", "\tdec hl", "\tinc hl", "\tdec hl"])]
        if r < 0.66:
            return [f"\tld hl, ${rng.choice(VARS):04X}"]
        if r < 0.68:
            return [rng.choice(["\tld a, [hl+]", "\tld [hl+], a"])]
        if r < 0.71:  # change a pointer's cell
            cell, lo, top = rng.choice([(0xCC00, 0, 0xF0), (0xCC02, 0, 0x40), (0xCC04, 0xF8, 0xFD)])
            if rng.random() < 0.67:
                return [f"\tld a, {rng.randrange(lo, top)}", f"\tld [${cell:04X}], a"]
            return [f"\tld a, {0xD0 + rng.randrange(3)}", f"\tld [${cell + 1:04X}], a"]
        if r < 0.74:  # change a byte without A
            return [f"\tld hl, ${rng.choice(VARS):04X}", rng.choice(["\tinc [hl]", "\tdec [hl]"])]
        if r < 0.77:
            return [f"\tadd {rng.randrange(3)}"]
        if r < 0.79:
            return [rng.choice(["\txor a", "\tcp a"])]
        if r < 0.84:  # a skip over one byte, the way the lowering writes it
            return [f"\tcp {rng.randrange(3)}", rng.choice(["\tjr z, @+3", "\tjr nz, @+3"]),
                    rng.choice(["\tinc a", "\tdec a", "\tinc b", "\tinc l", "\tld b, a", "\tld a, b", "\txor a"])]
        if r < 0.88:
            n = rng.randrange(4)
            return [rng.choice([f"\tldh [hT0 + {n}], a", f"\tldh a, [hT0 + {n}]", f"\tldh [hWide + {n}], a", f"\tldh a, [hWide + {n}]"])]
        if r < 0.95:
            return temps()
        return ["\tnop"]

    def temp():
        """A temporary's byte, in a spelling the emitter writes."""
        n = rng.randrange(12)
        if n >= 8 and rng.random() < 0.6:
            return "hWide" if n == 8 and rng.random() < 0.5 else f"hWide + {n - 8}"
        return "hT0" if n == 0 and rng.random() < 0.5 else f"hT0 + {n}"

    def temps():
        """Stores and loads of the temporaries, dense enough to overwrite."""
        r = rng.random()
        if r < 0.30:
            return [f"\tldh [{temp()}], a"]
        if r < 0.45:
            return [f"\tldh a, [{temp()}]"]
        if r < 0.55:  # a value through a temporary, overwritten unread or not
            t = temp()
            mid = rng.choice([[f"\tadd {rng.randrange(1, 3)}"], ["\tcall Peek"], ["\tld a, [hl]"], ["\tld [hl], b"],
                              [f"\tld hl, {t}", "\tld b, [hl]"], [f"\tld c, ${0x90 + rng.randrange(12):02X}", "\tldh a, [c]", "\tld b, a"]])
            return [f"\tldh [{t}], a", *mid, f"\tldh [{t}], a"]
        if r < 0.62:
            return [f"\tld [{temp()}], a"] if rng.random() < 0.5 else [f"\tld a, [{temp()}]"]
        if r < 0.72:  # HL at a temporary
            return [f"\tld hl, {temp()}", rng.choice(["\tld [hl], a", "\tld a, [hl]", "\tld [hl], b", "\tinc [hl]"])]
        if r < 0.80:  # `[c]` at a temporary
            return [f"\tld c, ${0x90 + rng.randrange(12):02X}", rng.choice(["\tldh [c], a", "\tldh a, [c]"])]
        if r < 0.90:
            return ["\tcall Peek"]
        return [rng.choice(["\tldh a, [$FF91]", "\tld a, [$FF9A]"])]

    def loop():
        """A loop counted in a byte of its own, with branches in its body."""
        d = depth[0]
        depth[0] += 1
        counter = f"$C0F{d:X}"
        plain = rng.random() < 0.3
        top = newlabel(plain)
        out = [f"\tld a, {rng.randrange(1, 4)}", f"\tld [{counter}], a", top + ":"]
        if not plain:
            out.append(rng.choice(["\tld a, 1", "\tld a, [$C010]", "\tld a, b"]))
        for _ in range(rng.randrange(1, 6)):
            r = rng.random()
            if r < 0.15 and depth[0] < 3:
                out += loop()
            elif r < 0.30:
                skip = newlabel()
                out += [f"\tcp {rng.randrange(3)}", rng.choice([f"\tjr z, {skip}", f"\tjp nz, {skip}"])]
                out += straight()
                out += [skip + ":", rng.choice(["\tld a, 1", "\tld a, [$C011]", "\tld a, b"])]
            else:
                out += straight()
        out += [f"\tld a, [{counter}]", "\tdec a", f"\tld [{counter}], a", f"\tjr nz, {top}"]
        depth[0] -= 1
        return out

    def out_of_line():
        """The out-of-line blocks so far, after a jump around them: each
        does a little and jumps on, or is a link of a chain of jumps, a
        conditional one now and then, which no jump may thread through."""
        around = newlabel()
        out = [f"\tjp {around}"]
        while outline:
            lab, link = outline.pop(rng.randrange(len(outline)))
            out.append(lab + ":")
            if link is None:
                out += straight()
                out.append(f"\tjp {jump_to()}")
            elif rng.random() < 0.3:
                out += [f"\tjp {rng.choice(['z', 'nz', 'c', 'nc'])}, {link}", f"\tjp {jump_to()}"]
            else:
                out.append(f"\tjp {link}")
        out += [around + ":", "\tld a, b"]
        return out

    for _ in range(rng.randrange(8, 40)):
        if exits and rng.random() < 0.06:
            cmp = f"\tcp {rng.randrange(3)}"
            cc = rng.choice(["z", "nz", "c", "nc"])
            lines += [cmp, rng.choice([f"\tret {cc}", f"\tjp {cc}, U0", f"\tjp {cc}, Out0"])]
            if rng.random() < 0.5:  # the way on reads what the way out did not
                lines.append("\tcall Peek")
            continue
        r = rng.random()
        if r < 0.06:
            # A conditional pair: `jp cc, A` / `jp B`, A next or out of line.
            a = newlabel()
            cc = rng.choice(["z", "nz", "c", "nc"])
            lines += [f"\tcp {rng.randrange(3)}", rng.choice([f"\tjp {cc}, {a}", f"\tjr {cc}, {a}"]), f"\tjp {jump_to()}"]
            if rng.random() < 0.3:
                lines += [a + ":", rng.choice(["\tld a, 1", "\tld a, [$C010]", "\tld a, b"])]
            else:
                outline.append((a, None))
            continue
        if r < 0.09:
            # A jump into a chain of jumps, out of line.
            first = newlabel()
            hop = first
            for _ in range(rng.randrange(1, 3)):
                nxt_hop = newlabel()
                outline.append((hop, nxt_hop))
                hop = nxt_hop
            outline.append((hop, jump_to()))
            lines += [f"\tcp {rng.randrange(3)}", rng.choice([f"\tjp z, {first}", f"\tjp nc, {first}", f"\tjp {first}"])]
            continue
        if outline and r < 0.12:
            lines += out_of_line()
            continue
        r = rng.random()
        if pending and r < 0.22:
            lab = pending.pop(rng.randrange(len(pending)))
            lines.append(lab + ":")
            placed.append(lab)
            lines.append(rng.choice(["\tld a, 1", "\tld a, [$C010]", "\tld a, b"]))
        elif r < 0.26:
            lab = newlabel()
            lines.append(lab + ":")
            lines.append(rng.choice(["\tld a, 1", "\tld a, [$C010]", "\tld a, b"]))
            if rng.random() < 0.5:
                named.append(lab)
        elif r < 0.36:
            lines += loop()
        elif r < 0.44:
            t = jump_to()
            lines += [f"\tcp {rng.randrange(3)}", rng.choice([f"\tjr z, {t}", f"\tjp nz, {t}", f"\tjp z, {t}", f"\tjr nz, {t}"])]
        elif r < 0.46:
            lines.append(f"\tjp {jump_to()}")
        elif r < 0.49:
            # The block order's back edge: jump ahead to a block that jumps
            # back to a join placed first, and no loop.
            join, ahead, after = newlabel(), newlabel(), newlabel()
            lines += [f"\tjp {ahead}", join + ":", rng.choice(["\tld a, 1", "\tld a, [$C010]"])]
            lines += straight()
            lines += [f"\tjp {after}", ahead + ":", "\tld a, [$C011]"]
            lines += straight()
            lines += [f"\tjp {join}", after + ":", "\tld a, b"]
        else:
            lines += straight()
    if outline:
        lines += out_of_line()
    for lab in pending:
        lines.append(lab + ":")
        lines.append(rng.choice(["\tld a, 1", "\tld a, [hl]"]))
    lines.append(rng.choice(["\tret", "\tjp U0", "\tjp Out0"]) if exits else "\tret")
    text = HEADER + "\n" + "\n".join(bc_written(["S0_B0:"] + lines, rng)[1:])
    for lab in named:
        text += f'\n\nSECTION "d{lab}", ROM0\n\tdw {lab}'
    if exits:
        text += EXIT_SECTIONS
    return text


def touches_bc(line):
    """Whether a line may read or write B or C, or leave the line."""
    return bool(re.search(r"\b(b|c|bc)\b|\[c\]|^\t(jp|jr|call|ret)", line))


def bc_written(lines, rng):
    """`lines` with B and C written after every LIR block label, before
    anything reads them: right after it, or after its first line when that
    one leaves them alone. A label whose block only jumps on is left, since
    every jump goes to an LIR label."""
    out = []
    i = 0
    while i < len(lines):
        ln = lines[i]
        out.append(ln)
        i += 1
        if not re.fullmatch(r"S0_B\d+:", ln) or i >= len(lines) or re.match(r"\t(jp|jr) ", lines[i]):
            continue
        write = rng.choice([[f"\tld b, {rng.randrange(4)}", f"\tld c, {rng.randrange(4)}"],
                            [f"\tld bc, ${rng.randrange(65536):04X}"], ["\tld c, 2", "\tld b, c"]])
        if not touches_bc(lines[i]) and not lines[i].endswith(":") and rng.random() < 0.5:
            out.append(lines[i])
            i += 1
        out += write
    return out


class CPU:
    def __init__(self, text, mem, regs, flags):
        self.mem = bytearray(mem)
        self.r = dict(regs)
        self.sp = SP0
        self.z, self.c = flags
        sec = text.split('\nSECTION "d')[0]
        self.ops = []
        self.labels = {}
        for ln in sec.splitlines():
            if ln.startswith("SECTION") or not ln.strip():
                continue
            if not ln.startswith("\t"):
                self.labels[ln.strip().rstrip(":")] = len(self.ops)
            else:
                self.ops.append(ln.strip())

    def hl(self):
        return (self.r["h"] << 8) | self.r["l"]

    def sethl(self, v):
        self.r["h"] = (v >> 8) & 255
        self.r["l"] = v & 255

    def val(self, s):
        if s in self.r:
            return self.r[s]
        if s.startswith("$") or s.startswith("h"):
            return self.sym(s)
        return int(s)

    def addr(self, x):
        if x in ("[hl]", "[hl+]"):
            return self.hl()
        if x == "[de]":
            return (self.r["d"] << 8) | self.r["e"]
        if x == "[c]":
            return 0xFF00 + self.r["c"]
        return self.sym(x[1:-1])

    @staticmethod
    def sym(s):
        m = re.fullmatch(r"(hT0|hWide)(?: \+ (\d+))?", s)
        if m:
            return (HT0 if m.group(1) == "hT0" else HWIDE) + int(m.group(2) or 0)
        return int(s[1:], 16)

    def holds(self, cc):
        return ((cc == "z" and self.z) or (cc == "nz" and not self.z)
                or (cc == "nc" and not self.c) or (cc == "c" and self.c))

    def peek(self):
        """A routine that reads every temporary."""
        h = 0
        for a in range(HT0, HT0 + 12):
            h = (h * 31 + self.mem[a]) & 255
        self.mem[PEEK] = h

    def run(self):
        pc = 0
        for _ in range(STEPS):
            if pc >= len(self.ops):
                return None  # fell off the end: a rewrite lost a jump
            ins = self.ops[pc]
            pc += 1
            op, _, rest = ins.partition(" ")
            args = [x.strip() for x in rest.split(", ")] if rest else []
            r = self.r
            if op == "ret" and not args:
                return True if self.sp == SP0 else "unbalanced"
            if op == "nop":
                continue
            if op == "call" and args == ["Peek"]:
                self.peek()
                continue
            if op == "ret":  # `ret cc`
                if self.holds(args[0]):
                    return True
                continue
            if op == "push":
                hi, lo = args[0]
                for v in (r[hi], r[lo]):
                    self.sp = (self.sp - 1) & 0xFFFF
                    self.mem[self.sp] = v
                continue
            if op == "pop":
                hi, lo = args[0]
                r[lo] = self.mem[self.sp]
                r[hi] = self.mem[(self.sp + 1) & 0xFFFF]
                self.sp = (self.sp + 2) & 0xFFFF
                continue
            if op in ("ld", "ldh"):
                d, s = args
                if d in ("hl", "de", "bc"):
                    v = self.val(s)
                    r[d[0]], r[d[1]] = (v >> 8) & 255, v & 255
                elif d.startswith("["):
                    self.mem[self.addr(d)] = self.val(s) & 255
                    if d == "[hl+]":
                        self.sethl(self.hl() + 1)
                elif s.startswith("["):
                    r[d] = self.mem[self.addr(s)]
                    if s == "[hl+]":
                        self.sethl(self.hl() + 1)
                else:
                    r[d] = self.val(s) & 255
                continue
            if op in ("add", "sub", "cp"):
                n = self.val(args[0])
                a = r["a"]
                res = a + n if op == "add" else a - n
                self.c = 1 if (res > 255 or res < 0) else 0
                self.z = 1 if (res & 255) == 0 else 0
                if op != "cp":
                    r["a"] = res & 255
                continue
            if op == "xor":
                r["a"] = 0
                self.z, self.c = 1, 0
                continue
            if op in ("inc", "dec"):
                x = args[0]
                dlt = 1 if op == "inc" else -1
                if x in ("hl", "de", "bc"):
                    v = (((r[x[0]] << 8) | r[x[1]]) + dlt) & 0xFFFF
                    r[x[0]], r[x[1]] = v >> 8, v & 255
                    continue
                if x == "[hl]":
                    v = (self.mem[self.hl()] + dlt) & 255
                    self.mem[self.hl()] = v
                else:
                    v = r[x] = (r[x] + dlt) & 255
                self.z = 1 if v == 0 else 0
                continue
            if op in ("jr", "jp"):
                cc, t = args if len(args) == 2 else (None, args[0])
                if cc is None or self.holds(cc):
                    if t == "U0":  # another bank-1 section: no temporary live
                        return True
                    if t == "Out0":  # ROM0: reads every temporary
                        self.peek()
                        return True
                    if t == "@+3":
                        pc += 1
                    else:
                        pc = self.labels[t]
                continue
            raise ValueError("unmodeled " + ins)
        return False


def initial(rng):
    mem = bytearray(65536)
    for a in range(0xC000, 0xE000):
        mem[a] = rng.randrange(4)
    for a in range(0xFF90, 0xFFB0):
        mem[a] = rng.randrange(4)
    mem[0xCC00] = rng.choice([rng.randrange(256), 0xF0 + rng.randrange(16), 0xFF, 0xFE])
    mem[0xCC01] = 0xD0 + rng.randrange(3)
    mem[0xCC02] = rng.randrange(0, 0x40)
    mem[0xCC03] = 0xD0 + rng.randrange(3)
    mem[0xCC04] = 0xF8 + rng.randrange(5)
    mem[0xCC05] = 0xD0 + rng.randrange(3)
    regs = dict(a=rng.randrange(4), b=rng.randrange(4), c=rng.randrange(4), d=0xC1,
                e=rng.randrange(0, 40), h=0xC1, l=rng.randrange(256))
    return mem, regs, (rng.randrange(2), rng.randrange(2))


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    seed, count = int(sys.argv[1]), int(sys.argv[2])
    switches = sys.argv[3] if len(sys.argv) > 3 else "default"
    subprocess.run(["cargo", "build", "-q", "-p", "ldh", "--example", "track_probe"], cwd=ROOT, check=True)
    rng = random.Random(seed)
    dead_at_exits = contract(switches)
    progs = [gen(rng, dead_at_exits) for _ in range(count)]
    p = subprocess.run([str(BIN), switches], input="\n=====\n".join(progs), capture_output=True, text=True, check=True)
    outs = p.stdout.split("=====\n")
    assert len(outs) == len(progs), (len(outs), len(progs))
    hard = soft = changed = endless = held = served = 0
    for i, (src, out) in enumerate(zip(progs, outs)):
        out = out.rstrip("\n")
        if out != src.rstrip("\n"):
            changed += 1
        # Programs where a pointer held in DE was read through it.
        held += "\tld a, [de]" in out and out.count("\tld a, [de]") > src.count("\tld a, [de]")
        # Programs where a reload came from B or C (step 4.6b).
        regs = lambda t: t.count("\tld a, b\n") + t.count("\tld a, c\n")
        served += regs(out + "\n") > regs(src + "\n")
        for t in range(4):
            mem, regs, flags = initial(random.Random(seed * 1000 + i * 7 + t))
            c1, c2 = CPU(src, mem, regs, flags), CPU(out, mem, regs, flags)
            ok1, ok2 = c1.run(), c2.run()
            if not ok1 and not ok2:
                endless += 1
                break
            if dead_at_exits:
                # Every way out reads none of them, or Out0 peeked them.
                c1.mem[HT0:HT0 + 12] = c2.mem[HT0:HT0 + 12] = bytes(12)
            bad_hard = ok1 != ok2 or c1.mem[:STACK_PAGE] != c2.mem[:STACK_PAGE] or c1.mem[SP0:] != c2.mem[SP0:] \
                or any(c1.r[k] != c2.r[k] for k in "bcdehl")
            bad_soft = c1.r["a"] != c2.r["a"] or (c1.z, c1.c) != (c2.z, c2.c)
            if bad_hard or bad_soft:
                kind = "HARD" if bad_hard else "soft"
                hard += bad_hard
                soft += not bad_hard
                if bad_hard or soft <= 2:
                    print(f"--- {kind} mismatch prog {i} trial {t}")
                    print(src)
                    print("--- tracked")
                    print(out)
                    regs_diff = [(k, c1.r[k], c2.r[k]) for k in "abcdehl" if c1.r[k] != c2.r[k]]
                    mem_diff = [hex(a) for a in range(65536) if c1.mem[a] != c2.mem[a]][:8]
                    print("regs", regs_diff, "flags", (c1.z, c1.c), (c2.z, c2.c), "mem", mem_diff)
                break
    print(f"programs {count} changed {changed} held {held} served {served} hard {hard} soft {soft} endless {endless} "
          f"switches {switches}")
    return 1 if hard else 0


if __name__ == "__main__":
    sys.exit(main())
