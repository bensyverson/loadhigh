"""music_ui.py and sync_music_block.py: the music app's background tiles fit their budget, a cell's
pixels are the mockup's rules, the starting map is the band view with no notes, and the files
checked in beside the app (crates/ldh-interp/tests/it/music_app/ui.ldh and art/ui.pixels) and
05's block are what the scripts write."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import music_ui as ui  # noqa: E402
import sync_music_block  # noqa: E402

APP = os.path.join(ui.ROOT, "crates", "ldh-interp", "tests", "it", "music_app")


def rows(tile):
    return ["".join(str(v) for v in row) for row in tile]


def tile_of(t, i):
    """The pixels of tile i as eight rows of shades."""
    return [list(t.pixels[i][y * 8:(y + 1) * 8]) for y in range(8)]


class Budget(unittest.TestCase):
    def test_the_tiles_fit_the_scene_with_the_programs_glyphs(self):
        tiles, _ = ui.build()
        self.assertLessEqual(len(tiles.pixels), ui.TILE_BUDGET)

    def test_no_two_tiles_are_the_same_pixels(self):
        tiles, _ = ui.build()
        self.assertEqual(len(set(tiles.pixels)), len(tiles.pixels))

    def test_the_first_tile_is_blank(self):
        tiles, _ = ui.build()
        self.assertEqual(set(tiles.pixels[0]), {ui.LIGHT})


class Cells(unittest.TestCase):
    def test_a_band_note_is_a_four_pixel_pill_across_the_step(self):
        tile = ui.band_cell(ui.BG_PLAIN, 1)                # q 0, body, black
        self.assertEqual(rows(tile)[0:4], ["33333333"] * 4)
        self.assertEqual(rows(tile)[4:], ["00000000"] * 4)

    def test_a_pills_left_end_is_rounded_with_one_highlight(self):
        tile = rows(ui.band_cell(ui.BG_PLAIN, 1 + 4))      # start
        self.assertEqual(tile[0], "03333333")
        self.assertEqual(tile[1], "31133333")
        self.assertEqual(tile[3], "03333333")

    def test_a_pills_right_end_is_rounded(self):
        tile = rows(ui.band_cell(ui.BG_PLAIN, 1 + 8))      # end
        self.assertEqual(tile[0], "33333330")
        self.assertEqual(tile[1], "33333333")
        self.assertEqual(tile[3], "33333330")

    def test_a_one_step_note_is_rounded_at_both_ends(self):
        tile = rows(ui.band_cell(ui.BG_PLAIN, 1 + 12))     # single
        self.assertEqual(tile[0], "03333330")
        self.assertEqual(tile[1], "31133333")

    def test_a_resting_creatures_note_is_dim(self):
        self.assertEqual(rows(ui.band_cell(ui.BG_PLAIN, 1 + 2))[0], "11111111")
        self.assertEqual(rows(ui.band_cell(ui.BG_PLAIN, 1 + 4 + 2))[1], "10011111")

    def test_the_beat_is_a_line_and_no_row_rule_remains(self):
        self.assertEqual(rows(ui.band_cell(ui.BG_BEAT, 0))[3], "10000000")
        self.assertEqual(rows(ui.band_cell(ui.BG_PLAIN, 0)), ["00000000"] * 8)
        self.assertEqual(rows(ui.band_cell(ui.BG_PLAIN, 2))[7], "33333333")   # a pill on the row's last line

    def test_a_creature_views_note_is_a_six_pixel_pill(self):
        body = rows(ui.creature_cell(ui.CR_PLAIN, 0, 2))
        self.assertEqual(body[1:7], ["33333333"] * 6)
        self.assertEqual(body[0], "00000000")
        self.assertEqual(body[7], "00000000")
        start = rows(ui.creature_cell(ui.CR_PLAIN, 0, 1))
        self.assertEqual(start[1], "03333333")
        self.assertEqual(start[2], "31133333")
        self.assertEqual(start[6], "03333333")
        end = rows(ui.creature_cell(ui.CR_PLAIN, 0, 3))
        self.assertEqual(end[1], "33333330")
        self.assertEqual(end[6], "33333330")
        single = rows(ui.creature_cell(ui.CR_PLAIN, 0, 4))
        self.assertEqual(single[1], "03333330")
        self.assertEqual(single[2], "31133333")
        self.assertEqual(single[6], "03333330")

    def test_a_beat_runs_through_a_creature_views_note(self):
        for part in (0, 1, 2, 3, 4):
            tile = rows(ui.creature_cell(ui.CR_PLAIN, 1, part))
            self.assertEqual([r[0] for r in tile], ["2"] * 8, part)

    def test_a_creature_views_note_row_has_no_rule(self):
        self.assertEqual(rows(ui.creature_cell(ui.CR_PLAIN, 0, 0))[7], "00000000")
        self.assertEqual(rows(ui.creature_cell(ui.CR_TONIC, 1, 0))[3], "21111111")

    def test_a_note_labels_letter_leaves_a_pixel_before_the_next(self):
        t, g = ui.build()
        for i in range(1, 8):                              # style plain, A to G
            tile = rows(tile_of(t, g["label"][0][i]))
            self.assertNotIn(str(ui.LIGHT), [r[7] for r in tile], i)

    def test_the_base_octave_is_light_on_the_dark_header(self):
        t, g = ui.build()
        self.assertEqual(len(g["oct"]), 2)
        self.assertEqual(len(g["octave"]), 7)
        for i in g["oct"] + g["octave"]:
            shades = set(v for row in tile_of(t, i) for v in row)
            self.assertEqual(shades, {ui.LIGHT, ui.BLACK})

    def test_the_portrait_is_paper(self):
        t, g = ui.build()
        self.assertEqual({v for row in tile_of(t, g["ground"]) for v in row}, {ui.LIGHT})

    def test_a_cell_nothing_asks_for_has_no_tile_of_its_own(self):
        _, g = ui.build()
        self.assertEqual(len(g["band"]), 64)               # two backgrounds, no rule
        self.assertNotEqual(g["band"][1], g["band"][1 + 4])   # body and start differ
        for i in range(4):
            self.assertEqual(g["band"][28 + i], g["voice"][i])

    def test_the_playheads_bar_is_a_dark_top_two_rows_on_the_steps_background(self):
        tile = ui.band_cell(ui.BG_PLAIN, 0)
        bar = ui.barred(tile)
        self.assertEqual(rows(bar)[:2], ["22222222", "22222222"])
        self.assertEqual(rows(bar)[2:], rows(tile)[2:])
        _, g = ui.build()
        self.assertTrue(g["pband"][0])
        self.assertEqual(len(g["pband"]), 64)

    def test_the_drums_playhead_bar_is_at_the_foot_of_its_strip(self):
        t, g = ui.build()
        tile = rows(tile_of(t, g["bar_bottom"]))
        self.assertEqual(tile[:6], ["00000000"] * 6)
        self.assertEqual(tile[6:], ["22222222"] * 2)



class Drums(unittest.TestCase):
    """The drum editor's tiles: six 16 x 16 icons from examples/music/art/drums.png, four tiles
    each, and the creature cells' beat bars for the lanes."""

    def test_the_six_icons_are_the_sheets_six_cells(self):
        t, g = ui.build()
        self.assertEqual(len(g["drum"]), 24)
        self.assertEqual(len(set(g["drum"])), 24)
        frames = ui.creature_art.drum_frames(ui.ART)
        for i, frame in enumerate(frames):
            for j, tile in enumerate(ui.frame_tiles(frame)):
                self.assertEqual(tile_of(t, g["drum"][i * 4 + j]), tile,
                                 f"{ui.creature_art.DRUMS[i]} tile {j}")

    def test_the_lane_bars_are_the_creature_cells_beat(self):
        t, g = ui.build()
        self.assertNotIn("rule", g)
        tile = rows(tile_of(t, g["creature"][8]))   # a beat, no part
        self.assertEqual([r[0] for r in tile], ["2"] * 8)
        self.assertTrue(all(set(r[1:]) == {"0"} for r in tile))

    def test_a_drum_hit_is_a_one_step_pill_so_the_band_has_no_hit_cell_of_its_own(self):
        _, g = ui.build()
        self.assertEqual(g["band"][17], 0)
        self.assertEqual(g["band"][18], 0)
        self.assertEqual(g["band"][32 + 17], 0)
        self.assertEqual(g["band"][32 + 18], 0)

    def test_ui_ldh_names_the_icons(self):
        text = ui.files(APP)[os.path.join(APP, "ui.ldh")]
        self.assertIn("let DRUM: u8[24] = [", text)
        self.assertNotIn("let RULE", text)


class Map(unittest.TestCase):
    def test_the_starting_map_is_eighteen_rows_of_twenty_cells(self):
        _, g = ui.build()
        legend, rows_ = ui.starting_map(g)
        self.assertEqual([len(r) for r in rows_], [20] * 18)
        self.assertTrue(all(c in legend for r in rows_ for c in r))

    def test_the_banner_is_the_bar_and_each_creature_row_is_four_tile_rows_with_its_voice(self):
        _, g = ui.build()
        legend, rows_ = ui.starting_map(g)
        self.assertEqual(rows_[0], "#" * 20)
        self.assertEqual([r[4] for r in (rows_[2], rows_[6], rows_[10], rows_[14])], list("pqwn"))
        self.assertEqual(rows_[5][4:8], "    ")      # the last tile row of the first creature: no rule
        self.assertEqual(rows_[5][8], "|")           # a beat's mark
        self.assertNotIn("_", legend)
        self.assertNotIn("+", legend)
        self.assertEqual(legend["#"], g["bar"])

    def test_the_voices_are_in_the_band_table_for_the_rolls_first_cell(self):
        _, g = ui.build()
        for i in range(4):
            self.assertEqual(g["band"][28 + i], g["voice"][i])


class Words(unittest.TestCase):
    def test_every_creature_name_and_the_song_fit_their_columns(self):
        _, g = ui.build()
        self.assertEqual(len(g["words"]), 1 + len(ui.CREATURE_NAMES))
        for w in g["words"][1:]:
            self.assertLessEqual(len(w), 13)       # the tiles between the margin and the number at 18
        self.assertLessEqual(len(g["words"][0]), 8)

    def test_a_role_and_its_costume_fit_the_headers_row(self):
        _, g = ui.build()
        for role in g["role"]:
            for costume in g["costume"]:
                self.assertLessEqual(6 + len(role) + len(costume), 18)   # one tile's margin, the voice, the role


class Written(unittest.TestCase):
    def test_the_checked_in_files_are_what_the_script_writes(self):
        self.assertEqual(ui.main(["check", APP]), 0)

    def test_05s_block_is_the_program(self):
        self.assertEqual(sync_music_block.main(["--check"]), 0)


if __name__ == "__main__":
    unittest.main()
