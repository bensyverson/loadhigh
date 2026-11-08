#!/usr/bin/env python3
"""Writes spikes/s1/layout.json, Pong's ROM state map for S2's comparison,
from a built pong.sym and the record offsets of patterns.md §8.

    python3 spikes/s1/mklayout.py WORKDIR/pong.sym
"""
import json, os, sys

syms = {}
for line in open(sys.argv[1]):
    p = line.split()
    if len(p) == 2 and ":" in p[0]:
        syms[p[1]] = int(p[0].split(":")[1], 16)


def h(a):
    return f"${a:04X}"


L = {
    "_about": "S1 Pong ROM state map for S2's trace comparison (design 06, Trace). DMG bus "
              "addresses; multi-byte values little-endian; px is signed 16.8 in 3 bytes "
              "(frac, lo, hi). A run --until 'u16[wTicks] == N' stops inside Publish just "
              "after wTicks advanced, so the state read there is the end of tick N-1. An actor "
              "record is meaningful only while its kind byte is nonzero (bit 7: reserved this "
              "tick, bit 6: kill pending). Built from spikes/s1/rom/pong, lowered from "
              "spikes/patterns.md sha256 826be57b2069884d66473604692a8b8b4b7f72dc4441d02fa0b9c998693b88d1.",
    "ticks": {"address": h(syms["wTicks"]), "type": "u16"},
    "scene": {"address": h(syms["wScene"]), "type": "u8", "enum": {"0": "Title", "1": "Play", "2": "Result"}},
    "vars.p1": {"address": h(syms["wP1"]), "type": "u8"},
    "vars.p2": {"address": h(syms["wP2"]), "type": "u8"},
    "vars.loser": {"address": h(syms["wLoser"]), "type": "u8", "enum": {"0": "player", "1": "cpu"}},
    "rng.0": {"address": h(syms["wRng"]), "type": "u16",
              "note": "16-bit Galois LFSR, shift right, taps $B400, seed $ACE1, one step per rand; "
                      "rand(lo, hi) = ((low byte * (hi - lo + 1)) >> 8) + lo"},
    "measured.tear": {"address": h(syms["wTear"]), "type": "u16"},
    "measured.tear_unallowed": {"address": h(syms["wTearUnallowed"]), "type": "u16"},
    "sfx_requested_this_tick": {"address": h(syms["wSfxReq"]), "type": "u8",
                                "enum": {"0": "none", "1": "blip", "2": "bloop", "3": "point"}},
    "scene.Play.b": {"address": "$D001", "type": "ref", "valid_when": "scene == 1"},
    "scene.trail.main": {"address": "$D003 when scene == 1, else $D001", "type": "trail"},
}


def actor(prefix, base, extra):
    d = {"kind": (0, "u8"), "gen": (1, "u8"), "pos.x": (2, "px"), "pos.y": (5, "px"),
         "frame": (8, "u8"), "flip": (9, "bool"), "pal": (10, "u8"), "visible": (11, "bool"),
         "anim": (12, "u8"), "anim_t": (13, "u8")}
    d.update(extra)
    for k, (o, t) in d.items():
        L[f"{prefix}.{k}"] = {"address": h(base + o), "type": t}


for i, b in enumerate((0xD010, 0xD024)):
    actor(f"actors.paddles[{i}]", b, {"cpu": (14, "bool"), "trail.every_frame": (15, "trail")})
actor("actors.Ball[0]", 0xD040, {"vx": (14, "i8"), "vy": (15, "i8"), "moving": (16, "bool"),
                                 "hits": (17, "u8"), "trail.on_hit": (18, "trail"),
                                 "trail.every_frame": (22, "trail")})
L["pools.paddles.count"] = {"derived": "paddles[i] with kind != 0 and bit 7 clear"}
L["pools.Ball.count"] = {"derived": "Ball[0] with kind != 0 and bit 7 clear"}
L["$ready"] = {"address": h(syms["wTicks"]), "type": "u16", "note": "the tick counter; state is consistent at a stop on --until u16[wTicks] == N"}
L["_types"] = {"ref": "2 bytes: slot index, generation",
               "trail": "4 bytes: resume hi, resume lo, timer lo, timer hi; resume hi 0 is null; "
                        "the resume address is a block label in pong.sym (the trace's `at`)"}
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "layout.json")
with open(out, "w") as f:
    json.dump(L, f, indent=1)
print(out, len(L))
