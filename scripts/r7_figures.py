"""R7's compiled figures for the platformer: fixtures/programs/plat.ldh built by
`ldh build` and measured under spike S7's five scenarios (S7's retired s7.py ▸
PLAT_SCENARIOS), beside S7's hand-lowered figures
(project/2026-11-07-spike-s7-kernels.md); and with `sokoban`, for Sokoban:
examples/sokoban/sokoban.ldh, copied into WORKDIR with placeholder art (plat_art.py's
figures: hero's three frames, the crate, the three cell kinds), measured on
level 3 under S7's Sokoban scenarios (S7's retired s7.py ▸ SOKO_PATHS: run600 and
the one-press paths S7 sets up without raw pokes). Level 3 is reached as S2 to
S6's tests reach their level: `level_no` poked to 2 at tick 8 and Select
pressed there, so the scene starts again on level 3; S7's keys run from tick 16.
With `scroller`, R7's acceptance program: spike S4's scroller
(examples/scroller/scroller.ldh, its art checked in by plat_art.py), measured under
its own tests' key scripts X1 to X6 (X7's is X2's) as ldh-oracle's
scroller_rom.rs plays them on the interpreter and records them (held sets
and pokes from tick 0, frozen here): the dead zone, level 1 run at full
speed (a column streamed every five or six ticks, walkers and lifts spawned
into the band), a coin collected and run back over, a walker despawned and
spawned again, a lift ride, and the respawn `cut fade 16` with its camera
jump. R7's gate for it is no gameplay tick over the frame, 100% (rulings ▸
Hundred-sixth round 1, which replaced 85%).

    LDH_GBCLI=../gbcli/target/debug/gbcli python3 -I -B scripts/r7_figures.py WORKDIR [sokoban|scroller] [--passes LIST]

`--passes LIST` builds with those optimization passes (crates/ldh-opt: `all`, the
default as for `ldh build`, `none`, or names joined by commas), passed to `ldh
build`, `ldh ir` and `ldh measure`, so each pass's gain is measured against the
build without it.

Needs `cargo build -p ldh --example tick_costs` (it runs both). For each scenario:

- `ldh measure` itself, under S7's keys shifted to start at tick 8 (the verb takes
  no pokes, so the scenarios that set the hero up start it at START instead);
- the same measurement with S7's pokes (crates/ldh/examples/tick_costs.rs, which
  calls `ldh measure`'s own measure_ticks with them): S7 boots to tick 8, pokes
  its state and runs its keys from there, so the input here holds S7's pokes at
  tick 8 and its keys 8 ticks on, and runs 608 ticks. The gameplay worst is over
  ticks 8 to 607 that the verb gates: it leaves out the ticks the verb lists apart
  and exempts (06 ▸ Budgets), each scene change behind the cut and each tick that
  ran with the display off, a scene's first with its picture (question 640 (a)),
  as the example reports them by the verb's own report, and each tick's figure
  leaves out a `cut`'s between-ticks wait before it, listed apart (Revision 615).
- a cycle profile of the gameplay worst tick: each phase and routine, inclusive.

Prints a Markdown report on stdout and writes WORKDIR/r7-figures.json.
"""

import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROGRAM = os.path.join(ROOT, "fixtures", "programs", "plat.ldh")
FRAME_M = 17556
START_TICK = 8
RUN_TICKS = 600

HERO = "actors.Hero[0]."


def px(v):
    return int(round(v * 256))


HERO_AT_72 = [(HERO + "pos.x", px(72))]
LIVES_99 = [("vars.lives", 99)]
# (label, S7's keys in frames from its start, pokes): S7's retired s7.py ▸ PLAT_SCENARIOS.
SCENARIOS = [
    (
        "run-jump",
        "RIGHT@1 A@10 -A@40 A@60 -A@90 -RIGHT@120 LEFT@121 A@140 -A@170 A@200 "
        "-A@230 -LEFT@260 RIGHT@261 A@280 -A@310 A@330 -A@360 -RIGHT@400 LEFT@401 "
        "A@420 -A@450 A@480 -A@510 -LEFT@599",
        HERO_AT_72 + LIVES_99,
    ),
    ("stand", "", LIVES_99),
    (
        "ceiling",
        "RIGHT@1 -RIGHT@20",
        [
            (HERO + "pos.x", px(52)),
            (HERO + "pos.y", px(66.5)),
            (HERO + "vel.x", px(1.5)),
            (HERO + "vel.y", px(-4)),
        ]
        + LIVES_99,
    ),
    (
        "coin8",
        "RIGHT@1 -RIGHT@30",
        [
            (HERO + "pos.x", px(60)),
            (HERO + "pos.y", px(110)),
            (HERO + "vel.x", px(1.5)),
            (HERO + "vel.y", px(1)),
            ("vars.coins", 7),
        ]
        + LIVES_99,
    ),
    ("goto", "RIGHT@1 -RIGHT@40 START@200 -START@203", [("vars.lives", 1)]),
]
BUTTONS = {"RIGHT": "right", "LEFT": "left", "UP": "up", "DOWN": "down", "A": "a",
           "B": "b", "START": "start", "SELECT": "select"}


def run(*args, env=None):
    p = subprocess.run(args, cwd=ROOT, capture_output=True, text=True, env=env)
    if p.returncode != 0:
        sys.exit(f"{' '.join(args)}: exit {p.returncode}\n{p.stdout}{p.stderr}")
    return p.stdout


def held_changes(keys, offset):
    """S7's press/release tokens as input.json's held-set changes, `offset` ticks on."""
    held, out = set(), {}
    for tok in keys.split():
        name, at = tok.lstrip("-").split("@")
        if tok.startswith("-"):
            held.discard(BUTTONS[name])
        else:
            held.add(BUTTONS[name])
        out[int(at) + offset] = sorted(held)
    return [[t, b] for t, b in sorted(out.items())]


def shifted_tokens(keys, offset):
    return " ".join(
        f"{'-' if t.startswith('-') else ''}{t.lstrip('-').split('@')[0].lower()}"
        f"@{int(t.split('@')[1]) + offset}"
        for t in keys.split()
    )


# (label, S7's keys from level 3's start, pokes): S7's retired s7.py ▸ SOKO_PATHS,
# less p-crate-crate and p-crate-wall, whose raw pokes are S7's own layout's.
SOKO_RUN = ("UP@10 -UP@12 UP@30 -UP@32 UP@50 -UP@52 LEFT@70 -LEFT@72 LEFT@90 -LEFT@92 "
            "LEFT@110 -LEFT@112 DOWN@130 -DOWN@132 B@150 -B@152 B@170 -B@172 B@190 -B@192 "
            "RIGHT@210 -RIGHT@212 DOWN@230 -DOWN@232 DOWN@250 -DOWN@252 LEFT@270 -LEFT@272 "
            "LEFT@290 -LEFT@292 LEFT@310 -LEFT@312 LEFT@330 -LEFT@332 UP@350 -UP@352 "
            "B@370 -B@372 B@390 -B@392 B@410 -B@412 RIGHT@450 -RIGHT@452 UP@470 -UP@472 "
            "UP@490 -UP@492 LEFT@510 -LEFT@512 LEFT@530 -LEFT@532 DOWN@550 -DOWN@552 "
            "B@570 -B@572")
SOKO_SCENARIOS = [
    ("run600", SOKO_RUN, []),
    ("p-wall", "RIGHT@1 -RIGHT@3", []),
    ("p-free", "LEFT@1 -LEFT@3", []),
    ("p-shove", "UP@1 -UP@3", []),
    ("undo-shove", "UP@1 -UP@3 B@20 -B@22", []),
]
# Sokoban: level 3 by a poke and Select at START_TICK, S7's keys from here.
SOKO_KEYS_AT = 16

SCROLLER = os.path.join(ROOT, "examples", "scroller", "scroller.ldh")
# (label, input): the scroller's tests' scripts as crates/ldh-oracle/tests/it/
# scroller_rom.rs records them (pinned to level 1, as the tests are:
# project/gotchas.md ▸ The scroller's tests run on a jump schedule).
SCROLL_SCENARIOS = [
    ("x1-dead-zone", {"ticks": 85, "keys": [[0, ["right"]]], "pokes": []}),
    ("x2-run-level1", {"ticks": 842, "keys": [
        [0, ["right"]], [59, ["a", "right"]], [79, ["right"]], [274, ["a", "right"]],
        [294, ["right"]], [403, []], [579, ["right"]], [580, ["a", "right"]],
        [600, ["right"]], [646, ["a", "right"]], [666, ["right"]],
        [787, ["a", "right"]], [807, ["right"]]], "pokes": []}),
    ("x3-coin-back", {"ticks": 443, "keys": [[3, ["right"]], [223, ["left"]]], "pokes": [
        [2, [["actors.Hero[0].pos.x", 20480], ["actors.Hero[0].pos.y", 10240]]]]}),
    ("x4-despawn", {"ticks": 955, "keys": [
        [97, ["right"]], [146, ["a", "right"]], [166, ["right"]], [186, ["a", "right"]],
        [206, ["right"]], [317, ["left"]], [435, ["a", "left"]], [455, ["left"]],
        [529, ["right"]], [610, ["a", "right"]], [630, ["right"]], [741, ["left"]],
        [859, ["a", "left"]], [879, ["left"]]],
        "pokes": [[456, [["actors.Walker[0].squashed", 1]]]]}),
    ("x5-lift", {"ticks": 607, "keys": [[2, ["right"]], [70, ["a", "right"]],
                                         [90, ["right"]], [485, []]], "pokes": [
        [0, [["vars.lives", 99]]],
        [485, [["actors.Hero[0].pos.x", 116096], ["actors.Hero[0].pos.y", 8192],
               ["actors.Hero[0].vel.x", 0], ["actors.Hero[0].vel.y", 0]]]]}),
    ("x6-respawn-cut", {"ticks": 341, "keys": [[2, ["right"]], [70, ["a", "right"]],
                                                [90, ["right"]], [218, []]], "pokes": [
        [0, [["vars.lives", 99]]], [218, [["actors.Hero[0].killed", 1]]]]}),
]


def tokens_of(changes):
    """Held-set changes as `ldh measure`'s key tokens."""
    held, out = set(), []
    for tick, now in changes:
        now = set(now)
        out += [f"-{b}@{tick}" for b in sorted(held - now)]
        out += [f"{b}@{tick}" for b in sorted(now - held)]
        held = now
    return " ".join(out)


def sokoban_program(work):
    """examples/sokoban/sokoban.ldh in WORKDIR/sokoban, with placeholder art."""
    sys.path.insert(0, os.path.join(ROOT, "scripts"))
    import plat_art  # noqa: E402  (scripts/ is not on an isolated path)

    folder = os.path.join(work, "sokoban")
    sprites = os.path.join(folder, "assets", "sprites")
    tiles = os.path.join(folder, "assets", "tiles")
    os.makedirs(sprites, exist_ok=True)
    os.makedirs(tiles, exist_ok=True)
    plat_art.OUT = sprites
    plat_art.sheet("hero.png", 3)
    plat_art.sheet("crate.png", 1)
    shades = [plat_art.BLACK, plat_art.WHITE, plat_art.LIGHT]
    w = 16 * len(shades)
    plat_art.png(os.path.join(tiles, "cells.png"), w, 16,
                 [shades[x // 16] for _ in range(16) for x in range(w)])
    program = os.path.join(folder, "sokoban.ldh")
    with open(os.path.join(ROOT, "examples", "sokoban", "sokoban.ldh")) as src, open(program, "w") as dst:
        dst.write(src.read())
    return program


def names(work, passes):
    """Block label prefix (S<script>) to the script's or routine's name."""
    lir = json.loads(run("target/debug/ldh", "ir", PROGRAM, "--json", "--passes", passes))["result"]["lir"]
    out = {}
    for i, s in enumerate(lir["scripts"]):
        out[f"S{i}"] = s["name"]
    for j, r in enumerate(lir["routines"]):
        out[f"S{len(lir['scripts']) + j}"] = r["name"]
    return out


def label_name(label, by_sid):
    sid, _, block = label.partition("_B")
    if sid in by_sid and block.isdigit():
        return f"{by_sid[sid]} (block {block})" if block != "0" else by_sid[sid]
    return label


def main():
    global PROGRAM
    argv = sys.argv[1:]
    passes = "all"
    if "--passes" in argv:
        at = argv.index("--passes")
        if at + 1 >= len(argv):
            sys.exit(__doc__)
        passes = argv[at + 1]
        del argv[at:at + 2]
    if argv[:1] in (["sokoban"], ["scroller"]):
        sys.exit(f"r7_figures.py: WORKDIR comes first, then the game: "
                 f"r7_figures.py WORKDIR {argv[0]}\n\n{__doc__}")
    if len(argv) not in (1, 2) or argv[1:] not in ([], ["sokoban"], ["scroller"]):
        sys.exit(__doc__)
    soko = argv[1:] == ["sokoban"]
    scroll = argv[1:] == ["scroller"]
    work = os.path.abspath(argv[0])
    os.makedirs(work, exist_ok=True)
    env = dict(os.environ)
    if soko:
        PROGRAM = sokoban_program(work)
    if scroll:
        PROGRAM = SCROLLER
    rom = os.path.join(work, "sokoban.gb" if soko else "scroller.gb" if scroll else "plat.gb")
    run("cargo", "build", "-q", "-p", "ldh", "--bin", "ldh", "--example", "tick_costs")
    run("target/debug/ldh", "build", PROGRAM, "--out", rom, "--passes", passes, env=env)
    layout = rom[:-3] + ".layout.json"
    by_sid = names(work, passes)
    report = {}
    if scroll:
        scenarios = [(label, inp, None) for label, inp in SCROLL_SCENARIOS]
    else:
        scenarios = SOKO_SCENARIOS if soko else SCENARIOS
    first = SOKO_KEYS_AT if soko else 0 if scroll else START_TICK
    for label, keys, pokes in scenarios:
        if scroll:
            inp = keys
            # `ldh measure` takes no pokes: the verb runs the key-only scripts.
            verb = '{"result": {"scenes": []}}'
            if not inp["pokes"]:
                verb = run("target/debug/ldh", "measure", PROGRAM, "--logic-ticks",
                           str(inp["ticks"]), "--keys", tokens_of(inp["keys"]), "--json",
                           "--passes", passes, env=env)
        elif soko:
            # `ldh measure` takes no pokes, so it cannot reach level 3.
            verb = '{"result": {"scenes": []}}'
            inp = {
                "ticks": SOKO_KEYS_AT + RUN_TICKS,
                "keys": [[START_TICK, ["select"]], [START_TICK + 1, []]]
                + held_changes(keys, SOKO_KEYS_AT),
                "pokes": [[START_TICK, [["vars.level_no", 2]]]],
            }
        else:
            verb = run("target/debug/ldh", "measure", PROGRAM, "--logic-ticks",
                       str(START_TICK + RUN_TICKS),
                       *(["--keys", shifted_tokens(keys, START_TICK)] if keys else []), "--json",
                       "--passes", passes, env=env)
            inp = {
                "ticks": START_TICK + RUN_TICKS,
                "keys": held_changes(keys, START_TICK),
                "pokes": [[START_TICK, [[p, v] for p, v in pokes]]],
            }
        path = os.path.join(work, f"{label}.input.json")
        with open(path, "w") as f:
            json.dump(inp, f)
        example = os.path.join(ROOT, "target", "debug", "examples", "tick_costs")
        costs = run(example, rom, layout, path, env=env)
        ticks = json.loads(costs)["ticks"]
        apart, gameplay = [], []
        for tick, scene, m, exempt in ticks:
            if exempt:
                apart.append((tick, scene, m, exempt))
            elif tick >= first:
                gameplay.append((tick, scene, m))
        # A `cut`'s between-ticks wait, which the verb takes out of the
        # tick after the one that armed it and lists apart (06 ▸ Budgets,
        # Revision 615).
        cuts = [(t, m) for t, m in json.loads(costs)["cut_waits"]]
        worst = max(gameplay, key=lambda x: x[2])
        prof = json.loads(run(example, rom, layout, path, str(worst[0]), env=env))["profile"]
        mean = sum(m for _, _, m in gameplay) / len(gameplay)
        report[label] = {
            "cuts": cuts,
            "ldh_measure": json.loads(verb)["result"]["scenes"],
            "worst": {"tick": worst[0], "scene": worst[1], "m": worst[2]},
            "mean": round(mean),
            "over_frame": sum(1 for _, _, m in gameplay if m > FRAME_M),
            "apart": apart,
            "profile": [[label_name(r[0], by_sid), r[1], r[2] // 4, r[3] // 4] for r in prof],
        }
    with open(os.path.join(work, "r7-figures.json"), "w") as f:
        json.dump(report, f, indent=1)
    print("| scenario | gameplay worst (tick) | % frame | mean | ticks over the frame | apart: tick, M, why |")
    print("|---|---|---|---|---|---|")
    for label, r in report.items():
        w = r["worst"]
        apart = "; ".join(f"{t}: {m:,} ({why})" for t, _, m, why in r["apart"])
        apart += "".join(f"; before {t}: {m:,} (a `cut`'s wait)" for t, m in r["cuts"])
        print(f"| {label} | {w['m']:,} ({w['tick']}) | {100 * w['m'] / FRAME_M:.1f}% | "
              f"{r['mean']:,} ({100 * r['mean'] / FRAME_M:.1f}%) | {r['over_frame']} | {apart} |")
    print()
    print("`ldh measure` itself (keys only, no pokes):")
    for label, r in report.items():
        for s in r["ldh_measure"]:
            w = s["worst"]
            if w:
                print(f"- {label}: scene {s['scene']} worst tick {w['tick']}, {w['m']:,} M "
                      f"({w['per_mille'] / 10:.1f}%), {s['overran']} over the frame")
    for label, r in report.items():
        print(f"\nWhere {label}'s gameplay worst tick ({r['worst']['tick']}) goes, M-cycles inclusive:\n")
        print("| routine | calls | inclusive M | exclusive M |")
        print("|---|---|---|---|")
        for name, calls, inc, exc in r["profile"][:30]:
            print(f"| {name} | {calls} | {inc:,} | {exc:,} |")


if __name__ == "__main__":
    main()
