#!/usr/bin/env python3
"""Writes the RPG's two songs as hUGETracker .uge files:

  assets/song/overworld_song.uge   calm C major loop, 16 bars, channels 1 and 3
  assets/song/battle_song.uge      faster A minor loop, 16 bars, drum on channel 4

The files are named after the `song` declarations in rpg.ldh, so no `from`
is needed. Both are `timer off` (the driver ticks once a frame) and leave
channel 2 silent for the game's effects. The script writes gbcli song text
and has gbcli convert it, so the .uge is gbcli's own writer's output.

Run: python3 -I tools/compose_songs.py [--check]   (from examples/rpg)
Set GBCLI to the gbcli binary if it is not the sibling checkout's
(../gbcli/target/debug/gbcli beside this repo).
--check exits 1 if a file is missing or differs from what this would write.
"""

import os
import pathlib
import subprocess
import sys
import tempfile

SONGS = pathlib.Path(__file__).resolve().parent.parent / "assets" / "song"
# The sibling gbcli checkout, beside this repo, unless GBCLI says otherwise.
REPO = pathlib.Path(__file__).resolve().parents[3]
GBCLI = os.environ.get("GBCLI", str(REPO.parent / "gbcli" / "target" / "debug" / "gbcli"))

NAMES = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"]
EMPTY = "... .. ... ..."


def note(n):
    """Semitones above C-3 as hUGETracker's name (C-3 sounds as C2 on a square)."""
    return f"{NAMES[n % 12]}{3 + n // 12}"


def triad(root, minor):
    return [root, root + (3 if minor else 4), root + 7]


# Chord name to (root semitone above C, minor).
CHORDS = {
    "C": (0, False), "Dm": (2, True), "Em": (4, True), "F": (5, False),
    "G": (7, False), "Am": (9, True), "E": (4, False),
}


def cell(name, inst):
    return f"{name} {inst:02d} ... ..." if name else EMPTY


def pattern_rows(columns):
    """columns: four dicts of row -> cell text; the pattern's non-empty rows."""
    out = []
    for row in range(64):
        cells = [c.get(row, EMPTY) for c in columns]
        if any(x != EMPTY for x in cells):
            out.append(f"{row:02d} " + " | ".join(cells))
    return out


# ---------------------------------------------------------------------------
# The overworld: C major, 9 ticks a row (about 100 BPM), 4 orders of 4 bars.

OVERWORLD_PROGRESSION = [
    ["C", "Am", "F", "G"],
    ["C", "Am", "F", "G"],
    ["F", "G", "Em", "Am"],
    ["F", "G", "C", "C"],
]
# Chord-tone indexes (0 root, 1 third, 2 fifth, 3 root an octave up) for the
# four melody notes of a bar; the second order's shapes climb a step higher.
OVERWORLD_SHAPES = [
    [(0, 1, 2, 1), (1, 2, 3, 2), (2, 1, 0, 1), (1, 0, 1, 2)],
    [(2, 3, 2, 1), (1, 2, 3, 2), (3, 2, 1, 2), (2, 1, 0, 1)],
    [(0, 1, 2, 1), (2, 3, 2, 1), (1, 2, 1, 0), (0, 1, 2, 3)],
    [(1, 2, 3, 2), (2, 1, 0, 1), (0, 1, 2, 1), (0, 0, 0, 0)],
]


def tone(chord, index, octave_base):
    root, minor = CHORDS[chord]
    t = triad(root, minor) + [root + 12]
    return octave_base + t[index]


def overworld_pattern(order):
    lead, bass = {}, {}
    for bar, chord in enumerate(OVERWORLD_PROGRESSION[order]):
        base = bar * 16
        shape = OVERWORLD_SHAPES[order][bar]
        for beat, index in enumerate(shape):
            if order == 3 and bar == 3:
                if beat == 0:
                    lead[base] = cell(note(tone("C", 3, 36)), 1)
                continue
            lead[base + beat * 4] = cell(note(tone(chord, index, 36)), 1)
        # Bass: root, then root an octave up, written an octave above its
        # pitch because the wave channel sounds two octaves below its name.
        bass[base] = cell(note(tone(chord, 0, 12)), 1)
        bass[base + 8] = cell(note(tone(chord, 0, 24)), 1)
        if bar % 2 == 1:
            bass[base + 12] = cell(note(tone(chord, 2, 12)), 1)
    return [lead, {}, bass, {}]


# ---------------------------------------------------------------------------
# The battle: A minor, 5 ticks a row (about 190 BPM), 4 orders of 4 bars.

BATTLE_PROGRESSION = [
    ["Am", "F", "G", "Am"],
    ["Am", "F", "G", "E"],
    ["Dm", "Am", "G", "E"],
    ["F", "G", "Am", "E"],
]
KICK, SNARE, HAT = ("C-5", 2), ("A-5", 3), ("F-6", 1)


def battle_pattern(order):
    lead, bass, drums = {}, {}, {}
    for bar, chord in enumerate(BATTLE_PROGRESSION[order]):
        base = bar * 16
        # Eight eighth notes: up the triad and back, an octave higher in the
        # last two orders.
        octave = 36 if order < 2 else 48
        for step, index in enumerate((0, 1, 2, 3, 2, 1, 2, 1)):
            lead[base + step * 2] = cell(note(tone(chord, index, octave)), 1)
        for step in range(8):
            n = tone(chord, 2 if step % 4 == 3 else 0, 12 if step % 2 == 0 else 24)
            bass[base + step * 2] = cell(note(n), 1)
        hits = {0: KICK, 4: SNARE, 8: KICK, 12: SNARE, 2: HAT, 10: HAT, 14: HAT}
        if order >= 1:
            hits[6] = KICK
        if order == 3 and bar == 3:
            hits.update({10: SNARE, 12: SNARE, 14: SNARE})
        for off, (name, inst) in hits.items():
            drums[base + off] = cell(name, inst)
    return [lead, {}, bass, drums]


# ---------------------------------------------------------------------------

INSTRUMENTS = """\
instrument square 1 "Lead"
  envelope 11 down 3
  duty 50%

instrument wave 1 "Bass"
  level 50%
  waveform 4

instrument noise 1 "Hat"
  length 4
  envelope 6 down 1
  mode 7-bit

instrument noise 2 "Kick"
  envelope 15 down 2

instrument noise 3 "Snare"
  envelope 12 down 2
"""


def song_text(name, comment, ticks_per_row, pattern_fn):
    out = [
        "format gbcli-song 1",
        f'name "{name}"',
        'artist "LoadHigh"',
        f'comment "{comment}"',
        f"ticks_per_row {ticks_per_row}",
        "timer off",
        "",
        INSTRUMENTS,
        "orders",
    ]
    # Channel 2 is one empty pattern shared by every order.
    for order in range(4):
        out.append(f"{order:02d} P{order} P90 P{10 + order} P{20 + order}")
    for order in range(4):
        cols = pattern_fn(order)
        ids = f"P{order} P90 P{10 + order} P{20 + order}"
        out.append("")
        out.append(f"pattern {ids}")
        out.extend(pattern_rows(cols))
    return "\n".join(out) + "\n"


def songs():
    return {
        "overworld_song.uge": song_text(
            "Overworld", "Calm 16-bar loop; channel 2 is left to the game's effects.",
            9, overworld_pattern),
        "battle_song.uge": song_text(
            "Battle", "Fast 16-bar loop with a noise-channel drum; channel 2 is the effects'.",
            5, battle_pattern),
    }


def to_uge(text):
    with tempfile.TemporaryDirectory() as tmp:
        src = pathlib.Path(tmp) / "song.song"
        dst = pathlib.Path(tmp) / "song.uge"
        src.write_text(text)
        subprocess.run([GBCLI, "song", str(src), "--uge", str(dst)],
                       check=True, stdout=subprocess.DEVNULL)
        return dst.read_bytes()


def main():
    files = {SONGS / name: to_uge(text) for name, text in songs().items()}
    if "--check" in sys.argv[1:]:
        stale = [p for p, b in files.items() if not p.exists() or p.read_bytes() != b]
        for p in stale:
            print(f"stale: {p.name} (run tools/compose_songs.py)", file=sys.stderr)
        return 1 if stale else 0
    SONGS.mkdir(parents=True, exist_ok=True)
    for path, data in files.items():
        path.write_bytes(data)
        print(f"wrote {path.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
