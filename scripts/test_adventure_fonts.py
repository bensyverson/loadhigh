"""adventure_fonts.py: the request it sends gbcli's BDF import, the 8 px
Latin it keys from Misaki's full-width forms, the hand-drawn menu cursor,
and that the fonts checked in under examples/adventure/ hold exactly the
characters their lists name."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import adventure_fonts as af  # noqa: E402

FONTS = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                     "examples", "adventure", "assets", "fonts")


def glyph(label, rows):
    return label + ":\n" + "".join("    " + r + "\n" for r in rows)


A_ROWS = ["@@@@@@@.", "@.....@.", "@.....@.", "@@@@@@@.",
          "@.....@.", "@.....@.", "@.....@.", "........"]
Q_ROWS = [".@@@@@..", "@.....@.", ".....@..", "....@...",
          "....@...", "........", "....@...", "........"]
BLANK = ["........"] * 8
KA_ROWS = ["..@.....", "@@@@@@..", "..@..@..", "..@..@..",
           ".@...@..", ".@...@..", "@...@@..", "........"]

IMPORTED = ("name: test\n\n" + glyph("u+3000", BLANK) + "\n"
            + glyph("'か'", KA_ROWS) + "\n" + glyph("'？'", Q_ROWS) + "\n"
            + glyph("'Ａ'", A_ROWS))


class ImportRequest(unittest.TestCase):
    def test_ascii_is_asked_for_as_its_full_width_form(self):
        self.assertEqual(af.import_request("A?"), "Ａ？")

    def test_the_space_is_asked_for_as_the_ideographic_space(self):
        self.assertEqual(af.import_request(" "), "　")

    def test_kana_and_kanji_are_asked_for_as_they_are(self):
        self.assertEqual(af.import_request("か門"), "か門")

    def test_the_cursor_is_not_asked_for_since_misaki_has_none(self):
        self.assertEqual(af.import_request("▶か"), "か")

    def test_a_character_and_its_full_width_form_are_asked_for_once(self):
        self.assertEqual(sorted(af.import_request("?？")), ["？"])


class Halfwidth(unittest.TestCase):
    def test_a_full_width_form_is_keyed_as_its_ascii(self):
        out = af.halfwidth(IMPORTED, "A か")
        self.assertIn(glyph("'A'", A_ROWS), out)
        self.assertNotIn("'Ａ':", out)

    def test_the_ideographic_space_is_keyed_as_the_space(self):
        out = af.halfwidth(IMPORTED, "A か")
        self.assertIn(glyph("u+0020", BLANK), out)
        self.assertNotIn("u+3000:", out)

    def test_a_full_width_form_the_game_also_draws_is_kept_beside_its_twin(self):
        out = af.halfwidth(IMPORTED, "?？か")
        self.assertIn(glyph("'?'", Q_ROWS), out)
        self.assertIn(glyph("'？'", Q_ROWS), out)

    def test_other_glyphs_are_kept_as_imported(self):
        out = af.halfwidth(IMPORTED, "か")
        self.assertIn(glyph("'か'", KA_ROWS), out)
        self.assertTrue(out.startswith("name: test\n"))

    def test_the_cursor_is_drawn_when_the_list_names_it(self):
        out = af.halfwidth(IMPORTED, "か▶")
        self.assertIn(glyph("'▶'", af.CURSOR), out)
        self.assertNotIn("▶", af.halfwidth(IMPORTED, "か"))

    def test_the_cursor_is_8_px_wide_and_8_tall(self):
        self.assertEqual([len(r) for r in af.CURSOR], [8] * 8)

    def test_the_apostrophe_takes_a_code_point_key(self):
        imported = "name: t\n\n" + glyph("'＇'", A_ROWS)
        self.assertIn(glyph("u+0027", A_ROWS), af.halfwidth(imported, "'"))


class CheckedIn(unittest.TestCase):
    """The committed fonts hold the characters their lists name, no more."""

    def text(self, name):
        with open(os.path.join(FONTS, name), encoding="utf-8") as f:
            return f.read()

    def keys(self, name):
        return set(af.keys(self.text(name)))

    def chars(self, name):
        return set(af.read_chars(os.path.join(FONTS, name)))

    def test_misaki_holds_its_list(self):
        self.assertEqual(self.keys("misaki.yaff"), self.chars("misaki.chars.txt"))

    def test_pixel_holds_its_list(self):
        self.assertEqual(self.keys("pixel.yaff"), self.chars("pixel.chars.txt"))

    def test_every_pixel_glyph_is_8_px_wide(self):
        text = self.text("pixel.yaff")
        widths = {len(r) for _, rows in af.glyphs(text) for r in rows}
        self.assertEqual(widths, {8})


if __name__ == "__main__":
    unittest.main()
