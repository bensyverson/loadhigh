#!/usr/bin/env python3
"""Spike S7's own figures for chosen scenarios, through spikes/s7/s7.py's
functions on today's tree: the whole tick (TickBegin..TickDone max +
VBlankHandler..AudioTick max + 20 M) and `--frame-budget`'s busiest frame.
`ldh measure`'s cross-check against S7 compares with these
(project/2026-11-15-ldh-measure-against-s7.md;
crates/ldh/tests/it/measure_s7.rs).

    mkdir -p WORKDIR/.gbcli
    python3 -B -I scripts/s7_reference.py WORKDIR plat:run-jump plat:coin8 soko:run600

Each name is ROM:SCENARIO, from s7.py's PLAT_SCENARIOS (rom plat) or
SOKO_PATHS (rom soko). Builds the ROM into WORKDIR first, as s7.py does
(its objects go under spikes/s7/build/, deleted after). GBCLI names the
binary (default gbcli/target/debug/gbcli in the nearest ancestor folder
that has one). Prints s7.py's line per scenario, then one JSON line of
the two figures.
"""
import json
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def _sibling_gbcli():
    """gbcli's debug build in the nearest ancestor holding a gbcli checkout,
    as ldh's tests find it (a worktree sits deeper than the checkout)."""
    d = REPO
    while True:
        p = os.path.join(d, "gbcli", "target", "debug", "gbcli")
        if os.path.isfile(p) or os.path.dirname(d) == d:
            return p
        d = os.path.dirname(d)


os.environ.setdefault("GBCLI", _sibling_gbcli())
sys.path.insert(0, os.path.join(REPO, "spikes", "s7"))
import s7  # noqa: E402

SPANS = ["TickBegin..TickDone", "VBlankHandler..AudioTick"]


def main(argv):
    if len(argv) < 2:
        raise SystemExit(__doc__)
    work = os.path.abspath(argv[0])
    tables = {
        "plat": {label: (keys, pokes) for label, keys, pokes in s7.PLAT_SCENARIOS},
        "soko": {label: (keys, pokes) for label, keys, pokes in s7.SOKO_PATHS},
    }
    built = set()
    for name in argv[1:]:
        rom, label = name.split(":")
        if rom not in built:
            s7.build(work, rom)
            built.add(rom)
        keys, pokes = tables[rom][label]
        # s7.py's run_scenarios measures these two in 20 iterations.
        n = 20 if label in ("ceiling", "coin8") else 600
        out = s7.scenario(work, rom, label, keys, SPANS, pokes=pokes, n=n)
        fb = out["frame_budget"]
        print(json.dumps({"name": name, "whole_tick": out.get("whole_tick"),
                          "busiest_frame": fb["active_max"], "lag": fb["lag"],
                          "spans": out["spans"]}), flush=True)


if __name__ == "__main__":
    main(sys.argv[1:])
