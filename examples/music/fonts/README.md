# The music app's fonts

Three faces from the mockup (`project/mockups/music-app.umbra`), rasterized at the sizes the mockup draws them, by `scripts/music_fonts.py` (with `scripts/ttf_raster.py`; `python3 -I -B scripts/music_fonts.py`). A gbcli font is at most 8 px tall, so only the face that fits is a font:

| face | source, license | size, height | form |
|---|---|---|---|
| labels | Tiny5 (Stefan Schmidt), SIL OFL 1.1 | 8 px, 5 rows of capitals, 6 with a descender | `labels.yaff`, a **variable** font: its glyphs are 2 to 6 px wide, and the mockup's labels are proportional, so a fixed 8 px pitch would nearly double their width |
| names, titles | Pixelify Sans Bold (wght 700), SIL OFL 1.1 | 14 px: 9 rows; 16 px: 10 rows | tile-art sheets `names-14.png`, `names-16.png` |
| numerals | Jersey 25 (Soft Type Project), SIL OFL 1.1 | 20 px: 12 rows; 22: 13; 24: 15; 32: 20 | tile-art sheets `numerals-20.png`, `-22`, `-24`, `-32` |

The three are all on Google Fonts as OFL (their METADATA.pb says `license: "OFL"`; the TTFs are in `project/mockups/music-app.umbra/fonts/`). The OFL's text and the copyright lines (Tiny5: The Tiny5 Project Authors, github.com/Gissio/font_tiny5; Pixelify Sans: The Pixelify Sans Project Authors, github.com/eifetx/Pixelify-Sans; Jersey 25: The Soft Type Project Authors, github.com/scfried/soft-type-jersey) should travel with the glyphs; the OFL text file is not in this repo yet.

## Tile-art sheets

Pixelify at 9 and 10 rows and Jersey at 12 to 20 rows are taller than a `.yaff` holds, and nothing is scaled to fit. Each sheet is one row of equal cells, each a whole number of 8 px tiles (names-14 and 16: 16 x 16; numerals-20, 22 and 24: 16 x 16; numerals-32: 24 x 24). Each glyph sits at its own pen position, with the baseline on the same row in every cell, in the mockup's four shades (`#E0F8D0` paper, `#88C070`, `#346856`, `#081820` ink); the glyphs use only paper and ink. Edit them in any pixel editor.

A pixel of a names sheet is ink when half its area is inside the outline, not when its center is: Pixelify Bold's notches and gaps are 0.5 to 2 px at 14 and 16 px, off the font's own pixel grid, and centers alone drew B as G and H as N. That is faithful, not always legible: at 14 px B and G differ by two pixels and C and O by one, as the font's own hairline slits do (34 units, 0.5 px, at wght 700). The numerals sample the center, which reads right for Jersey.

The glyph order is the second line of `NAME.chars.txt`: the first cell is the space, then each character in turn, so cell *n* is the *n*th character. The sets are capitals, digits and `+ - . # ! ? '` for the names, and `0-9 A-G + - #` for the numerals (the key letters): a superset of every string the mockup draws, in capitals as the mockup sets them. Both lists are in `scripts/music_fonts.py` (`NAME_CHARS`, `NUMERAL_CHARS`); add a character there and run the script, which overwrites the sheets.

## Editing `labels.yaff`

```
gbcli font edit examples/music/fonts/labels.yaff     # prints the working copy's path, in the project's build/font-edit/ (gitignored)
# edit the PNG grid in any pixel editor
gbcli font save examples/music/fonts/labels.yaff     # folds it back, keeps the comments and properties
gbcli font examples/music/fonts/labels.yaff --sample "LEAD +ARP F#5" --preview /tmp/labels.png
```

The `.yaff` is the source from here on; running `scripts/music_fonts.py` again overwrites both it and the sheets, so edit first, regenerate never (or move the edits).
