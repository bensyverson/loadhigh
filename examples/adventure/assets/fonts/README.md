# The adventure's fonts

Both fonts are Misaki Gothic (美咲ゴシック), the 2021-05-05 release of Num Kadoma's 8 × 8 Japanese bitmap font ([littlelimit.net](http://littlelimit.net/)), imported from its BDF (`misaki_gothic.bdf`, SHA-256 `28a87455…26a5cabd`) through `gbcli font import`. Each holds only the characters the game draws in it, which the list beside it names.

| file | declared | holds |
|---|---|---|
| `misaki.yaff` | `font misaki variable` | the message boxes: kana and kanji 8 px wide, Misaki's own Latin 4 px, ▼ |
| `pixel.yaff` | `font pixel fixed`, the game font | the menus, the titles and the room names: kana and kanji, and Latin from Misaki's full-width forms (U+FF01–U+FF5E, U+3000 for the space) keyed as the ASCII they draw, since a fixed font's glyphs are all 8 px; ▶, which Misaki (JIS X 0208) lacks, is drawn by `scripts/adventure_fonts.py` |
| `misaki.chars.txt`, `pixel.chars.txt` | | each font's characters, line breaks ignored (gbcli's `--chars` file) |
| `LICENSE-misaki.txt` | | Misaki's `misaki.txt` from the archive, unchanged: its manual and license |

**ギ reads close to キ.** Misaki draws ギ (U+30AE) as a glyph of its own, 7 rows of ink in its 8 × 8 cell, whose dakuten is a single pixel beside the top of the stem (`misaki.yaff` ▸ `'ギ'`), so on the screen it reads much like キ. Both fonts hold that glyph as Misaki draws it; the game's カギ and ギイ are spelled right.

**License.** Misaki's license (in `LICENSE-misaki.txt` ▸ ライセンス): "Unlimited permission is granted to use, copy, and distribute it, with or without modification, either commercially and noncommercially. THESE FONTS ARE PROVIDED "AS IS" WITHOUT WARRANTY." It asks for no attribution; the file travels with the fonts anyway.

**Regenerating.** When the game draws a character a font lacks, `ldh check` names it (D-FONT-MISSING-GLYPH). Add it to that font's list and run, with `misaki_gothic.bdf` from the BDF archive:

    python3 -I -B scripts/adventure_fonts.py PATH/TO/misaki_gothic.bdf

It runs `gbcli font import misaki_gothic.bdf --chars LIST` for each font (gbcli from `LDH_GBCLI`, else `../gbcli/target/debug/gbcli`) and writes both files here; `scripts/test_adventure_fonts.py` fails if a font holds anything but its list.
