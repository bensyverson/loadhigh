"""R7's compiled figures for the platformer: fixtures/programs/plat.ldh built by
`ldh build` and measured under spike S7's five scenarios (spikes/s7/s7.py ▸
PLAT_SCENARIOS), beside S7's hand-lowered figures
(project/2026-11-07-spike-s7-kernels.md).

    LDH_GBCLI=../gbcli/target/debug/gbcli python3 -I -B scripts/r7_figures.py WORKDIR

Needs `cargo build -p ldh --example tick_costs` (it runs both). For each scenario:

- `ldh measure` itself, under S7's keys shifted to start at tick 8 (the verb takes
  no pokes, so the scenarios that set the hero up start it at START instead);
- the same measurement with S7's pokes (crates/ldh/examples/tick_costs.rs, which
  calls `ldh measure`'s own measure_ticks with them): S7 boots to tick 8, pokes
  its state and runs its keys from there, so the input here holds S7's pokes at
  tick 8 and its keys 8 ticks on, and runs 608 ticks. The gameplay worst is over
  ticks 8 to 607 that are neither a scene-change tick (exempt, 06 ▸ Budgets) nor
  the first tick of a scene, which runs with the display off and holds the
  scene-start picture (open question 640); those are listed apart.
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
# (label, S7's keys in frames from its start, pokes): spikes/s7/s7.py ▸ PLAT_SCENARIOS.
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


def names(work):
    """Block label prefix (S<script>) to the script's or routine's name."""
    lir = json.loads(run("target/debug/ldh", "ir", PROGRAM, "--json"))["result"]["lir"]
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
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    work = os.path.abspath(sys.argv[1])
    os.makedirs(work, exist_ok=True)
    env = dict(os.environ)
    rom = os.path.join(work, "plat.gb")
    run("cargo", "build", "-q", "-p", "ldh", "--bin", "ldh", "--example", "tick_costs")
    run("target/debug/ldh", "build", PROGRAM, "--out", rom, env=env)
    layout = rom[:-3] + ".layout.json"
    by_sid = names(work)
    report = {}
    for label, keys, pokes in SCENARIOS:
        verb = run("target/debug/ldh", "measure", PROGRAM, "--logic-ticks", str(START_TICK + RUN_TICKS),
                   *(["--keys", shifted_tokens(keys, START_TICK)] if keys else []), "--json",
                   env=env)
        inp = {
            "ticks": START_TICK + RUN_TICKS,
            "keys": held_changes(keys, START_TICK),
            "pokes": [[START_TICK, [[p, v] for p, v in pokes]]],
        }
        path = os.path.join(work, f"{label}.input.json")
        with open(path, "w") as f:
            json.dump(inp, f)
        example = os.path.join(ROOT, "target", "debug", "examples", "tick_costs")
        ticks = json.loads(run(example, rom, layout, path, env=env))["ticks"]
        apart, gameplay = [], []
        after_start = {0}
        for tick, scene, m, started in ticks:
            if started:
                after_start.add(tick + 1)
            if started or tick in after_start:
                apart.append((tick, scene, m, "scene change" if started else "display-off first tick"))
            elif tick >= START_TICK:
                gameplay.append((tick, scene, m))
        worst = max(gameplay, key=lambda x: x[2])
        mean = sum(m for _, _, m in gameplay) / len(gameplay)
        prof = json.loads(run(example, rom, layout, path, str(worst[0]), env=env))["profile"]
        report[label] = {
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
