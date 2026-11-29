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


def write_drums(art_dir, names=None):
    """The drums' sheet: six 16 x 16 cells, each marked by its kit index on
    its first row, named by the chars file's last line."""
    frames = []
    for i in range(len(art.DRUMS)):
        grid = [[0] * art.DRUM_CELL for _ in range(art.DRUM_CELL)]
        grid[0][i] = 1 + i % 3
        frames.append(grid)
    art.write_frames(os.path.join(art_dir, art.DRUM_FILE), frames)
    with open(os.path.join(art_dir, art.DRUM_CHARS), "w") as f:
        f.write("# the drums\n" + " ".join(names or art.DRUMS) + "\n")


def write_creatures(art_dir):
    """Every creature's sheets, each frame marked by where its pixel sits:
    the creature's index in the roster on row 0's column, the frame's index
    in its shade; and the drums' sheet beside them."""
    for k, name in enumerate(art.ROSTER):
        family = art.FAMILY_OF[name]
        art.write_frames(os.path.join(art_dir, f"{name}.png"), [mark(1 + i, k) for i in range(len(art.POSES))])
        art.write_frames(os.path.join(art_dir, f"{name}-hats.png"),
                         [mark(1 + i % 3, k) for i in range(len(art.HATS[family]))])
        art.write_frames(os.path.join(art_dir, f"{name}-tricks.png"),
                         [mark(1 + i % 3, k) for i in range(len(art.TRICKS))])
    write_drums(art_dir)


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
        self.assertEqual((width, height),
                         (art.FRAME * (1 + len(art.TRICKS)), art.FRAME * len(art.FAMILIES["pulse"])))
        zoey = art.ROSTER.index("zoey")
        self.assertEqual(cell(path, zoey, 0), mark(0, 0))
        self.assertEqual(cell(path, zoey, 3), mark(3, zoey))   # bowtie, the third trick

    def test_a_part_draws_in_the_units_any_of_its_variants_paints(self):
        # Each family's creatures mark row 0 at their roster index: pulse 0-4
        # (unit 0), wave 5-9 (units 0 and 1), noise 10-14 (unit 1); a part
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
    """09 ▸ Sprite parts, Revisions 25 and 26: each distinct composed 8 x 16
    unit once, and an index from (slot, each part's variant) to it."""

    def test_each_distinct_composed_unit_is_stored_once(self):
        # unit 0: one; unit 1: a unit a hat, the first the same as unit 0's
        # (a unit is its pixels, wherever it stands); unit 5: rest with a
        # trick, sing and change each plain and with a trick (the two tricks
        # agree, and rest plain is blank): 1 + 1 + 5.
        self.assertEqual(art.store([POSES], [HATS], [TRICKS]).units, 7)

    def test_the_index_has_an_entry_for_each_variant_of_the_parts_that_draw_in_a_slot(self):
        # Revision 26: the index is kept by slot, not by cell, since the
        # cells that share a slot have the same entries; it was 9 cells and
        # 18 entries.
        s = art.store([POSES], [HATS], [TRICKS])
        self.assertEqual(s.slots, 5)                 # unit 0's, unit 1's and unit 5's three
        self.assertEqual(s.entries, 1 + 2 + 3 * 3)
        self.assertEqual(s.index_bytes, 12 * 1 + 5 * 3)   # one-byte entries: at most 256 units
        self.assertEqual(s.unit_bytes, 7 * 32)

    def test_the_first_parts_variants_share_units_and_multiply_the_index(self):
        s = art.store([POSES, POSES], [HATS, HATS], [TRICKS, TRICKS])
        self.assertEqual((s.units, s.slots, s.entries), (7, 5, 24))

    def test_frames_share_a_slot_where_their_base_unit_is_the_same(self):
        # 04 §7 ▸ Sprite parts, Revision 168: unit 0 is the same body on
        # every pose (one slot); unit 1 is blank in every pose, the hats'
        # (one slot); unit 5 is blank, the mouth and the mouth half open
        # (three); the other units no look paints take none.
        self.assertEqual(art.slots([POSES], [HATS], [TRICKS]), [1, 1, 0, 0, 0, 3, 0, 0])

    def test_a_slot_is_shared_only_where_every_first_part_variant_agrees(self):
        # A second creature whose sing pose moves its body pixel: unit 0's
        # rest and change still agree for both creatures, sing does not.
        other = [POSES[0], dots((1, 0, 1), (20, 8, 1)), POSES[2]]
        self.assertEqual(art.slots([POSES, other], [HATS, HATS], [TRICKS, TRICKS])[0], 2)

    def test_a_parts_tiles_are_two_for_each_slot_it_draws_in(self):
        # who draws in every slot (09 Revision 27: each creature has its own
        # drawing of the later parts), five here: unit 0's, unit 1's and unit
        # 5's three; the hats draw only in unit 1, the tricks in unit 5's
        # three slots.
        self.assertEqual(art.sprite_part_tiles([POSES], [HATS], [TRICKS]),
                         {"who": 10, "hat": 2, "trick": 6})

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
        # Each frame marks its pixel in its own shade, so no two frames
        # share a slot: pulse marks unit 0, wave units 0 and 1, noise unit 1.
        self.assertIn("pulse sprite slots: 3, 6 tiles (who 6, hat 6, trick 6)", out.getvalue())
        self.assertIn("wave sprite slots: 6, 12 tiles", out.getvalue())
        self.assertIn("band (lead pulse, harmony pulse, bass wave, drums noise): 30 tiles", out.getvalue())


class Shifts(unittest.TestCase):
    """NAME-shifts.json: whole-pixel offsets of a creature's hats and tricks per pose."""

    def parse(self, text):
        return art.parse_shifts(text, "froggy-shifts.json")

    def test_a_missing_part_or_pose_is_zero(self):
        got = self.parse('{"hats": {"sing": [0, -1]}}')
        self.assertEqual(got["hats"], {"rest": (0, 0), "sing": (0, -1), "change": (0, 0)})
        self.assertEqual(got["tricks"], {"rest": (0, 0), "sing": (0, 0), "change": (0, 0)})

    def test_the_whole_file_is_read(self):
        text = '{"hats": {"rest": [0, 0], "sing": [0, -1], "change": [0, 0]}, "tricks": {"rest": [1, 0], "sing": [-2, 3], "change": [0, 0]}}'
        self.assertEqual(self.parse(text)["tricks"]["sing"], (-2, 3))

    def test_an_unknown_part_is_refused(self):
        with self.assertRaisesRegex(ValueError, "unknown part 'hat'"):
            self.parse('{"hat": {}}')

    def test_an_unknown_pose_is_refused(self):
        with self.assertRaisesRegex(ValueError, "unknown pose 'smile'"):
            self.parse('{"hats": {"smile": [0, 0]}}')

    def test_a_non_integer_is_refused(self):
        for bad in ('[0.5, 0]', '[0, "1"]', '[true, 0]', '[0]', '[0, 0, 0]', '1', '{"x": 0}'):
            with self.assertRaisesRegex(ValueError, "froggy-shifts.json"):
                self.parse('{"hats": {"sing": %s}}' % bad)

    def test_not_json_or_not_an_object_is_refused(self):
        for bad in ("{", "[]", '{"hats": []}'):
            with self.assertRaisesRegex(ValueError, "froggy-shifts.json"):
                self.parse(bad)

    def test_a_shifted_frame_moves_whole_pixels_and_counts_the_ones_it_loses(self):
        grid = dots((0, 0, 1), (5, 5, 2))
        moved, lost = art.shifted(grid, 1, -1)
        self.assertEqual(moved, dots((4, 6, 2)))
        self.assertEqual(lost, 1)
        self.assertEqual(art.shifted(grid, 0, 0), (grid, 0))

    def test_the_store_counts_the_units_the_shifts_make(self):
        zero = art.parse_shifts("{}", "x")
        self.assertEqual(art.store([POSES], [HATS], [TRICKS], [zero]).units, 7)
        # Hats one row down on sing: unit 1 gains a unit for each hat in that pose.
        hats = art.parse_shifts('{"hats": {"sing": [0, 1]}}', "x")
        self.assertEqual(art.store([POSES], [HATS], [TRICKS], [hats]).units, 9)
        # Tricks two columns left in every pose: the trick leaves unit 5 for unit 4.
        tricks = art.parse_shifts('{"tricks": {"rest": [-2, 0], "sing": [-2, 0], "change": [-2, 0]}}', "x")
        self.assertEqual(art.store([POSES], [HATS], [TRICKS], [tricks]).units, 5)

    def test_tricks_fixed_is_sorted_and_defaults_to_none(self):
        self.assertEqual(self.parse("{}")["tricks_fixed"], ())
        self.assertEqual(self.parse('{"tricks_fixed": [2, 0, 2]}')["tricks_fixed"], (0, 2))

    def test_a_bad_tricks_fixed_is_refused(self):
        for bad in ('"x"', '{}', '[-1]', '[0.5]', '[true]', '["0"]'):
            with self.assertRaisesRegex(ValueError, "froggy-shifts.json: tricks_fixed"):
                self.parse('{"tricks_fixed": %s}' % bad)
        with self.assertRaisesRegex(ValueError, "tricks_fixed.*3"):
            art.parse_shifts('{"tricks_fixed": [3]}', "froggy-shifts.json", flair_count=3)
        self.assertEqual(art.parse_shifts('{"tricks_fixed": [2]}', "x", flair_count=3)["tricks_fixed"], (2,))

    def test_a_fixed_list_alone_is_not_a_shift(self):
        self.assertFalse(art.has_shifts(self.parse('{"tricks_fixed": [0]}')))
        self.assertTrue(art.has_shifts(self.parse('{"tricks": {"sing": [0, 1]}}')))

    def test_a_fixed_trick_stays_put_while_the_others_follow(self):
        text = '{"tricks": {"rest": [-2, 0], "sing": [-2, 0], "change": [-2, 0]}, "tricks_fixed": %s}'
        # Both flairs fixed: the shift moves nothing, so the count is the unshifted 7.
        self.assertEqual(art.store([POSES], [HATS], [TRICKS], [self.parse(text % "[0, 1]")]).units, 7)
        # Only the first fixed: it stays in unit 5 (three units), the second moves to unit 4 (one more).
        self.assertEqual(art.store([POSES], [HATS], [TRICKS], [self.parse(text % "[0]")]).units, 8)
        self.assertEqual(art.store([POSES], [HATS], [TRICKS], [self.parse(text % "[]")]).units, 5)

    def test_check_fails_a_fixed_index_past_the_flair(self):
        with tempfile.TemporaryDirectory() as d:
            write_creatures(d)
            for name in art.ROSTER:
                art.write_frames(os.path.join(d, f"{name}-chooser.png"), [[[0] * 16 for _ in range(16)]])
            with open(os.path.join(d, "froggy-shifts.json"), "w") as f:
                f.write('{"tricks_fixed": [5]}')
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(art.cmd_check(d), 1)
        self.assertIn("FAIL froggy-shifts.json: tricks_fixed", out.getvalue())

    def test_check_reads_the_shifts_file_and_counts_with_it(self):
        with tempfile.TemporaryDirectory() as d:
            write_creatures(d)
            for name in art.ROSTER:
                art.write_frames(os.path.join(d, f"{name}-chooser.png"), [[[0] * 16 for _ in range(16)]])
            with open(os.path.join(d, "froggy-shifts.json"), "w") as f:
                f.write('{"hats": {"sing": [0, 1]}}')
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(art.cmd_check(d), 0)
        self.assertIn("froggy: 12 distinct 8 x 16 units", out.getvalue())
        self.assertIn("ok   froggy-shifts.json", out.getvalue())

    def test_check_fails_a_bad_shifts_file_and_one_for_nobody(self):
        with tempfile.TemporaryDirectory() as d:
            write_creatures(d)
            for name in art.ROSTER:
                art.write_frames(os.path.join(d, f"{name}-chooser.png"), [[[0] * 16 for _ in range(16)]])
            with open(os.path.join(d, "froggy-shifts.json"), "w") as f:
                f.write('{"hats": {"sing": [0.5, 1]}}')
            with open(os.path.join(d, "nobody-shifts.json"), "w") as f:
                f.write("{}")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(art.cmd_check(d), 1)
        self.assertIn("FAIL froggy-shifts.json", out.getvalue())
        self.assertIn("FAIL nobody-shifts.json: not a creature in the roster", out.getvalue())

    def test_check_warns_of_a_pixel_shifted_out_of_the_frame(self):
        with tempfile.TemporaryDirectory() as d:
            write_creatures(d)
            for name in art.ROSTER:
                art.write_frames(os.path.join(d, f"{name}-chooser.png"), [[[0] * 16 for _ in range(16)]])
            with open(os.path.join(d, "froggy-shifts.json"), "w") as f:
                f.write('{"hats": {"sing": [0, -1]}}')
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                art.cmd_check(d)
        self.assertIn("WARN froggy: hats frame 0 loses 1 pixel shifted out in sing", out.getvalue())

    def test_assemble_refuses_a_bad_shifts_file(self):
        with tempfile.TemporaryDirectory() as d:
            write_creatures(d)
            with open(os.path.join(d, "froggy-shifts.json"), "w") as f:
                f.write('{"hats": {"smile": [0, 0]}}')
            with self.assertRaisesRegex(ValueError, "unknown pose"):
                with contextlib.redirect_stdout(io.StringIO()):
                    art.cmd_assemble(d, os.path.join(d, "out"))

    def test_assemble_notes_a_creature_whose_shifts_the_sheets_cannot_carry(self):
        with tempfile.TemporaryDirectory() as d:
            write_creatures(d)
            with open(os.path.join(d, "froggy-shifts.json"), "w") as f:
                f.write('{"hats": {"sing": [0, 1]}}')
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                art.cmd_assemble(d, os.path.join(d, "out"))
        self.assertIn("NOTE froggy: shifts are not in the assembled sheets", out.getvalue())


class Drums(unittest.TestCase):
    """drums.png: the six icons the drum editor's lanes show, one 16 x 16 cell
    each in std.sequencer's kit order."""

    def check(self, mutate):
        with tempfile.TemporaryDirectory() as d:
            write_creatures(d)
            for name in art.ROSTER:
                art.write_frames(os.path.join(d, f"{name}-chooser.png"), [[[0] * 16 for _ in range(16)]])
            mutate(d)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = art.cmd_check(d)
            return code, out.getvalue()

    def test_check_passes_the_sheet_and_names_its_tiles(self):
        code, out = self.check(lambda d: None)
        self.assertEqual(code, 0, out)
        self.assertIn("ok   drums.png: 6 drums, 6 distinct tiles", out)

    def test_the_six_cells_are_the_six_names(self):
        self.assertEqual(art.drum_names(ART), art.DRUMS)
        frames = art.drum_frames(ART)
        self.assertEqual(len(frames), 6)
        self.assertTrue(all(len(f) == 16 and all(len(r) == 16 for r in f) for f in frames))

    def test_check_refuses_a_sheet_that_is_not_six_cells(self):
        def short(d):
            art.write_frames(os.path.join(d, art.DRUM_FILE), [ [[0] * 16 for _ in range(16)] ] * 5)
        code, out = self.check(short)
        self.assertEqual(code, 1)
        self.assertIn("FAIL drums.png: 80 x 16 is not a row of 6 x 16 cells", out)

    def test_check_refuses_a_stray_color(self):
        def stray(d):
            width, height = art.DRUM_CELL * len(art.DRUMS), art.DRUM_CELL
            pixels = [art.CLEAR] * width * height
            pixels[3 * width + 3] = (255, 0, 0, 255)
            art.write_png(os.path.join(d, art.DRUM_FILE), width, height, pixels)
        code, out = self.check(stray)
        self.assertEqual(code, 1)
        self.assertIn("colors outside the four shades", out)

    def test_check_refuses_names_out_of_the_kits_order(self):
        code, out = self.check(lambda d: write_drums(d, ["snare", "kick", "closed", "open", "tom", "crash"]))
        self.assertEqual(code, 1)
        self.assertIn("FAIL drums.chars.txt", out)

    def test_check_refuses_a_missing_sheet(self):
        code, out = self.check(lambda d: os.remove(os.path.join(d, art.DRUM_FILE)))
        self.assertEqual(code, 1)
        self.assertIn("FAIL drums.png: the drums' sheet is missing", out)


class Committed(unittest.TestCase):
    def test_the_interpreters_music_app_sheets_are_assembled_from_the_current_art(self):
        self.assertEqual(art.cmd_assemble_check(ART, ASSEMBLED), 0,
                         f"run: python3 -I scripts/creature_art.py assemble {ART} {ASSEMBLED}")

    def test_the_drawn_band_fits_the_128_object_tiles(self):
        # The hardware ceiling: the four band sprites read the 128 tiles at
        # $8000-$87FF that objects have to themselves. The per-family slot
        # counts are the art's business (question 483 records the design
        # target); exceeding the ceiling silently drops sprite tiles.
        self.assertLessEqual(art.band_tiles(ART), 128)


if __name__ == "__main__":
    unittest.main()
