#!/usr/bin/env python3
"""Copy the music app (crates/ldh-interp/tests/it/music_app) with a composed default song.

  python3 -I scripts/music_song.py OUT_DIR [E0 E1 E2 E3] [--no-draw]

Row r gets a note every Er steps (default 4 8 4 2) of that length in pattern 1, so the band
has notes to start; `ldh build OUT_DIR --out DIR/music.gb` then builds a ROM the tick-cost
tooling (rom_ticks.py) can measure. With --no-draw the Stage's `paint_some()` call is removed,
which isolates the sequencer's cost. crates/ldh/tests/it/music_ticks_rom.rs does the same
rewrite in Rust for its timing test; keep the two in step.
"""
import argparse
import os
import shutil

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
APP = os.path.join(ROOT, "crates", "ldh-interp", "tests", "it", "music_app")

ANCHOR = "  for i in 0..4 { cast_in(i) }\n}\n"

# --no-draw takes out the Stage's one paint call. The exact line is the anchor: a change to the
# Stage's frame makes the flag fail here rather than silently measuring a screen that still draws.
NO_DRAW = "    if drawn && !loading && !leaving { paint_some() }"


def fill(every):
    return (
        "  for i in 0..4 { cast_in(i) }\n"
        "  for r in 0..4 {\n"
        "    for k in 0..16 {\n"
        "      if k % SONG_EVERY[r] == 0 {\n"
        "        let n = if r == 3 { (k % 3) + 1 } else { ((k * 3 + r) % 8) + 1 }\n"
        "        piece.patterns[0].parts[r].steps[k] = sequencer.Step(note: n, len: SONG_EVERY[r])\n"
        "      }\n"
        "    }\n"
        "  }\n"
        "}\n"
        "let SONG_EVERY: u8[4] = [" + ", ".join(str(e) for e in every) + "]\n"
    )


def main():
    p = argparse.ArgumentParser()
    p.add_argument("out")
    p.add_argument("every", nargs="*", type=int, default=[4, 8, 4, 2])
    p.add_argument("--no-draw", action="store_true")
    a = p.parse_args()
    if len(a.every) != 4:
        p.error("four periods")
    shutil.rmtree(a.out, ignore_errors=True)
    shutil.copytree(APP, a.out, ignore=shutil.ignore_patterns("mod.rs"))
    path = os.path.join(a.out, "music.ldh")
    text = open(path).read()
    assert text.count(ANCHOR) == 1, "defaults() changed shape"
    text = text.replace(ANCHOR, fill(a.every))
    if a.no_draw:
        n = text.count(NO_DRAW)
        if n != 1:
            raise SystemExit(
                f"music_song.py --no-draw: music.ldh holds {n} of the Stage's paint line, not 1:\n"
                f"  {NO_DRAW!r}\n"
                "The Stage's frame changed shape; update NO_DRAW here and the timing test."
            )
        text = text.replace(NO_DRAW, "")
    open(path, "w").write(text)


if __name__ == "__main__":
    main()
