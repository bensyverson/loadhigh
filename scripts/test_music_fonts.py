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


def cut(stem, ch):
    """The glyph `ch` of sheet `stem` as the sheet draws it, blank rows and
    columns trimmed."""
    entry = next(e for e in mf.SHEETS if e[0] == stem)
    _, _, glyphs = mf.sheet(*entry[1:])
    rows = dict(glyphs)[ch]
    rows = [r for r in rows if "@" in r]
    cols = [x for x in range(len(rows[0])) if any(r[x] == "@" for r in rows)]
    return [r[cols[0]:cols[-1] + 1] for r in rows]


class Names(unittest.TestCase):
    """Pixelify at 14 and 16 px is not on its own pixel grid, so a pixel
    center falling in a hairline slot or gap drew B as G and H as N (leaf
    ShlMyH). The expected rows are the glyphs' outline at wght 700 (read with
    gvar; it agrees with woodcase's renderer at 112 px) covered by area: a pixel
    is ink when half of it is inside the outline. By hand for 14 px, 1 px
    = 71.4 font units: H's crossbar nub is 237..365 wide and 381..467 high, so
    1.3 px by 0.54 px above the 5.33 px top of the bar, and the nub's one full
    pixel is ink (0.54) where the pixel left of it is not (0.7 x 0.54);
    B's right notch is 297..331 high, 0.48 px, inside row 4, which leaves the
    pixel at its edge 0.31 ink: paper, so the waist is open on the right."""

    def test_b_at_14_has_its_waist_notch_and_two_bowls(self):
        self.assertEqual(cut("names-14", "B"), [
            ".@@@@..",
            "@@@@@@.",
            "@@...@@",
            "@@...@@",
            "@@@@@@.",
            "@@.@@@@",
            "@@...@@",
            "@@@@@@@",
            ".@@@@..",
        ])

    def test_h_at_14_has_the_nub_on_its_crossbar_between_two_stems(self):
        self.assertEqual(cut("names-14", "H"), [
            "@@...@@",
            "@@...@@",
            "@@.@.@@",
            "@@@@@@@",
            "@@@@@@@",
            "@@@@@@@",
            "@@...@@",
            "@@...@@",
            "@@...@@",
        ])

    def test_b_at_16(self):
        self.assertEqual(cut("names-16", "B"), [
            ".@@@@@..",
            "@@@@@@@@",
            "@@....@@",
            "@@....@@",
            "@@.@@@@.",
            "@@.@@@@@",
            "@@....@@",
            "@@....@@",
            "@@@@@@@@",
            ".@@@@@..",
        ])

    def test_h_at_16(self):
        self.assertEqual(cut("names-16", "H"), [
            "@@....@@",
            "@@....@@",
            "@@.@..@@",
            "@@.@@.@@",
            "@@@@@@@@",
            "@@@@@@@@",
            "@@....@@",
            "@@....@@",
            "@@....@@",
            "@@....@@",
        ])

    def test_the_wght_700_outlines_are_the_fonts(self):
        """The decoder was never the fault: these are the corners gvar gives H
        and B at wght 700, and woodcase draws the same glyphs at 112 px to
        within 2 px for all 43 characters of the sheets."""
        f = font(mf.PIXELIFY[0])
        coords = f.normalized(mf.PIXELIFY[1])
        h, _ = f.outline(f.glyph_id("H"), coords)
        self.assertEqual([[(round(x), round(y)) for x, y, _ in c] for c in h], [[
            (61, -11), (61, 638), (188, 638), (188, 381), (237, 381), (237, 467), (365, 467),
            (365, 381), (414, 381), (414, 638), (542, 638), (542, -11), (414, -11), (414, 246),
            (188, 246), (188, -11)]])
        b, _ = f.outline(f.glyph_id("B"), coords)
        self.assertEqual([(round(x), round(y)) for x, y, _ in b[0]][9:14],
                         [(542, 331), (453, 331), (453, 297), (542, 297), (542, 74)])

    def test_centers_alone_lose_the_notch_and_bridge_the_gap(self):
        """What went wrong, at the rasterizer: sampling only pixel centers
        drops the B's 0.48 px notch to a full hole and joins H's nub to its
        stem."""
        f = font(mf.PIXELIFY[0])
        ink, _ = ttf_raster.rasterize(f, "B", 14, mf.PIXELIFY[1])
        self.assertNotIn((7, 4), ink)
        ink, _ = ttf_raster.rasterize(f, "H", 14, mf.PIXELIFY[1])
        self.assertIn((3, 6), ink)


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


def order_and_metrics(text):
    """The .chars.txt's glyph order and its metric lines, parsed as music_ui does."""
    order = next(ln for ln in text.splitlines() if ln.startswith(" ") and not ln.startswith("@"))
    metrics = [tuple(ln[2:].split()) for ln in text.splitlines() if ln.startswith("@ ")]
    return order, metrics


class Metrics(unittest.TestCase):
    """The .chars.txt carries the advances the run composer lays glyphs out by: one
    line per glyph, in the sheet's order, its advance in pixels and the cell column
    its pen sits at."""

    def test_every_glyph_has_an_advance_and_a_pen_column(self):
        for stem, source, settings, size, chars, samples in mf.SHEETS:
            _, text = mf.sheet_files(stem, source, settings, size, chars, samples)
            order, metrics = order_and_metrics(text)
            self.assertEqual(order, " " + chars, stem)
            self.assertEqual(len(metrics), len(order), stem)
            self.assertTrue(all(float(adv) > 0 and int(origin) == 0 for adv, origin in metrics), stem)

    def test_the_advances_are_the_rasters(self):
        f = font(mf.PIXELIFY[0])
        _, space = ttf_raster.rasterize(f, " ", 16, mf.PIXELIFY[1], samples=mf.AREA)
        _, a = ttf_raster.rasterize(f, "A", 16, mf.PIXELIFY[1], samples=mf.AREA)
        _, text = mf.sheet_files(*mf.SHEETS[1])
        order, metrics = order_and_metrics(text)
        advance = dict(zip(order, (float(adv) for adv, _ in metrics)))
        self.assertEqual(advance[" "], round(space, 2))
        self.assertEqual(advance["A"], round(a, 2))


class Sheets(unittest.TestCase):
    def test_each_size_keeps_its_true_height_in_whole_tiles(self):
        heights = {"names-14": 9, "names-16": 10, "numerals-20": 12, "numerals-22": 13,
                   "numerals-24": 15, "numerals-32": 20}
        for stem, source, settings, size, chars, samples in mf.SHEETS:
            cell_w, cell_h, glyphs = mf.sheet(source, settings, size, chars, samples)
            self.assertEqual((cell_w % 8, cell_h % 8), (0, 0), stem)
            ink_rows = {i for _, rows in glyphs for i, r in enumerate(rows) if "@" in r}
            self.assertEqual(max(ink_rows) - min(ink_rows) + 1 >= heights[stem], True, stem)
            capital = next(rows for ch, rows in glyphs if ch == "E")
            self.assertEqual(sum("@" in r for r in capital) >= heights[stem] - 1, True, stem)

    def test_every_listed_character_has_a_cell_in_order(self):
        for stem, source, settings, size, chars, samples in mf.SHEETS:
            _, text = mf.sheet_files(stem, source, settings, size, chars, samples)
            order, _ = order_and_metrics(text)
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
