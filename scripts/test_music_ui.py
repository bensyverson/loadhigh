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
    def test_a_bar_is_two_dark_pixel_rows_at_its_height(self):
        tile = ui.band_cell(ui.BG_PLAIN, 0, 1 + 2 * 4)    # q 2: rows 4 and 5, no ending, not dim
        self.assertEqual(rows(tile)[4:6], ["33333333", "33333333"])
        self.assertEqual(rows(tile)[0], "00000000")

    def test_a_notes_last_step_leaves_a_pixel_before_the_next_note(self):
        tile = ui.band_cell(ui.BG_PLAIN, 0, 1 + 2)         # ending
        self.assertEqual(rows(tile)[0], "33333330")

    def test_a_resting_creatures_bar_is_the_middle_shade(self):
        tile = ui.band_cell(ui.BG_PLAIN, 0, 1 + 1)         # dim
        self.assertEqual(rows(tile)[0], "11111111")

    def test_the_playhead_column_is_tinted_and_the_beat_rule_is_a_line(self):
        self.assertEqual(set(ui.band_cell(ui.BG_LIT, 0, 0)[3]), {ui.MID})
        self.assertEqual(rows(ui.band_cell(ui.BG_BEAT, 0, 0))[3], "10000000")

    def test_the_last_tile_row_of_a_creature_has_the_row_rule(self):
        self.assertEqual(rows(ui.band_cell(ui.BG_PLAIN, 1, 0))[7], "11111111")

    def test_a_creature_views_note_has_its_highlight_where_it_starts(self):
        start = rows(ui.creature_cell(ui.CR_PLAIN, 0, 1))
        self.assertEqual(start[0], "33333333")
        self.assertEqual(start[1], "31133333")
        self.assertEqual(rows(ui.creature_cell(ui.CR_PLAIN, 0, 2))[1], "33333333")

    def test_a_cell_nothing_asks_for_has_no_tile_of_its_own(self):
        _, g = ui.build()
        self.assertEqual(g["band"][(1 << 7) + (3 << 5) + 0], 0)
        self.assertEqual(g["band"][(2 << 5) + 0], 0)      # bg 2, the old playhead tint: the bar is a tile of its own now
        bar = 1 + 2 * 4                          # q 2
        resting = lambda bg, ending: g["band"][(bg << 5) + bar + 1 + 2 * ending]       # noqa: E731
        active = lambda bg, ending: g["band"][(bg << 5) + bar + 2 * ending]            # noqa: E731
        self.assertEqual(resting(ui.BG_PLAIN, 0), resting(ui.BG_PLAIN, 1))
        self.assertNotEqual(active(ui.BG_PLAIN, 0), active(ui.BG_PLAIN, 1))

    def test_the_playheads_bar_is_a_dark_top_two_rows_on_the_steps_background(self):
        tile = ui.band_cell(ui.BG_PLAIN, 0, 0)
        bar = ui.barred(tile)
        self.assertEqual(rows(bar)[:2], ["22222222", "22222222"])
        self.assertEqual(rows(bar)[2:], rows(tile)[2:])
        _, g = ui.build()
        self.assertTrue(g["pband"][0])
        self.assertEqual(rows(ui.band_cell(ui.BG_BEAT, 0, 0))[0], "10000000")
        self.assertEqual(g["pband"][64], 0)      # no rule row is barred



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
        self.assertEqual(rows_[5][4:8], "____")      # the last tile row of the first creature: its rule
        self.assertEqual(rows_[5][8], "+")           # and a beat's rule at its fifth step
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
            self.assertLessEqual(len(w), 14)       # the tiles between the portrait and the number
        self.assertLessEqual(len(g["words"][0]), 8)

    def test_a_role_and_its_costume_fit_the_headers_row(self):
        _, g = ui.build()
        for role in g["role"]:
            for costume in g["costume"]:
                self.assertLessEqual(5 + len(role) + len(costume), 18)


class Written(unittest.TestCase):
    def test_the_checked_in_files_are_what_the_script_writes(self):
        self.assertEqual(ui.main(["check", APP]), 0)

    def test_05s_block_is_the_program(self):
        self.assertEqual(sync_music_block.main(["--check"]), 0)


if __name__ == "__main__":
    unittest.main()
