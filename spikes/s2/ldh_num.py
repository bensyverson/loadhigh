"""Spike S2: the numeric core of the `ldh-interp` prototype (04 §6).

One definition of every arithmetic result type and rounding rule, as the
interpreter runs them. By ruling (10 ▸ S2) this file copies whatever the SM83
routines in rom/ do; where 04 §6 is silent, the choice is marked SPIKE CHOICE
and listed in the finding. Values are Python ints holding the type's raw
two's-complement bits, interpreted signed for signed types.
"""

import math
from fractions import Fraction


class T:
    """A scalar type: width in bits, signedness, fraction bits."""

    def __init__(self, name, bits, signed, frac=0):
        self.name, self.bits, self.signed, self.frac = name, bits, signed, frac

    def __repr__(self):
        return self.name

    @property
    def fixed(self):
        return self.frac > 0

    @property
    def lo(self):
        return -(1 << (self.bits - 1)) if self.signed else 0

    @property
    def hi(self):
        return (1 << (self.bits - 1)) - 1 if self.signed else (1 << self.bits) - 1


U8, I8 = T("u8", 8, False), T("i8", 8, True)
U16, I16 = T("u16", 16, False), T("i16", 16, True)
U32, I32 = T("u32", 32, False), T("i32", 32, True)
FX, PX = T("fx", 16, True, 8), T("px", 24, True, 8)
BOOL = T("bool", 8, False)
TYPES = {t.name: t for t in (U8, I8, U16, I16, U32, I32, FX, PX, BOOL)}
INTS = (U8, I8, U16, I16, U32, I32)


class MixedWidth(Exception):
    """D-MIXED-WIDTH: a compile-time error, not a run-time result."""


def wrap(t, n):
    """The low `t.bits` bits of n, read signed if t is signed."""
    n &= (1 << t.bits) - 1
    if t.signed and n >> (t.bits - 1):
        n -= 1 << t.bits
    return n


def common(op, a, b):
    """04 §6 table 1: the common type of a binary op on types a and b."""
    if a.fixed or b.fixed:
        if a.fixed and b.fixed:
            return PX if PX in (a, b) else FX
        f, i = (a, b) if a.fixed else (b, a)
        if f is FX:
            if i is I8:
                return FX
            raise MixedWidth(f"{i} with fx")
        if i in (U8, I8, I16):
            return PX
        raise MixedWidth(f"{i} with px")
    if op == "-" and not a.signed and not b.signed:
        return {8: I16, 16: I32, 32: I32}[max(a.bits, b.bits)]
    if op == "*":
        w = max(a.bits, b.bits)
        signed = a.signed or b.signed
        if w == 32:
            return I32 if signed else U32
        return {(8, False): U16, (8, True): I16, (16, False): U32, (16, True): I32}[(w, signed)]
    if a.signed == b.signed:
        return a if a.bits >= b.bits else b
    # mixed signedness: the smallest of i16, i32 that holds both ranges;
    # u32 with any signed type is i32, wrapping (W-MIXED-U32)
    for t in (I16, I32):
        if all(t.lo <= x.lo and x.hi <= t.hi for x in (a, b)):
            return t
    return I32


def convert(v, src, dst):
    """Implicit conversion to the common type (exact for every legal pair)
    and `as` between integers (low bits). From fixed to integer use as_int."""
    if src.fixed and not dst.fixed:
        return as_int(v, src, dst)
    if dst.fixed and not src.fixed:
        return wrap(dst, v << dst.frac)
    return wrap(dst, v)


def as_int(v, src, dst):
    """`as` from fx/px to an integer: arithmetic shift out 8 bits, low bits."""
    return wrap(dst, v >> src.frac)


def trunc_div(a, b):
    if b == 0:
        raise ZeroDivisionError("division by zero (interpreter error, 04 §6)")
    q = abs(a) // abs(b)
    return q if (a < 0) == (b < 0) else -q


def binop(op, a, ta, b, tb):
    """`a op b` per 04 §6. Returns (value, type)."""
    t = common(op, ta, tb)
    x, y = convert(a, ta, t), convert(b, tb, t)
    if op in ("<", "<=", ">", ">=", "==", "!="):
        r = {"<": x < y, "<=": x <= y, ">": x > y, ">=": x >= y, "==": x == y, "!=": x != y}[op]
        return int(r), BOOL
    if op == "+":
        return wrap(t, x + y), t
    if op == "-":
        return wrap(t, x - y), t
    if op == "*":
        return wrap(t, (x * y) >> t.frac), t          # fixed: floor (arithmetic shift)
    if op == "/":
        return wrap(t, trunc_div(x << t.frac, y)), t   # fixed: (a << 8) / b, truncating
    if op == "%":
        if t.fixed:
            raise MixedWidth("% on fixed point is not defined in 04 §6")
        q = trunc_div(x, y)
        return wrap(t, x - q * y), t
    raise ValueError(op)


# ---- the hard line (rulings ▸ Fifty-second round 1 to 4, question 384) -----
# Beside the rows above, which interp.py still runs: two numbers that meet are
# one type (fx with px is px), integers of any two types compare by exact
# value, and an integer + - * / or unary - that does not fit is an overflow the
# interpreter stops on, while the ROM keeps the wrapped value. num.py runs these;
# crates/ldh-tables/src/one_type.rs is the toolchain's copy.

COMPARISONS = ("<", "<=", ">", ">=", "==", "!=")


class MixedTypes(Exception):
    """D-MIXED-TYPES: a compile-time error, not a run-time result."""


def one_type(op, a, b):
    """The type `a op b` yields under the hard line: the operands' one type,
    BOOL for a comparison, or MixedTypes."""
    cmp = op in COMPARISONS
    if cmp and a in INTS and b in INTS:
        return BOOL
    if a is b:
        t = a
    elif {a, b} == {FX, PX}:
        t = PX
    else:
        raise MixedTypes(f"{a} with {b}")
    return BOOL if cmp else t


def fits(t, n):
    """(wrapped value, overflow): n wrapped to t, and whether it did not fit."""
    return wrap(t, n), not t.lo <= n <= t.hi


def binop_one(op, a, ta, b, tb):
    """`a op b` under the hard line. Returns (value, type, overflow), where
    overflow is True for a + - * / that does not fit, integer or fixed point
    (question 399 (a), rulings ▸ Seventy-third round 11); the value is then
    the wrapped one the ROM computes."""
    t = one_type(op, ta, tb)
    if op in COMPARISONS:
        # raw units agree for every legal pair: integers, or 256ths (fx, px)
        r = {"<": a < b, "<=": a <= b, ">": a > b, ">=": a >= b, "==": a == b, "!=": a != b}[op]
        return int(r), BOOL, False
    x, y = convert(a, ta, t), convert(b, tb, t)
    if op == "+":
        n = x + y
    elif op == "-":
        n = x - y
    elif op == "*":
        n = (x * y) >> t.frac
    elif op == "/":
        n = trunc_div(x << t.frac, y)
    elif op == "%":
        if t.fixed:
            raise MixedTypes("% on fixed point is not defined in 04 §6")
        n = x - trunc_div(x, y) * y
    else:
        raise ValueError(op)
    v, over = fits(t, n)
    return v, t, over and op != "%"


def neg_one(v, t):
    """`-v` under the hard line: (value, overflow); question 400 checks an
    integer at its signed minimum, and rulings > Seventy-eighth round 3 fixed
    point at its own."""
    return fits(t, -v)


def sat(op, a, b, t):
    """`+|` and `-|` in type t (both operands already t)."""
    r = a + b if op == "+|" else a - b
    return max(t.lo, min(t.hi, r))


def neg(v, t):
    return wrap(t, -v)


def shr(v, t, n):
    return wrap(t, v >> n)


def floor_(v, t):
    return wrap(t, v & ~0xFF)


def ceil_(v, t):
    return wrap(t, (v + 0xFF) & ~0xFF)


def round_(v, t):
    """Half away from zero."""
    m = (abs(v) + 0x80) & ~0xFF
    return wrap(t, m if v >= 0 else -m)


def literal(text, t=FX):
    """A decimal literal: nearest 1/256, ties away from zero. Returns
    (raw, exact) where exact is False when W-INEXACT-LITERAL applies."""
    q = Fraction(text) * 256
    n = math.floor(abs(q) + Fraction(1, 2))
    n = n if q >= 0 else -n
    if not t.lo <= n <= t.hi:
        raise OverflowError(f"{text} does not fit {t}")
    return n, Fraction(n, 256) == Fraction(text)


# ---- tables: sin, atan, rand (the `ldh-tables` stand-in) ----------------------

SIN8 = [round(127 * math.sin(2 * math.pi * i / 256)) for i in range(256)]
# SPIKE CHOICE (04 §6 says "as drafted"; the draft's `SIN[i] / 127 as an fx`
# does not say how the division rounds): trunc(SIN[i] * 256 / 127), which is
# fx ÷ int under 04 §6's `fx ÷ fx` row, and what rom/num computed until
# ruling 30. Superseded; kept for r15.py.
SINFX = [trunc_div(s * 256, 127) for s in SIN8]
# The design's table since rulings ▸ Tenth round 2 (04 §6): round(256·sin),
# read directly as fx. rom/num builds it (ruling 30, rulings ▸ Twenty-eighth
# round 7; it built the 127 draft, SINFX, until 2026-11-09), so sin, cos and
# aim use it; r15.py still measures both. No entry is within 0.0007 of a
# rounding tie, so the tie rule does not matter.
SIN256FX = [round(256 * math.sin(2 * math.pi * i / 256)) for i in range(256)]
# SPIKE CHOICE (the draft says only "an atan2 table of 256 entries"): one
# octant, ATAN[r] = round(atan(r / 256) * 128 / pi), byte angles 0..32.
ATAN = [round(math.atan(r / 256) * 128 / math.pi) for r in range(256)]
assert all(-128 <= s <= 127 for s in SIN8) and 0 <= ATAN[-1] <= 32


def sin_index(t, period):
    """`(t * 256 / period) mod 256` with t: u16, period: u8 (SPIKE CHOICE:
    the draft gives no operand types); the product is u32 by the `*` rule."""
    return trunc_div(t * 256, period) & 0xFF


def sin(t, period):
    return SIN256FX[sin_index(t, period)]


def cos(t, period):
    return SIN256FX[(sin_index(t, period) + 64) & 0xFF]


def xorshift16(x):
    """The draft's 16-bit xorshift with shifts (7, 9, 8)."""
    x ^= (x << 7) & 0xFFFF
    x ^= x >> 9
    x ^= (x << 8) & 0xFFFF
    return x


def rand(state, a, b):
    """`rand(a, b) = a + next() mod (b - a + 1)`; a, b: i16, the modulus a u16
    (SPIKE CHOICE: the draft gives no types). Returns (value, new state)."""
    s = xorshift16(state)
    m = wrap(U16, b - a + 1)
    # SPIKE CHOICE: the full i16 range makes m wrap to 0; rom/num's divider
    # then leaves the dividend as the remainder, i.e. m = 65536.
    return wrap(I16, a + (s % m if m else s)), s


def atan2_byte(dx, dy):
    """Byte angle 0..255 of (dx, dy), y down, 0 = +x, 64 = +y, by the octant
    method rom/num uses: ratio = (min << 8) / max, clipped to 255."""
    ax, ay = abs(dx), abs(dy)
    if ax == 0 and ay == 0:
        return 0
    if ay <= ax:
        a = ATAN[min(255, (ay << 8) // ax)]
    else:
        a = 64 - ATAN[min(255, (ax << 8) // ay)]
    if dx < 0:
        a = 128 - a
    if dy < 0:
        a = -a
    return a & 0xFF


def aim(dx, dy, speed, dirs, table=SIN256FX):
    """aim(from, to, speed, dirs) with (dx, dy) = to - from in whole pixels
    (i16), speed: fx, dirs a power of two <= 256. Returns (vx, vy) as fx.
    `table` is the fx sine table: SIN256FX (the design's, rom/num's) or
    SINFX (the 127 draft, for r15.py's comparison)."""
    a = atan2_byte(dx, dy)
    step = 256 // dirs
    a = ((a + step // 2) & ~(step - 1)) & 0xFF
    vx, _ = binop("*", table[(a + 64) & 0xFF], FX, speed, FX)
    vy, _ = binop("*", table[a], FX, speed, FX)
    return vx, vy, a
