"""music_screens.py: each screen's tileset fits the scene, has no duplicate tile, starts blank and
draws what the mockup does, the chooser holds the real creatures' pictures, and the files checked in
beside the app (crates/ldh-interp/tests/it/music_app/{pick,flair,opts}.ldh and art/*.pixels) are
what the script writes."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import music_screens as sc  # noqa: E402
import music_ui as ui  # noqa: E402

APP = os.path.join(ui.ROOT, "crates", "ldh-interp", "tests", "it", "music_app")


class Budget(unittest.TestCase):
    def test_each_tileset_fits_a_scene(self):
        for make in sc.SCREENS:
            s = make()
            self.assertLessEqual(len(s.t.pixels), sc.BUDGET, s.name)

    def test_no_two_tiles_are_the_same_pixels(self):
        for make in sc.SCREENS:
            s = make()
            self.assertEqual(len(set(s.t.pixels)), len(s.t.pixels), s.name)

    def test_the_first_tile_is_blank(self):
        for make in sc.SCREENS:
            self.assertEqual(set(make().t.pixels[0]), {ui.LIGHT})

    def test_the_four_tilesets_total_more_than_a_scene_so_they_are_scoped(self):
        total = sum(len(make().t.pixels) for make in sc.SCREENS) + len(ui.build()[0].pixels)
        self.assertGreater(total, 255)


class Chooser(unittest.TestCase):
    def test_the_fifteen_creatures_pictures_are_sixty_tiles_four_each(self):
        s = sc.chooser()
        cand = [t for name, values, _ in s.tables if name == "P_CAND" for t in values]
        self.assertEqual(len(cand), 60)
        picked = {n.split(" ")[1] for n in s.t.notes if n.startswith("candidate")}
        self.assertEqual(picked, set(sc.CAST))

    def test_the_map_has_a_divider_and_a_rule_in_each_row(self):
        s = sc.chooser()
        for r in range(4):
            self.assertEqual(s.grid[2 + 4 * r + 3][4], s.divrule)
            self.assertEqual(s.grid[2 + 4 * r + 3][10], s.rule)


class Tabs(unittest.TestCase):
    def test_the_selected_tab_is_inverse_and_the_other_plain(self):
        for make, selected in ((sc.chooser, 1), (sc.options, 0)):
            s = make()
            self.assertEqual(s.grid[0][0], 0 if selected == 0 else s.bar, s.name)
            self.assertEqual(s.grid[0][10], 0 if selected == 1 else s.bar, s.name)
            self.assertEqual(s.grid[1][0], s.grid[0][0], s.name)
            self.assertEqual(s.grid[1][10], s.grid[0][10], s.name)

    def test_each_tab_draws_its_word_in_its_half(self):
        c = sc.chooser()
        song = next(v for n, v, _ in c.tables if n == "P_TAB_SONG")
        band = next(v for n, v, _ in c.tables if n == "P_TAB_BAND_SEL")
        self.assertIn(c.grid[0][2], song)
        self.assertIn(c.grid[0][12], band)
        self.assertNotEqual(song[0], band[0])

    def test_a_tab_word_is_a_run_cut_into_columns(self):
        s = sc.chooser()
        for word, x0 in (("SONG", 20), ("BAND", 100)):
            ids = next(v for n, v, _ in s.tables if n == "P_TAB_" + word)
            run = ui.Face("names-14", 16).compose(word, x=x0, first_col=x0 // 8)
            self.assertEqual(len(ids), 2 * len(run), word)
            self.assertEqual(len(ids), 10, word)      # five columns, top then bottom

    def test_the_back_bar_is_a_run_cut_into_columns(self):
        s = sc.flair()
        ids = next(v for n, v, _ in s.tables if n == "F_BACK")
        self.assertEqual(len(ids), 10)                # BACK is five columns at 14 px

    def test_the_two_words_have_plain_and_inverse_tiles(self):
        for make, tag in ((sc.chooser, "P_"), (sc.options, "O_")):
            s = make()
            names = [n for n, _, _ in s.tables]
            for word in ("SONG", "BAND"):
                plain = next(v for n, v, _ in s.tables if n == tag + "TAB_" + word)
                inverse = next(v for n, v, _ in s.tables if n == tag + "TAB_" + word + "_SEL")
                self.assertEqual(len(plain), len(inverse))
                self.assertTrue(all(a != b for a, b in zip(plain, inverse)))
            self.assertIn(tag + "TAB_SONG", names)


class Flair(unittest.TestCase):
    def test_a_hat_icon_is_wider_at_the_crown_for_a_wider_duty(self):
        def crown(kind):
            g = sc.hat_icon(kind)
            return sum(1 for x in range(16) if g[6][x] == ui.BLACK)
        self.assertEqual([crown(k) for k in ("EIGHTH", "QUARTER", "HALF")], [2, 4, 8])

    def test_every_hat_and_trick_has_an_icon_of_its_own(self):
        icons = [tuple(map(tuple, sc.hat_icon(k))) for k in sc.HATS]
        icons += [tuple(map(tuple, sc.trick_icon(k))) for k in sc.TRICKS]
        self.assertEqual(len(set(icons)), len(icons))

    def test_there_is_no_who_row_and_the_back_bar_is_drawn(self):
        s = sc.flair()
        self.assertNotIn("F_NAME", [n for n, _, _ in s.tables])
        back = next(v for n, v, _ in s.tables if n == "F_BACK")
        focused = next(v for n, v, _ in s.tables if n == "F_BACK_SEL")
        self.assertEqual(len(back), len(focused))
        self.assertIn(s.grid[0][1], back)
        self.assertNotEqual(back[0], focused[0])
        self.assertEqual(s.grid[0][18], s.bar)     # the pattern number's tens cell is clear


class Options(unittest.TestCase):
    def test_a_sharp_keys_picker_cell_is_the_sharp_sign_alone(self):
        s = sc.options()
        cells = next(v for n, v, _ in s.tables if n == "O_KEYCELL")
        self.assertEqual(len(cells), 24)
        self.assertEqual(cells[1], cells[3])      # C# and D# are the same sign
        self.assertNotEqual(cells[0], cells[12])  # the selected one is inverted

    def test_the_eleven_scales_are_named_in_full_and_in_the_enums_order(self):
        s = sc.options()
        # The row has ten tiles between SCALE and its right edge: the longest, HARMONIC MINOR,
        # is eight at the left edge, so no name is abbreviated.
        lengths = next(v for n, v, _ in s.tables if n == "O_SCALENAME_LEN")
        self.assertEqual(len(lengths), 11)
        self.assertEqual(max(lengths), 8)
        names = next(v for n, v, _ in s.tables if n == "O_SCALENAME")
        at = next(v for n, v, _ in s.tables if n == "O_SCALENAME_AT")
        self.assertEqual(len(names), sum(lengths))
        self.assertEqual(at, [sum(lengths[:i]) for i in range(11)])

    def test_a_hero_is_two_tiles_of_the_20_px_face_a_glyph(self):
        s = sc.options()
        hero = next(v for n, v, _ in s.tables if n == "O_HERO")
        self.assertEqual(len(hero), 34)           # ten digits and seven letters, two tiles each
        glyphs = [hero[2 * g:2 * g + 2] for g in range(17)]
        self.assertEqual(len(set(map(tuple, glyphs))), 17)
        self.assertTrue(all(0 not in g for g in glyphs), "no glyph is a blank")
        key = next(v for n, v, _ in s.tables if n == "O_KEYHERO")
        self.assertEqual(key, [10 + "ABCDEFG".index(k[0]) for k in sc.KEYS])

    def test_a_sharp_keys_name_is_its_letter_and_the_sharps_picker_cell(self):
        s = sc.options()
        nat = next(v for n, v, _ in s.tables if n == "O_KEYNAT")
        sharp = next(v for n, v, _ in s.tables if n == "O_KEYSHARP")
        cells = next(v for n, v, _ in s.tables if n == "O_KEYCELL")
        self.assertEqual(nat, [0, 0, 2, 2, 4, 5, 5, 7, 7, 9, 9, 11])
        self.assertEqual(sharp, [0, 1, 0, 1, 0, 0, 1, 0, 1, 0, 1, 0])
        self.assertEqual(cells[1], cells[8])      # one sharp sign serves them all


class Files(unittest.TestCase):
    def test_what_is_checked_in_is_what_the_script_writes(self):
        for path, text in sc.files(APP).items():
            with open(path) as f:
                self.assertEqual(f.read(), text, path)


if __name__ == "__main__":
    unittest.main()
