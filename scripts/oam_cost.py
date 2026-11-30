#!/usr/bin/env python3
"""M-cycles one actor's entry in the object table costs, case by case.

usage: oam_cost.py LDH WORKDIR [LDH2 ...]

For each case, writes a one-actor game under WORKDIR, builds it with each
`ldh` binary given, and times `ObjActor` to `OamRest` with `gbcli run
--measure` (the whole call, plus the caller's `jp c` and the `jp OamRest`,
7 M that every build pays alike); a cycled case times `CycleOrder` to
`OamRest`. Prints one row a case, a column per binary, and each ROM's
bytes used in bank 0. gbcli is `$LDH_GBCLI`, else gbcli on PATH.
"""

import json
import os
import re
import subprocess
import sys

GBCLI = os.environ.get("LDH_GBCLI", "gbcli")

# name, frame width, frame height, spawn arguments, scene preamble
CASES = [
    ("8x16, 1 object", 8, 16, "pos: (40, 40)", ""),
    ("16x16, 2 objects", 16, 16, "pos: (40, 40)", ""),
    ("32x32, 8 objects", 32, 32, "pos: (40, 40)", ""),
    ("32x32 flipped", 32, 32, "pos: (40, 40), flip: true", ""),
    ("32x32, 5 of 8 clear", 32, 32, "pos: (40, 40), frame: s.holes", ""),
    ("32x32 off the left edge", 32, 32, "pos: (-12, 40)", ""),
    ("32x32 off the top edge", 32, 32, "pos: (40, -12)", ""),
    ("32x32 off the right edge", 32, 32, "pos: (148, 40)", ""),
    ("32x32 off the bottom edge", 32, 32, "pos: (40, 130)", ""),
    ("32x32 off the screen", 32, 32, "pos: (200, 40)", ""),
    ("32x32 not visible", 32, 32, "pos: (40, 40), visible: false", ""),
    ("8x16 under a camera", 8, 16, "pos: (40, 40)", "camera = (2, 2)"),
    ("32x32 under a camera", 32, 32, "pos: (40, 40)", "camera = (2, 2)"),
    ("32x32 cycled", 32, 32, "pos: (40, 40)", "sprites cycle"),
    ("8x16 cycled", 8, 16, "pos: (40, 40)", "sprites cycle"),
]


def sheet(width, height):
    """Two frames across: every unit drawn, then some units clear."""
    rows = []
    for y in range(height):
        row = ""
        for frame in range(2):
            for x in range(width):
                col, line = x // 8, y // 16
                clear = frame == 1 and (col + line) % 3 != 0
                if width <= 8 or height <= 16:
                    clear = False
                dot = "3" if (x % 8) == 0 or (y % 8) == (col + line) % 8 else "1"
                row += "." if clear else dot
        rows.append(row)
    head = (
        f"format gbcli-pixels 1\nsize {width * 2} {height}\ncolor . clear\n"
        "color 1 #aaaaaa\ncolor 3 #000000\nrows 0 0\n"
    )
    return head + "\n".join(rows) + "\n"


def game(width, height, args, preamble):
    cycled = preamble == "sprites cycle"
    pre = f"  {preamble}\n" if preamble else ""
    spawn = f"  spawn A({args})\n"
    return (
        "game M { target: dmg, edition: 1 }\n"
        f'sprite s {width}x{height} from "s.pixels" (full, holes)\n'
        f"actor A {width}x{height} sprite s {{}}\n"
        "scene Main {\n"
        + (pre if cycled else spawn + pre)
        + (spawn if cycled else "")
        + "  loop { yield }\n}\nstart Main\n"
    )


def run(args):
    out = subprocess.run(args, capture_output=True, text=True)
    if out.returncode != 0:
        sys.exit(f"{' '.join(args)}\n{out.stdout}{out.stderr}")
    return out.stdout


def measure(ldh, folder, tag, cycled):
    rom = os.path.join(folder, f"{tag}.gb")
    run([ldh, "build", os.path.join(folder, "m.ldh"), "--out", rom])
    start = "CycleOrder" if cycled else "ObjActor"
    out = run(
        [
            GBCLI, "run", rom, "--dir", folder, "--session", f"s-{tag}",
            "--from", "boot", "--frames", "30",
            "--measure", f"{start}..OamRest", "--json",
        ]
    )  # fmt: skip
    m = json.loads(out)["result"]["measure"]["m"]["max"]
    with open(rom[:-3] + ".map") as f:
        used = re.search(r"ROM0: (\d+) bytes? used", f.read()).group(1)
    return m, int(used)


def main():
    if len(sys.argv) < 3 or sys.argv[1].startswith("-"):
        sys.exit(__doc__)
    ldhs = [os.path.abspath(p) for p in [sys.argv[1]] + sys.argv[3:]]
    work = os.path.abspath(sys.argv[2])
    print("case" + " " * 28 + "".join(f"{f'build {i}':>16}" for i in range(len(ldhs))))
    for n, (name, w, h, args, preamble) in enumerate(CASES):
        folder = os.path.join(work, f"case{n}")
        # gbcli keeps its sessions in the nearest .gbcli at or above --dir.
        os.makedirs(os.path.join(folder, ".gbcli"), exist_ok=True)
        with open(os.path.join(folder, "s.pixels"), "w") as f:
            f.write(sheet(w, h))
        with open(os.path.join(folder, "m.ldh"), "w") as f:
            f.write(game(w, h, args, preamble))
        row = f"{name:32}"
        for i, ldh in enumerate(ldhs):
            m, used = measure(ldh, folder, f"b{i}", preamble == "sprites cycle")
            row += f"{m:>8} M {used:>5}B"
        print(row)


if __name__ == "__main__":
    main()
