"""Tests for creature_art.py's `assemble`: the per-family sheets a parted
sprite reads (09 ▸ Sprite parts), made from the per-creature sheets.

    python3 -B -I -m unittest discover -s scripts -p 'test_creature_art.py'
"""

import contextlib
import io
import os
import tempfile
import unittest

import creature_art as art

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
ART = os.path.join(ROOT, "examples", "music", "art")
ASSEMBLED = os.path.join(ROOT, "crates", "ldh-interp", "tests", "it", "music_app", "art")


def mark(shade, at):
    """A 32 x 32 frame clear but for one pixel of `shade` at column `at`."""
    grid = [[0] * art.FRAME for _ in range(art.FRAME)]
    grid[0][at] = shade
    return grid


def write_creatures(art_dir):
    """Every creature's sheets, each frame marked by where its pixel sits:
    the creature's index in the roster on row 0's column, the frame's index
    in its shade."""
    for k, name in enumerate(art.ROSTER):
        family = art.FAMILY_OF[name]
        art.write_frames(os.path.join(art_dir, f"{name}.png"), [mark(1 + i, k) for i in range(len(art.POSES))])
        art.write_frames(os.path.join(art_dir, f"{name}-hats.png"),
                         [mark(1 + i % 3, k) for i in range(len(art.HATS[family]))])
        art.write_frames(os.path.join(art_dir, f"{name}-tricks.png"),
                         [mark(1 + i % 3, k) for i in range(len(art.TRICKS))])


def cell(path, row, col):
    width, height, pixels = art.read_png(path)
    frames = art.frames_of(width, art.FRAME, pixels[row * art.FRAME * width:(row + 1) * art.FRAME * width])
    return frames[col]


class Assemble(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.art = os.path.join(self.dir.name, "art")
        self.out = os.path.join(self.dir.name, "out")
        os.makedirs(self.art)
        write_creatures(self.art)
        with contextlib.redirect_stdout(io.StringIO()):
            art.cmd_assemble(self.art, self.out)

    def tearDown(self):
        self.dir.cleanup()

    def test_each_family_has_three_sheets(self):
        want = sorted(f"{fam}{part}.png" for fam in art.FAMILIES for part in ("", "-hats", "-tricks"))
        self.assertEqual(sorted(os.listdir(self.out)), want)

    def test_a_family_sheet_is_its_creatures_down_and_the_programs_poses_across(self):
        width, height, _ = art.read_png(os.path.join(self.out, "wave.png"))
        self.assertEqual((width, height), (art.FRAME * len(art.SPRITE_POSES), art.FRAME * 5))
        cinnamon = art.ROSTER.index("cinnamon")
        self.assertEqual(cell(os.path.join(self.out, "wave.png"), 1, 1), mark(2, cinnamon))

    def test_the_hats_are_the_creatures_own_in_its_row(self):
        jizo = art.ROSTER.index("jizo")
        self.assertEqual(cell(os.path.join(self.out, "noise-hats.png"), 2, 1), mark(2, jizo))

    def test_the_tricks_sheet_opens_with_a_clear_plain_cell(self):
        path = os.path.join(self.out, "pulse-tricks.png")
        width, height, _ = art.read_png(path)
        self.assertEqual((width, height), (art.FRAME * (1 + len(art.TRICKS)), art.FRAME * 6))
        zoey = art.ROSTER.index("zoey")
        self.assertEqual(cell(path, 5, 0), mark(0, 0))
        self.assertEqual(cell(path, 5, 3), mark(3, zoey))   # bowtie, the third trick

    def test_a_part_draws_in_the_tiles_any_of_its_variants_paints(self):
        # Each family's creatures mark row 0 at their roster index: pulse 0-5
        # (tile 0), wave 6-10 (tiles 0 and 1), noise 11-14 (tile 1); a part
        # is drawn over both poses, so each tile counts once a pose.
        self.assertEqual(art.part_tiles(self.art)["pulse"], {"who": 2, "hat": 2, "trick": 2})
        self.assertEqual(art.part_tiles(self.art)["wave"], {"who": 4, "hat": 4, "trick": 4})

    def test_check_passes_what_it_wrote(self):
        self.assertEqual(art.cmd_assemble_check(self.art, self.out), 0)

    def test_check_fails_a_sheet_the_art_has_moved_on_from(self):
        froggy = art.ROSTER.index("froggy")
        art.write_frames(os.path.join(self.art, "froggy.png"), [mark(3, froggy)] * len(art.POSES))
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(art.cmd_assemble_check(self.art, self.out), 1)


class Committed(unittest.TestCase):
    def test_the_interpreters_music_app_sheets_are_assembled_from_the_current_art(self):
        self.assertEqual(art.cmd_assemble_check(ART, ASSEMBLED), 0,
                         f"run: python3 -I scripts/creature_art.py assemble {ART} {ASSEMBLED}")


if __name__ == "__main__":
    unittest.main()
