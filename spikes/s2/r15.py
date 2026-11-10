#!/usr/bin/env python3
"""Spike S2, R15: are the spec constants representable in px (16.8) and fx
(8.8), and how far are aim vectors off, for both sine tables?

  python3 -I spikes/s2/r15.py

It measures the 127-scaled draft table (SINFX, which rom/num built until
ruling 30 moved it to the 256 table, rulings ▸ Twenty-eighth round 7) and the
design's 256-scaled table (SIN256FX, 04 §6 since rulings ▸ Tenth round 2),
against the original 1/256 bound and the adopted 4/256 bound. It exits 1 if
any configuration of the design's table exceeds 4/256.

The constants are every fractional or physics figure in project/bakeoff/specs.md
(line numbers as of 2026-11-07). The aim vectors are ldh_num.aim's, which
rom/num reproduces bit for bit (num.py); the reference is the exact vector
speed * (cos, sin) of the same quantized angle, and of the unquantized angle.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ldh_num as N  # noqa: E402

# (value, unit, where): unit "fx" for a per-frame speed or acceleration, "px" for a position
CONSTANTS = [
    (2, "fx", "specs:34 Pong paddle 2 px/frame"), (1, "fx", "specs:35 CPU paddle 1 px/frame"),
    (1, "fx", "specs:40 ball vx, vy +-1"), (0.125, "fx", "specs:104 accel 0.125 px/f^2"),
    (1.5, "fx", "specs:104 max 1.5 px/f"), (0.25, "fx", "specs:104 decel 0.25 px/f^2"),
    (0.25, "fx", "specs:105 gravity 0.25"), (4, "fx", "specs:105 terminal 4 px/f"),
    (-4, "fx", "specs:106 jump vy -4"), (-1, "fx", "specs:106 release vy -1"),
    (0.5, "fx", "specs:110 walker 0.5 px/f"), (-3, "fx", "specs:114 death vy -3"),
    (1, "fx", "specs:140 top-down 1 px/f"), (0.5, "fx", "specs:142 old man 0.5 px/f"),
    (0.5, "fx", "specs:175 star field 0.5 px/f"), (1.5, "fx", "specs:177 ship 1.5 px/f"),
    (1, "fx", "specs:181 dart 1 px/f"), (24, "fx", "specs:181 dart amplitude 24 px"),
    (0.25, "fx", "specs:182 turret 0.25 px/f"), (1.5, "fx", "specs:182 bullet 1.5 px/f"),
    (0.5, "fx", "specs:183 boss 0.5 px/f"), (1.5, "fx", "specs:224 scroller max 1.5 px/f"),
    (0.5, "fx", "specs:227 lift 0.5 px/f"), (2, "fx", "specs:341 water 2 x sin"),
    (0.05, "fx", "specs:351 car accel +0.05/frame"), (0.02, "fx", "specs:351 car coast -0.02"),
    (4, "fx", "specs:351 car max 4"), (2.5, "fx", "specs:352 rival 2.5"), (3, "fx", "specs:352 rival 3"),
    (24, "px", "specs:183 boss y 24"), (144, "px", "specs:35 paddle x 144"),
    (640, "px", "specs:247 overworld 40 cells x 16 px"), (1024, "px", "scroller 128 cells x 8 px"),
]


def representable():
    rows, bad = [], 0
    for v, unit, where in CONSTANTS:
        t = N.FX if unit == "fx" else N.PX
        raw = v * 256
        fits = t.lo <= round(raw) <= t.hi
        exact = fits and float(raw).is_integer()
        bad += not exact
        got = N.literal(str(v), t)[0] / 256 if fits else None
        rows.append(f"{'exact' if exact else 'NOT  '} {v:>8} {unit}  -> {got}  {where}")
    return rows, bad


BOUND = 4  # the adopted per-component bound, in 1/256 (rulings ▸ Tenth round 2)
TABLES = (("127 (draft)", N.SINFX), ("256 (design, 04 §6)", N.SIN256FX))


def aim_errors(speed, dirs, table):
    s = N.literal(str(speed), N.FX)[0]
    worst_q = worst_true = 0.0
    for a in range(256):
        # a target at angle a, far enough that the angle is exact
        th = 2 * math.pi * a / 256
        dx, dy = round(10000 * math.cos(th)), round(10000 * math.sin(th))
        vx, vy, qa = N.aim(dx, dy, s, dirs, table)
        qth = 2 * math.pi * qa / 256
        ex, ey = speed * math.cos(qth), speed * math.sin(qth)
        worst_q = max(worst_q, abs(vx / 256 - ex), abs(vy / 256 - ey))
        tx, ty = speed * math.cos(th), speed * math.sin(th)
        worst_true = max(worst_true, abs(vx / 256 - tx), abs(vy / 256 - ty))
    return worst_q, worst_true


def main():
    rows, bad = representable()
    print("\n".join(rows))
    print(f"\n{len(CONSTANTS)} constants; not exactly representable: {bad}")
    design_over = 0
    for name, table in TABLES:
        sin_err = max(abs(table[i] / 256 - math.sin(2 * math.pi * i / 256)) for i in range(256))
        print(f"\nSIN table {name}: worst error vs sin {sin_err * 256:.3f}/256")
        over1 = over4 = 0
        for speed in (0.5, 1, 1.5, 2):
            for dirs in (16, 32, 256):
                q, t = aim_errors(speed, dirs, table)
                over1 += q > 1 / 256
                over4 += q > BOUND / 256
                print(f"aim speed {speed} dirs {dirs}: worst component error vs the quantized angle "
                      f"{q * 256:.3f}/256 {'ok' if q <= BOUND / 256 else 'OVER'} at {BOUND}/256; "
                      f"vs the true angle {t:.4f} px/f")
        print(f"table {name}: configurations over 1/256: {over1} of 12; over {BOUND}/256: {over4} of 12")
        if table is N.SIN256FX:
            design_over = over4
    sys.exit(1 if design_over else 0)


if __name__ == "__main__":
    main()
