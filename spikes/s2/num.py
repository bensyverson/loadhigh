#!/usr/bin/env python3
"""Spike S2: the numeric torture test, both sides.

  python3 -I spikes/s2/num.py WORKDIR [--mutate]

Writes spikes/s2/include/num_vectors.inc from the case list below, builds
rom/num with gbcli, runs it until wDone, reads wOut, and compares every result
byte for byte with ldh_num.py (the interpreter's numeric core). Prints one row
per case and a summary; exits 1 on any mismatch. GBCLI overrides the binary.
WORKDIR holds the ROM and the gbcli session. num_rom_checked.jsonl, beside this
file, records the vectors whose bytes the ROM matched; scripts/freeze_fixtures.py
sets the numeric fixtures' rom_agrees from it.

The rows are the hard line's (rulings ▸ Fifty-second round 1 to 4): a binary
case whose two types do not meet is refused (D-MIXED-TYPES, no ROM side), and an
integer result that does not fit is flagged as the interpreter's overflow check
beside the wrapped value both sides compute.
"""

import json
import os
import random
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import ldh_num as N  # noqa: E402

# The debug build: target/release/gbcli is stale (project/gotchas.md, 2026-11-09).
GBCLI = os.environ.get("GBCLI", "/Users/ben/git/gbcli/target/debug/gbcli")
OPS = {"+": 1, "-": 2, "*i": 3, "*f": 4, "/i": 5, "%": 6, "/f": 7, "<": 8, "==": 9,
       "+|": 10, "-|": 11, "max": 12, "asint": 13, "cast": 14, "neg": 15, "shr": 16,
       "floor": 17, "ceil": 18, "round": 19, "mul8": 20, "fxmul16": 21,
       "div16s": 22, "mod16s": 23}


def code(t):
    return (t.bits // 8) | (8 if t.signed else 0) | (16 if t.fixed else 0)


def fx(x):
    return N.literal(str(x), N.FX)[0]


def px(x):
    return N.literal(str(x), N.PX)[0]


# ---- the interpreter's answer for one case ------------------------------------

# The type a comparison of two integer types runs in on the ROM: its 48-bit
# buffers hold any two integer types exactly. Not a language type; the vectors
# name it as their `tc` (fixtures/README.md ▸ traces/numeric).
I48 = N.T("i48", 48, True)
BINARY = {"+": "+", "-": "-", "*i": "*", "*f": "*", "/i": "/", "/f": "/", "%": "%", "<": "<", "==": "=="}


def expect(op, a, ta, b, tb, tc):
    """(value, type, overflow) the interpreter computes under the hard line
    (ldh_num.binop_one). `tc` is the type the op runs in on the ROM: the one
    type of a binary op, or the place's type for a compound assignment, which is
    exactly `x = x op e` and so the same type (asserted). `overflow` is True
    where the interpreter stops with a debug check; the value is then the
    wrapped one the ROM computes."""
    if op in BINARY:
        v, t, over = N.binop_one(BINARY[op], a, ta, b, tb)
        assert t is (N.BOOL if BINARY[op] in N.COMPARISONS else tc), (op, ta, tb, tc)
        return v, t, over
    if op in ("+|", "-|"):
        return N.sat(op, N.convert(a, ta, tc), N.convert(b, tb, tc), tc), tc, False
    if op == "max":
        x, y = N.convert(a, ta, tc), N.convert(b, tb, tc)
        return max(x, y), tc, False
    if op == "asint":
        return N.as_int(a, ta, tb), tb, False
    if op == "cast":
        return N.convert(a, ta, tb), tb, False
    if op == "neg":
        v, over = N.neg_one(a, ta)
        return v, ta, over
    if op == "shr":
        return N.shr(a, ta, b), ta, False
    if op in ("floor", "ceil", "round"):
        return {"floor": N.floor_, "ceil": N.ceil_, "round": N.round_}[op](a, ta), ta, False
    if op == "mul8":
        return N.binop_one("*", a, N.U8, b, N.U8)
    if op == "fxmul16":
        return N.binop_one("*", a, N.FX, b, N.FX)
    if op in ("div16s", "mod16s"):
        if b == 0:  # the ROM's divide-by-zero convention, not an interpreter value
            return (-1 if op == "div16s" else 0), N.I16, False
        return N.binop_one("/" if op == "div16s" else "%", a, N.I16, b, N.I16)
    raise ValueError(op)


def run_type(op, ta, tb):
    """The type a binary case runs in on the ROM, or None when the hard line
    refuses the pair (D-MIXED-TYPES)."""
    try:
        t = N.one_type(BINARY[op], ta, tb)
    except N.MixedTypes:
        return None
    if t is not N.BOOL:
        return t
    return ta if ta is tb else (I48 if ta in N.INTS else N.PX)


# ---- the case list: every row of 04 §6's two tables ---------------------------
# Under the hard line (rulings ▸ Fifty-second round 1 to 4). A binary case whose
# two types do not meet is D-MIXED-TYPES: it has no ROM side and is frozen as a
# `mixed-types` vector. The old table's widening rows now keep one type and
# wrap, the overflow flagged.

def cases():
    c = []

    def add(row, op, a, ta, b=0, tb=None, tc=None):
        tb = ta if op == "shr" else (tb or ta)
        if tc is None:
            tc = run_type(op, ta, tb) if op in BINARY else ta
        c.append(dict(row=row, op=op, a=a, ta=ta, b=b, tb=tb, tc=tc))

    U8, I8, U16, I16, U32, I32, FX, PX = N.U8, N.I8, N.U16, N.I16, N.U32, N.I32, N.FX, N.PX
    rng = random.Random(2026_11_07)
    # two integer types: D-MIXED-TYPES (the old rows 1 and 2), except a comparison
    add("width: u8 + u16 is D-MIXED-TYPES", "+", 200, U8, 65500, U16)
    add("width: i8 + i16 is D-MIXED-TYPES", "+", -100, I8, -32700, I16)
    add("width: u16 < u8 by exact value", "<", 300, U16, 255, U8)
    add("signedness: u8 + i8 is D-MIXED-TYPES", "+", 250, U8, -128, I8)
    add("signedness: u16 + i8 is D-MIXED-TYPES", "+", 65535, U16, 127, I8)
    add("signedness: u8 200 < i8 -1 by exact value", "<", 200, U8, -1, I8)
    add("signedness: u32 + i8 is D-MIXED-TYPES", "+", 3_000_000_000, U32, -1, I8)
    add("signedness: u32 3e9 < i8 0 by exact value (was true in i32)", "<", 3_000_000_000, U32, 0, I8)
    # `-` on two unsigned keeps the type (the old row 3 widened)
    add("u8 - u8 is u8: hp 5, d 7 overflows", "-", 5, U8, 7, U8)
    add("u16 - u16 is u16: 1 - 65535 overflows", "-", 1, U16, 65535, U16)
    add("u32 - u32 is u32: 0 - 4e9 overflows", "-", 0, U32, 4_000_000_000, U32)
    add("max(0, hp - d) in i16", "max", 0, I16, -2, I16, I16)
    add("max(0, hp - d) as u8", "cast", 0, I16, 0, U8)
    add("max(0, hp - d) as u8 (d 3: 2)", "cast", 2, I16, 0, U8)
    # `*` on two integers keeps the type (the old row 4 widened)
    add("u8 * u8 is u8: 56 * 255 overflows", "*i", 56, U8, 255, U8)
    add("u8 * u8 is u8: 255 * 255 overflows", "*i", 255, U8, 255, U8)
    add("u8 * i8 is D-MIXED-TYPES", "*i", 255, U8, -128, I8)
    add("i16 * i16 is i16: -32768 * -32768 overflows", "*i", -32768, I16, -32768, I16)
    add("u16 * u16 is u16: 65535 * 65535 overflows", "*i", 65535, U16, 65535, U16)
    add("u32 * u32 is u32: 4e9 * 3 overflows", "*i", 4_000_000_000, U32, 3, U32)
    add("i32 * i8 is D-MIXED-TYPES", "*i", -2_000_000_000, I32, 3, I8)
    # an integer with fx or px needs a written cast, every operator (the old
    # rows 5 to 8)
    add("i8 * fx is D-MIXED-TYPES: vx * 0.5", "*f", -3, I8, fx(0.5), FX)
    add("i8 + fx is D-MIXED-TYPES", "+", -128, I8, fx(-0.25), FX)
    add("px + i8 is D-MIXED-TYPES: pos.x += vx", "+", px(-7.5), PX, -1, I8)
    add("px + u8 is D-MIXED-TYPES", "+", px(100.25), PX, 255, U8)
    add("px + i16 is D-MIXED-TYPES", "+", px(-1), PX, -32768, I16)
    add("px < u8 is D-MIXED-TYPES", "<", px(255.5), PX, 255, U8)
    # fx with px is px
    add("px + fx: pos.x + vel.x", "+", px(-0.5), PX, fx(-127.99609375), FX)
    add("px - fx", "-", px(32767), PX, fx(-1), FX)
    # row 10: bool, enum, text with ==
    add("bool == bool", "==", 1, U8, 1, U8)
    add("enum == enum (Side.cpu vs player)", "==", 1, U8, 0, U8)
    # rows 11-13: v2 and vel2 componentwise, scalar forms (each component)
    add("v2 - v2 componentwise (pos - c.pos)", "-", px(10), PX, px(100.5), PX)
    add("v2 + vel2 (pos += vel)", "+", px(8), PX, fx(-1.5), FX)
    add("v2 * int is D-MIXED-TYPES (d * 16)", "*f", px(-1), PX, 16, I8)
    add("v2 / int is D-MIXED-TYPES", "/f", px(-7), PX, 2, I8)
    # row 14: integer literal takes the context's type
    add("literal: pos.y + 4 is px", "+", px(4.5), PX, px(4), PX)
    add("literal: hits % 4 is u8", "%", 7, U8, 4, U8)
    # compound assignment
    add("hp -= d with u8 d overflows in u8", "-", 5, U8, 7, U8, U8)
    add("vel.y += 0.25 in fx", "+", fx(3.875), FX, fx(0.25), FX, FX)
    add("pos.y += vel.y (fx to px)", "+", px(120), PX, fx(-4), FX, PX)
    add("lives -= 1 at 0 overflows", "-", 0, U8, 1, U8, U8)
    # table 2: integer / and %
    for a, b in [(7, 2), (-7, 2), (7, -2), (-7, -2), (-1, 3), (-32768, -1), (32767, -32768)]:
        add(f"i16 / : {a} / {b}", "/i", a, I16, b, I16)
        add(f"i16 % : {a} % {b}", "%", a, I16, b, I16)
        add(f"div16s: {a} / {b}", "div16s", a, I16, b, I16)
        add(f"mod16s: {a} % {b}", "mod16s", a, I16, b, I16)
    add("i8 / : -128 / -1 overflows (question 400)", "/i", -128, I8, -1, I8)
    add("u8 / u8", "/i", 255, U8, 7, U8)
    add("i8 % i8: -7 % 3", "%", -7, I8, 3, I8)
    add("ROM only: 5 / 0 is all-ones", "div16s", 5, I16, 0, I16)
    add("ROM only: 5 % 0 is 0", "mod16s", 5, I16, 0, I16)
    # fx x fx, floor
    for a, b in [(-0.5, 0.5), (-1 / 256, 0.5), (1 / 256, -0.5), (-127.99609375, -127.99609375),
                 (1.5, -1.5), (-3, 0.25), (0.25, 0.25), (-0.01171875, 0.01171875)]:
        add(f"fx * fx: {a} * {b}", "*f", fx(a), FX, fx(b), FX)
        add(f"fxmul16: {a} * {b}", "fxmul16", fx(a), FX, fx(b), FX)
    for _ in range(24):
        a, b = rng.randint(-32768, 32767), rng.randint(-32768, 32767)
        add("fx * fx random", "*f", a, FX, b, FX)
        add("fxmul16 random", "fxmul16", a, FX, b, FX)
    # px x fx, px x px
    add("px * fx: -100.5 * 0.5", "*f", px(-100.5), PX, fx(0.5), FX)
    add("px * fx: -1/256 * 1/256", "*f", -1, PX, 1, FX)
    add("px * px: -300.25 * 2.5 (rare)", "*f", px(-300.25), PX, px(2.5), PX)
    add("px * px overflows past 24 bits", "*f", px(32767), PX, px(32767), PX)
    for _ in range(12):
        add("px * fx random", "*f", rng.randint(-(1 << 23), (1 << 23) - 1), PX,
            rng.randint(-32768, 32767), FX)
        add("px * px random", "*f", rng.randint(-(1 << 23), (1 << 23) - 1), PX,
            rng.randint(-(1 << 23), (1 << 23) - 1), PX)
    # fx x int, px x int: D-MIXED-TYPES
    add("fx * int is D-MIXED-TYPES: -1.5 * 3", "*f", fx(-1.5), FX, 3, I8)
    add("px * int is D-MIXED-TYPES: -0.5 * -128", "*f", px(-0.5), PX, -128, I8)
    add("px * u8 is D-MIXED-TYPES: 1.75 * 255", "*f", px(1.75), PX, 255, U8)
    # fx / fx, px / fx, px / px: truncating
    for a, b in [(1, 3), (-1, 3), (-0.5, 0.75), (127, -0.5), (-1 / 256, 2)]:
        add(f"fx / fx: {a} / {b}", "/f", fx(a), FX, fx(b), FX)
    add("px / fx: -100 / 3", "/f", px(-100), PX, fx(3), FX)
    add("px / px: -5000.5 / 7.25", "/f", px(-5000.5), PX, px(7.25), PX)
    for _ in range(8):
        add("fx / fx random", "/f", rng.randint(-32768, 32767), FX, rng.randint(1, 32767) * rng.choice((1, -1)), FX)
    # as from fx/px to integers: floor, then low bits
    for v in (-0.5, -0.00390625, -1, -1.5, 0.99609375, -127.99609375, 127.5):
        add(f"fx {v} as i8", "asint", fx(v), FX, 0, I8, FX)
        add(f"fx {v} as u8", "asint", fx(v), FX, 0, U8, FX)
    add("px -0.5 as i16", "asint", px(-0.5), PX, 0, I16, PX)
    add("px -300.75 as u8", "asint", px(-300.75), PX, 0, U8, PX)
    add("px 32767.5 as i16", "asint", px(32767.5), PX, 0, I16, PX)
    # as between integers
    add("i16 -2 as u8", "cast", -2, I16, 0, U8)
    add("u16 300 as i8", "cast", 300, U16, 0, I8)
    add("i8 -1 as u32", "cast", -1, I8, 0, U32)
    add("u32 as i16", "cast", 0x89ABCDEF, U32, 0, I16)
    # floor, ceil, round
    for v in (-2.5, -2.25, -0.5, 2.5, 0.5, -0.00390625, 3):
        for f in ("floor", "ceil", "round"):
            add(f"{f}({v}) fx", f, fx(v), FX)
    add("round(-100.5) px", "round", px(-100.5), PX)
    # >> on signed: arithmetic, floor
    add("i16 -7 >> 1", "shr", -7, I16, 1, U8)
    add("fx -0.01171875 >> 2", "shr", fx(-0.01171875), FX, 2, U8)
    add("px -1 >> 4", "shr", px(-1), PX, 4, U8)
    # saturation
    add("u8 250 +| 10", "+|", 250, U8, 10, U8)
    add("u8 5 -| 7", "-|", 5, U8, 7, U8)
    add("i8 120 +| 10", "+|", 120, I8, 10, I8)
    add("i8 -120 -| 10", "-|", -120, I8, 10, I8)
    add("i16 -32000 -| 1000", "-|", -32000, I16, 1000, I16)
    add("fx 127 +| 1", "+|", fx(127), FX, fx(1), FX)
    # a + - * / that does not fit overflows, integer or fixed point (question
    # 399 (a)), and so does an integer unary - (the ROM wraps)
    add("i8 127 + 1 overflows", "+", 127, I8, 1, I8)
    add("u16 65535 + 1 overflows", "+", 65535, U16, 1, U16)
    add("-vx with vx = -128 overflows (question 400)", "neg", -128, I8)
    add("-f with fx -128 overflows (Seventy-eighth round 3)", "neg", fx(-128), FX)
    add("-p with px -32768 overflows (Seventy-eighth round 3)", "neg", px(-32768), PX)
    add("-f with fx -127.99609375 fits", "neg", fx(-127.99609375), FX)
    add("fx 127.5 + 1 overflows (question 399)", "+", fx(127.5), FX, fx(1), FX)
    for _ in range(8):
        a, b = rng.randint(0, 255), rng.randint(0, 255)
        add("mul8 random", "mul8", a, U8, b, U8, U8)
    add("mul8: 56 * 255", "mul8", 56, U8, 255, U8, U8)
    return c


SIN_VECS = [(0, 64), (16, 64), (32, 64), (48, 64), (1, 32), (31, 32), (100, 120), (119, 120),
            (120, 120), (65535, 120), (59, 120), (7, 3), (200, 255), (1000, 7), (96 + 13, 32)]
RAND_VECS = ([(0, 0, 1)] * 6 + [(1, 0, 3)] * 4 + [(0, -5, 5), (1, 90, 120), (0, 0, 255),
             (1, -32768, 32767), (0, 0, 0), (1, 10, 20)] + [(0, 1, 6)] * 20)
AIM_VECS = [(dx, dy, s, d) for (dx, dy) in [(10, 0), (0, 10), (-10, 0), (0, -10), (7, 7), (-7, 7),
                                              (100, 37), (-3, -100), (1, 1000), (-1000, 1), (5, -2), (0, 0)]
            for s, d in [(1.5, 16), (1.5, 256), (1, 32)]]
LITS = ["0.25", "0.125", "1.5", "0.5", "-4", "-1", "-3", "0.05", "0.02", "2.5", "0.1",
        "0.001953125", "-0.001953125", "0.005859375", "-0.005859375", "127.99609375", "-128",
        "3.14159", "-0.75", "0.3"]


def write_vectors(cs):
    out = ["; generated by spikes/s2/num.py; do not edit", 'SECTION "num vectors", ROM0', "Cases:"]
    for k in cs:
        a = k["a"] & ((1 << 48) - 1)
        b = k["b"] & ((1 << 48) - 1)
        raw = [OPS[k["op"]], code(k["ta"]), code(k["tb"]), code(k["tc"])]
        raw += [(a >> (8 * i)) & 0xFF for i in range(6)] + [(b >> (8 * i)) & 0xFF for i in range(6)]
        out.append("\tdb " + ", ".join(f"${x:02X}" for x in raw) + f"  ; {k['row']}")
    out.append("\tdb 0")
    out.append("SinFx:\n\tdw " + ", ".join(str(s & 0xFFFF) for s in N.SIN256FX))
    out.append("AtanTab:\n\tdb " + ", ".join(str(s) for s in N.ATAN))
    out.append("SinVecs:")
    for t, p in SIN_VECS:
        out.append(f"\tdw {t}\n\tdb {p}")
    out.append("\tdw 0\n\tdb 0")
    out.append("RandVecs:")
    for s, a, b in RAND_VECS:
        out.append(f"\tdb {s}\n\tdw {a & 0xFFFF}, {b & 0xFFFF}")
    out.append("\tdb $FF")
    out.append(f"AimVecs:\n\tdb {len(AIM_VECS)}")
    for dx, dy, s, d in AIM_VECS:
        out.append(f"\tdw {dx & 0xFFFF}, {dy & 0xFFFF}, {fx(s) & 0xFFFF}\n\tdb {d & 0xFF}")
    out.append(f"Lits:\n\tdb {len(LITS)}")
    for x in LITS:
        xs = x if "." in x else x + ".0"   # rgbasm reads a bare integer as an integer
        out.append(f"\tdw (ROUND(MUL({xs}, 256.0)) >> 16) & $FFFF")
    os.makedirs(os.path.join(HERE, "include"), exist_ok=True)
    with open(os.path.join(HERE, "include", "num_vectors.inc"), "w") as f:
        f.write("\n".join(out) + "\n")


def gbcli(work, *args):
    p = subprocess.run([GBCLI, *args, "--json"], cwd=work, capture_output=True, text=True)
    lines = [ln for ln in p.stdout.splitlines() if ln.startswith("{")]
    if not lines:
        raise SystemExit(f"gbcli gave no JSON: {args}\n{p.stdout}{p.stderr}")
    return [json.loads(ln) for ln in lines]


def run_rom(work, nbytes):
    rom = os.path.join(work, "s2-num.gb")
    p = subprocess.run([GBCLI, "build", HERE, "--src", "rom/num", "--out", rom],
                       capture_output=True, text=True)
    if p.returncode != 0:
        raise SystemExit(f"build failed:\n{p.stdout}{p.stderr}")
    subprocess.run([GBCLI, "sessions", "rm", "s2-num"], cwd=work, capture_output=True)
    r = gbcli(work, "run", rom, "--session", "s2-num", "--until", "[wDone] == 1", "--frames", "3000")[-1]
    if not r.get("ok"):
        raise SystemExit(f"run failed: {r}")
    syms = {}
    with open(rom[:-3] + ".sym") as f:
        for ln in f:
            parts = ln.split()
            if len(parts) == 2 and ":" in parts[0]:
                syms[parts[1]] = int(parts[0].split(":")[1], 16)
    base = syms["wOut"]
    req = os.path.join(work, "s2-num-read.jsonl")
    with open(req, "w") as f:
        f.write(json.dumps({"id": "r", "session": "s2-num", "op": "read",
                            "args": {"reads": [f"[{base + i}]" for i in range(nbytes)], "allow_uninit": True}}) + "\n")
    out = gbcli(work, "batch", "-F", req)[-1]
    if not out.get("ok"):
        raise SystemExit(f"read failed: {out}")
    return [int(x["value"]) for x in out["result"]["reads"]], r


def mutate_trunc_mul():
    """Calibration (evidence.md, prove a guard by mutation): the interpreter's
    fixed-point product truncates toward zero instead of flooring."""
    orig, orig_one = N.binop, N.binop_one

    def trunc_product(a, ta, b, tb, t):
        x, y = N.convert(a, ta, t), N.convert(b, tb, t)
        return N.wrap(t, N.trunc_div(x * y, 1 << t.frac))

    def binop(op, a, ta, b, tb):
        t = N.common(op, ta, tb)
        if op == "*" and t.fixed:
            return trunc_product(a, ta, b, tb, t), t
        return orig(op, a, ta, b, tb)

    def binop_one(op, a, ta, b, tb):
        t = N.one_type(op, ta, tb)
        if op == "*" and t.fixed:
            return trunc_product(a, ta, b, tb, t), t, False
        return orig_one(op, a, ta, b, tb)
    N.binop, N.binop_one = binop, binop_one


# The old table's rows 6 and 8, D-MIXED-WIDTH until the hard line made every
# mixed pair D-MIXED-TYPES; kept as refusals beside the case list's.
MIXED_WIDTH_PAIRS = [(N.U8, N.FX), (N.U16, N.FX), (N.U16, N.PX), (N.U32, N.PX), (N.I32, N.PX)]


def rom_cases(cs):
    """The cases the hard line accepts, which rom/num runs."""
    return [k for k in cs if k["tc"] is not None]


def mixed_types_vectors():
    """Every binary case whose two types the hard line refuses (D-MIXED-TYPES at
    compile time, no ROM side), then the old rows 6 and 8 as `a + b`; `code` is
    null where ldh_num.one_type accepted the pair."""
    pairs = [(k["row"], k["op"], k["ta"], k["tb"]) for k in cases() if k["tc"] is None]
    pairs += [(f"old rows 6 and 8: {a} + {b}", "+", a, b) for a, b in MIXED_WIDTH_PAIRS]
    out = []
    for row, op, a, b in pairs:
        try:
            N.one_type(BINARY[op], a, b)
            code = None
        except N.MixedTypes:
            code = "D-MIXED-TYPES"
        out.append(dict(kind="mixed-types", row=row, op=op, ta=str(a), tb=str(b), code=code))
    return out


def interp_vectors(cs):
    """The interpreter's side of every vector, in the ROM's output order: one
    dict per vector with its `kind` (arith, sin, rand, aim, literal), its
    inputs, the interpreter's result, and `want`, the bytes the ROM must write.
    fixtures/traces/numeric freezes this list (scripts/freeze_fixtures.py)."""
    out = []
    for k in rom_cases(cs):
        v, t, over = expect(k["op"], k["a"], k["ta"], k["b"], k["tb"], k["tc"])
        out.append(dict(kind="arith", row=k["row"], op=k["op"], a=k["a"], ta=str(k["ta"]), b=k["b"],
                        tb=str(k["tb"]), tc=str(k["tc"]), value=v, type=str(t), overflow=over,
                        want=[(v >> (8 * j)) & 0xFF for j in range(6)]))
    for t, p in SIN_VECS:
        out.append(dict(kind="sin", t=t, period=p, index=N.sin_index(t, p), sin=N.sin(t, p), cos=N.cos(t, p),
                        want=[N.sin_index(t, p)] + list(N.sin(t, p).to_bytes(2, "little", signed=True))
                        + list(N.cos(t, p).to_bytes(2, "little", signed=True))))
    states = {0: 1, 1: 7}
    for s, a, b in RAND_VECS:
        v, states[s] = N.rand(states[s], a, b)
        out.append(dict(kind="rand", stream=s, lo=a, hi=b, value=v, state=states[s],
                        want=list(v.to_bytes(2, "little", signed=True)) + list(states[s].to_bytes(2, "little"))))
    for dx, dy, s, d in AIM_VECS:
        vx, vy, a = N.aim(dx, dy, fx(s), d)
        out.append(dict(kind="aim", dx=dx, dy=dy, speed=s, dirs=d, angle=a, vx=vx, vy=vy,
                        want=[a] + list(vx.to_bytes(2, "little", signed=True))
                        + list(vy.to_bytes(2, "little", signed=True))))
    for x in LITS:
        v, exact = N.literal(x, N.FX)
        out.append(dict(kind="literal", text=x, value=v, exact=exact,
                        want=list(v.to_bytes(2, "little", signed=True))))
    return out


def main():
    work = sys.argv[1]
    if "--mutate" in sys.argv:
        mutate_trunc_mul()
    cs = cases()
    # D-MIXED-TYPES pairs: compile-time errors (no ROM side)
    errors = [f"{'ok  ' if m['code'] else 'FAIL'} {m['row']}: {m['ta']} with {m['tb']} "
              f"{m['code'] or 'accepted'}" for m in mixed_types_vectors()]
    cs = rom_cases(cs)
    write_vectors(cs)
    nbytes = 6 * len(cs) + 5 * len(SIN_VECS) + 4 * len(RAND_VECS) + 5 * len(AIM_VECS) + 2 * len(LITS)
    got, run = run_rom(work, nbytes)
    lit_diff = 0
    fails, i = 0, 0
    rows = []
    matched = []
    for vec in interp_vectors(cs):
        want = vec["want"]
        have = got[i:i + len(want)]
        i += len(want)
        ok = want == have
        if ok:
            matched.append(vec)
        k = vec["kind"]
        if k == "literal":
            lit_diff += not ok
        else:
            fails += not ok
        if k == "arith":
            hv = int.from_bytes(bytes(have), "little", signed=True)
            over = " overflow (a debug check)" if vec["overflow"] else ""
            rows.append(f"{'ok  ' if ok else 'FAIL'} {vec['row']}: interp {vec['value']} ({vec['type']}){over}, "
                        f"rom {hv}")
        elif k == "sin":
            t, p = vec["t"], vec["period"]
            rows.append(f"{'ok  ' if ok else 'FAIL'} sin({t}, {p}): idx {want[0]} interp sin {vec['sin']} "
                        f"cos {vec['cos']}, rom {have}")
        elif k == "rand":
            rows.append(f"{'ok  ' if ok else 'FAIL'} rand stream {vec['stream']} ({vec['lo']}, {vec['hi']}): "
                        f"interp {vec['value']} state {vec['state']}, rom {have}")
        elif k == "aim":
            rows.append(f"{'ok  ' if ok else 'FAIL'} aim(({vec['dx']}, {vec['dy']}), {vec['speed']}, {vec['dirs']}): "
                        f"angle {vec['angle']} v ({vec['vx']}, {vec['vy']})/256, rom {have}")
        else:
            hv = int.from_bytes(bytes(have), "little", signed=True)
            rows.append(f"{'ok  ' if ok else 'DIFF'} literal {vec['text']}: interp {vec['value']}/256"
                        f"{'' if vec['exact'] else ' (W-INEXACT-LITERAL)'}, rgbasm ROUND {hv}/256")
    print("\n".join(errors + rows))
    print(f"\ncases {len(cs)} arithmetic ({len(errors)} refused) + {len(SIN_VECS)} sin + {len(RAND_VECS)} rand + "
          f"{len(AIM_VECS)} aim; mismatches {fails}; literal differences vs rgbasm {lit_diff} of {len(LITS)}")
    print(f"rom stop: {run['result'].get('stop')}")
    # scripts/freeze_fixtures.py reads this to set rom_agrees from what was run, not assume it.
    with open(os.path.join(HERE, "num_rom_checked.jsonl"), "w") as f:
        f.write("".join(json.dumps(v, sort_keys=True) + "\n" for v in matched))
    sys.exit(1 if fails or any(e.startswith("FAIL") for e in errors) else 0)


if __name__ == "__main__":
    main()
