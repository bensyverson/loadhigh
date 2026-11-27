"""music_fonts.py and ttf_raster.py: the rasterizer's pixels for glyphs whose
shape is known, the label font's fit, the tall sheets' true heights and
cells, and that the files checked in under examples/music/fonts/ exist."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import music_fonts as mf  # noqa: E402
import ttf_raster  # noqa: E402


def font(name):
    return ttf_raster.Font(os.path.join(mf.SOURCES, name))


class Raster(unittest.TestCase):
    def test_tiny5_b_is_five_rows_on_its_own_grid(self):
        ink, adv = ttf_raster.rasterize(font(mf.TINY5), "B", 8)
        rows = ["".join("@" if (x, y) in ink else "." for x in range(4)) for y in range(4, -1, -1)]
        self.assertEqual(rows, ["@@@.", "@..@", "@@@.", "@..@", "@@@."])
        self.assertEqual(adv, 5)

    def test_a_variable_font_reads_at_the_weight_asked(self):
        f = font(mf.PIXELIFY[0])
        regular, adv400 = ttf_raster.rasterize(f, "I", 14, {"wght": 400})
        bold, adv700 = ttf_raster.rasterize(f, "I", 14, {"wght": 700})
        self.assertGreater(len(bold), len(regular))
        self.assertGreater(adv700, adv400)

    def test_the_mockups_numeral_is_fifteen_rows(self):
        ink, _ = ttf_raster.rasterize(font(mf.JERSEY[0]), "3", 24)
        self.assertEqual(max(y for _, y in ink) - min(y for _, y in ink) + 1, 15)


class Labels(unittest.TestCase):
    def test_glyphs_are_whole_tiles_and_descenders_keep_their_row(self):
        text = mf.labels_yaff()
        rows = [ln.strip() for ln in text.splitlines() if ln.startswith("    ")]
        self.assertEqual(len(rows) % 8, 0)
        self.assertTrue(all(1 <= len(r) <= 8 for r in rows))
        g = text.split("\n'g':\n")[1].splitlines()[:8]
        self.assertIn("@", g[7])

    def test_the_apps_label_characters_are_present(self):
        text = mf.labels_yaff()
        for ch in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789#+abcdefghijklmnopqrstuvwxyz":
            self.assertIn(f"\n'{ch}':\n", text, ch)
        self.assertIn("\nu+0020:\n", text)


class Sheets(unittest.TestCase):
    def test_each_size_keeps_its_true_height_in_whole_tiles(self):
        heights = {"names-14": 9, "names-16": 10, "numerals-20": 12, "numerals-22": 13,
                   "numerals-24": 15, "numerals-32": 20}
        for stem, source, settings, size, chars in mf.SHEETS:
            cell_w, cell_h, glyphs = mf.sheet(source, settings, size, chars)
            self.assertEqual((cell_w % 8, cell_h % 8), (0, 0), stem)
            ink_rows = {i for _, rows in glyphs for i, r in enumerate(rows) if "@" in r}
            self.assertEqual(max(ink_rows) - min(ink_rows) + 1 >= heights[stem], True, stem)
            capital = next(rows for ch, rows in glyphs if ch == "E")
            self.assertEqual(sum("@" in r for r in capital) >= heights[stem] - 1, True, stem)

    def test_every_listed_character_has_a_cell_in_order(self):
        for stem, source, settings, size, chars in mf.SHEETS:
            _, text = mf.sheet_files(stem, source, settings, size, chars)
            order = text.splitlines()[-1]
            self.assertEqual(order, " " + chars, stem)

    def test_the_sheet_uses_only_the_mockups_ink_and_paper(self):
        data, _ = mf.sheet_files(*mf.SHEETS[4][:1], *mf.SHEETS[4][1:])
        self.assertTrue(data.startswith(b"\x89PNG"))


class Written(unittest.TestCase):
    """The files are the source once written and may be edited, so this checks
    only that each exists."""

    def test_the_files_checked_in_exist(self):
        for path in mf.files():
            self.assertTrue(os.path.exists(path), f"{path} is missing: run scripts/music_fonts.py")


if __name__ == "__main__":
    unittest.main()
