"""Copies the music app's program into design part 05's block, which a test holds the two the same.

  python3 -I -B scripts/sync_music_block.py          rewrites the block
  python3 -I -B scripts/sync_music_block.py --check  fails if the block is not the program

The program is crates/ldh-interp/tests/it/music_app/music.ldh from `use std.sound` to the test
blocks; the block is the first ```ldh fence under 05-kernel-sequencer.md's "What it looks like in
a program" (crates/ldh-interp/tests/it/music_app/mod.rs ▸ the_program_is_05s_block).
"""

import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROGRAM = os.path.join(ROOT, "crates", "ldh-interp", "tests", "it", "music_app", "music.ldh")
DESIGN = os.path.join(ROOT, "project", "design", "05-kernel-sequencer.md")
HEADING = "## What it looks like in a program"


def program_text():
    with open(PROGRAM) as f:
        source = f.read()
    body = "use std.sound" + source.split("use std.sound", 1)[1]
    return body.split("\n\n// ---- tests")[0].rstrip()


def split_design():
    with open(DESIGN) as f:
        design = f.read()
    head, section = design.split(HEADING, 1)
    before, rest = section.split("```ldh\n", 1)
    block, after = rest.split("\n```", 1)
    return head + HEADING + before + "```ldh\n", block, "\n```" + after


def main(argv):
    before, block, after = split_design()
    want = program_text()
    if argv == ["--check"]:
        if block.rstrip() != want:
            print("05's block is not music.ldh's program; run scripts/sync_music_block.py", file=sys.stderr)
            return 1
        return 0
    if argv:
        print(__doc__, file=sys.stderr)
        return 2
    with open(DESIGN, "w") as f:
        f.write(before + want + after)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
