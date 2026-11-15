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

    def test_the_program_declares_all_three_poses(self):
        # rulings ▸ Eighty-sixth round 13: rest, sing and change.
        self.assertEqual(art.SPRITE_POSES, ["rest", "sing", "change"])
        cinnamon = art.ROSTER.index("cinnamon")
        self.assertEqual(cell(os.path.join(self.out, "wave.png"), 1, 2), mark(3, cinnamon))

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

    def test_a_part_draws_in_the_units_any_of_its_variants_paints(self):
        # Each family's creatures mark row 0 at their roster index: pulse 0-5
        # (unit 0), wave 6-10 (units 0 and 1), noise 11-14 (unit 1); a part
        # is drawn over all three poses, and a unit streams whole, so each
        # unit counts two tiles a pose.
        self.assertEqual(art.part_tiles(self.art)["pulse"], {"who": 6, "hat": 6, "trick": 6})
        self.assertEqual(art.part_tiles(self.art)["wave"], {"who": 12, "hat": 12, "trick": 12})

    def test_check_passes_what_it_wrote(self):
        self.assertEqual(art.cmd_assemble_check(self.art, self.out), 0)

    def test_check_fails_a_sheet_the_art_has_moved_on_from(self):
        froggy = art.ROSTER.index("froggy")
        art.write_frames(os.path.join(self.art, "froggy.png"), [mark(3, froggy)] * len(art.POSES))
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(art.cmd_assemble_check(self.art, self.out), 1)


def dots(*marks):
    """A 32 x 32 frame clear but for (row, column, shade) marks."""
    grid = [[0] * art.FRAME for _ in range(art.FRAME)]
    for y, x, shade in marks:
        grid[y][x] = shade
    return grid


# One creature: a body pixel in unit 0 on every pose, a mouth in unit 5
# (row 20, column 8) that sing and change draw in two shades, two hats in
# unit 1, and two tricks that paint the same pixel beside the mouth.
POSES = [dots((0, 0, 1)), dots((0, 0, 1), (20, 8, 1)), dots((0, 0, 1), (20, 8, 2))]
HATS = [dots((0, 8, 1)), dots((0, 8, 2))]
TRICKS = [dots(), dots((20, 9, 3)), dots((20, 9, 3))]


class Store(unittest.TestCase):
    """09 ▸ Sprite parts, Revision 25: each distinct composed 8 x 16 unit
    once, and an index from (frame, unit, each part's variant) to it."""

    def test_each_distinct_composed_unit_is_stored_once(self):
        # unit 0: one; unit 1: a unit a hat, the first the same as unit 0's
        # (a unit is its pixels, wherever it stands); unit 5: rest with a
        # trick, sing and change each plain and with a trick (the two tricks
        # agree, and rest plain is blank): 1 + 1 + 5.
        self.assertEqual(art.store([POSES], [HATS], [TRICKS]).units, 7)

    def test_the_index_has_an_entry_for_each_variant_of_the_parts_that_draw_in_a_cell(self):
        s = art.store([POSES], [HATS], [TRICKS])
        self.assertEqual(s.cells, 9)                 # units 0, 1 and 5 of three poses
        self.assertEqual(s.entries, 3 * 1 + 3 * 2 + 3 * 3)
        self.assertEqual(s.index_bytes, 18 * 1 + 9 * 3)   # one-byte entries: at most 256 units
        self.assertEqual(s.unit_bytes, 7 * 32)

    def test_the_first_parts_variants_share_units_and_multiply_the_index(self):
        s = art.store([POSES, POSES], [HATS, HATS], [TRICKS, TRICKS])
        self.assertEqual((s.units, s.cells, s.entries), (7, 9, 36))

    def test_check_prints_the_units_and_the_index(self):
        with tempfile.TemporaryDirectory() as d:
            write_creatures(d)
            for name in art.ROSTER:
                art.write_frames(os.path.join(d, f"{name}-chooser.png"), [[[0] * 16 for _ in range(16)]])
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(art.cmd_check(d), 0)
        # Every part paints each creature's one pixel, so its units are that
        # pixel in shades 1, 2 and 3: three a creature.
        self.assertIn("froggy: 3 distinct 8 x 16 units", out.getvalue())
        self.assertIn("all 15 creatures: 45 distinct 8 x 16 units", out.getvalue())


class Committed(unittest.TestCase):
    def test_the_interpreters_music_app_sheets_are_assembled_from_the_current_art(self):
        self.assertEqual(art.cmd_assemble_check(ART, ASSEMBLED), 0,
                         f"run: python3 -I scripts/creature_art.py assemble {ART} {ASSEMBLED}")


if __name__ == "__main__":
    unittest.main()
