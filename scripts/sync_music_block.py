"""Copies the music app's program into design part 05's two blocks, which a test holds the same.

  python3 -I -B scripts/sync_music_block.py          rewrites the blocks
  python3 -I -B scripts/sync_music_block.py --check  fails if a block is not its file

The program is crates/ldh-interp/tests/it/music_app/music.ldh from `use std.sound` on and
scenes.ldh from its `use std.sound` on, its four scenes, Begin and their procs. The test blocks
are tests_*.ldh, which the blocks do not hold. The blocks are the first two ```ldh fences under
05-kernel-sequencer.md's "What it looks like in a program" (crates/ldh-interp/tests/it/music_app/
mod.rs ▸ the_program_is_05s_block).
"""

import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP = os.path.join(ROOT, "crates", "ldh-interp", "tests", "it", "music_app")
PROGRAM = os.path.join(APP, "music.ldh")
SCENES = os.path.join(APP, "scenes.ldh")
DESIGN = os.path.join(ROOT, "project", "design", "05-kernel-sequencer.md")
HEADING = "## What it looks like in a program"


def file_text(path):
    with open(path) as f:
        source = f.read()
    return ("use std.sound" + source.split("use std.sound", 1)[1]).rstrip()


def program_text():
    return [file_text(PROGRAM), file_text(SCENES)]


def split_design():
    with open(DESIGN) as f:
        design = f.read()
    head, section = design.split(HEADING, 1)
    before, rest = section.split("```ldh\n", 1)
    first, rest = rest.split("\n```", 1)
    middle, rest = rest.split("```ldh\n", 1)
    second, after = rest.split("\n```", 1)
    return head + HEADING + before, middle, after, [first, second]


def main(argv):
    before, middle, after, blocks = split_design()
    want = program_text()
    if argv == ["--check"]:
        if [b.rstrip() for b in blocks] != want:
            print(
                "05's blocks are not music.ldh's and scenes.ldh's programs; "
                "run scripts/sync_music_block.py",
                file=sys.stderr,
            )
            return 1
        return 0
    if argv:
        print(__doc__, file=sys.stderr)
        return 2
    with open(DESIGN, "w") as f:
        f.write(before + "```ldh\n" + want[0] + "\n```" + middle + "```ldh\n" + want[1] + "\n```" + after)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
