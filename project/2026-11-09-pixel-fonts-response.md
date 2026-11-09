# LoadHigh's response to gbcli's pixel fonts design

2026-11-09, ninth session. Ben asked for LoadHigh's view of [gbcli's pixel fonts design](../../gbcli/project/2026-11-09-pixel-fonts-design.md) (gbcli leaf `5UVSjE`, proposed, nothing built) so that the two repos agree on one font design. This doc answers that design's ten questions from LoadHigh's side, names the one change LoadHigh needs at the seam, and lists what the gbcli design changes in LoadHigh's own design. Nothing here is ruled.

## Where LoadHigh stands today

- **A font is fixed 8×8, and a string is tile writes.** 01 ▸ What LoadHigh leaves out ("the font is 8×8 tiles, so a string *is* tile writes"); 05 ▸ Text and font: a built-in font of ASCII 32–126 plus `♥ ● ▼ ▶`, replaceable by `font name from "file.png"`; `text`, `center`, `say` (word wrap, ▼ to wait for A), `dialog`, `menu`'s cursor glyph.
- **The asset is "PNG of 8×8 glyphs in ASCII order"** (09 ▸ the asset table), and the built-in font is a PNG in `ldh-std`.
- **Text layout is `std`, written in LoadHigh** (05 ▸ the layer table), so the interpreter and the ROM run the same layout code, and the oracle compares them.
- **Every text write goes through the write queue**, charged `length + E` against B = 170 bytes per drain (04 §7 ▸ Commit groups; E = 4). A fixed-font character costs one map byte.
- **LoadHigh never uses rgbasm charmaps.** It knows every string literal and template at compile time and encodes them to tile numbers itself.

## The ten questions, answered from LoadHigh's side

1. **Fonts as their own kind, not deduplicated, order kept: agree.** LoadHigh's string encoding depends on glyph order as much as a charmap does. The R11/S11 evidence used the std font as a deduplicated tileset, so the std-font half of S11's count needs re-checking when this lands. It is a small re-run, not a risk.
2. **GB Studio's grid for PNG, alpha 0 as the width marker: agree.** It is 09's "8×8 glyphs in ASCII order" made exact. **One conflict:** a PNG font is ASCII-only in gbcli's design, but LoadHigh's built-in font has `♥ ● ▼ ▶` past ASCII, and `say` and `menu` need `▼` and `▶`. Two ways out: (a) LoadHigh's std font ships as a gbcli `.pixels` font, with `glyph ♥` or `glyph U+2665` blocks, which question 3 already allows; (b) gbcli lets a PNG name its cells past 127. **Recommend (a).** It needs nothing new in gbcli, and it moves LoadHigh's parked "pixel text for fonts" item (backlog ▸ the one-character-per-pixel text format) onto gbcli's format instead of a codec of LoadHigh's own. A user font in PNG then has to draw the four symbols in the `.pixels` form, or LoadHigh's checker reports which glyph `say` or `menu` lacks.
3. **Glyph blocks in pixel text: agree.** Keys must accept any single UTF-8 character, not only printable ASCII, because LoadHigh strings carry `♥` as written (02 ▸ Encoding). The design's "one printable character" should say so explicitly.
4. **1bpp with ink and paper chosen at run time: agree.** It suits LoadHigh's `text` and is target-neutral, which helps the portability audit's NES path.
5. **Dense glyph numbers and a charmap macro: agree, with one addition LoadHigh needs (below).** The macro and `$FE`/`$FF` cost LoadHigh nothing. LoadHigh doesn't need a terminator byte because it emits lengths, but the 254-glyph cap is fine.
6. **Unmapped characters as a warning with a remedy: no stake.** LoadHigh refuses a literal with a glyph the font lacks at check time, before any asm exists. That needs a diagnostic code of LoadHigh's own (08 has none yet).
7. **A renderer in the starter (C2): fine for gbcli, but LoadHigh won't call it.** LoadHigh's text layout is `std` in LoadHigh, so the interpreter can run it and the oracle can compare it. A hand-written asm renderer would need a `std.hw` model of its own (05). **What LoadHigh needs from C2 is the rules, not the code:** the pen advances by the glyph's width, the glyph is drawn from the cell's left edge, spacing is drawn into the glyph, there is no kerning, and the bit order and masking at a tile boundary. Stated normatively in `gbcli help fonts`, with `gbcli font --sample` as the reference, LoadHigh's interpreter and its compiled layout can be tested against it pixel for pixel.
8. **The typewriter as a recipe: agree.** LoadHigh's `say` is already a typewriter in `std`.
9. **The VRAM reserve: no stake.** LoadHigh counts VRAM itself (09 ▸ Budgets), so a variable-width text slot's tiles are LoadHigh's to count.
10. **`gbcli font` with `--sample`, `--preview` and `--fit`: agree.** `--fit` is the check LoadHigh's `say` word wrap needs. Exposing the same measurement through the protocol would let `ldh check` use it without shelling out.

## The one thing LoadHigh needs at the seam

LoadHigh consumes assets through gbcli's **`assets` op**, not `images.inc`. 07 ▸ Shared types forbids a hand-written twin of a gbcli wire type. So fonts need a typed entry in the `assets` op's manifest, defined once in gbcli's `protocol` crate. Something like `FontAsset { glyphs: Vec<Glyph { key: String, width: u8, rows: [u8; 8] }>, fixed: bool }`, with glyphs in glyph-number order. Without it, LoadHigh would have to parse `images.inc` or the PNG itself, and the two would drift. **This is the request to file in gbcli** if Ben accepts its design.

## What the gbcli design changes in LoadHigh

- **Variable width is the real question, and it is LoadHigh's, not gbcli's.** LoadHigh's text model is a grid: `text` at (column, row), `center`, HUD rows, and templates whose holes (a score) rewrite only the changed digits, one map byte each. Variable-width text is rendered pixels in a run of tiles that the text owns. Each update re-renders and uploads 16 bytes per touched tile, charged 16 + E = 20 against B = 170. [I: 04 §7's charges; not measured.]
  - **`say` and `dialog` (prose):** a typewriter at one glyph per tick touches at most 2 tiles, 40 of 170, which fits. A whole 20-tile line at once is 400, more than two drains' worth, so it would spread over ticks or need a cut.
  - **The HUD (numbers):** a 5-digit score in variable width touches about 4 tiles, 80 of 170, every time it changes, against about 9 today [I: one entry of 5 bytes + E]. Proportional digits also make a number's width depend on its value.
  - **Recommendation:** keep fixed width as the default and for `text` and the HUD, and offer variable width only for the message box (`messages`, `say`, `dialog`). The font declaration says which it is, so `budget --writes` can charge it. That is a language change after the spikes: a design part to amend and a risk row (the write budget under a variable-width message box), not something to slip in quietly. **Recommend parking it in the backlog until after the conviction review**, since edition 1's corpus never needed it, and adopting gbcli's asset format now, because it serves fixed width just as well.
- **Load only the glyphs a program uses.** LoadHigh knows every literal and template hole at compile time, so it can load only the glyphs it uses into VRAM. That suits gbcli's no-merge, dense numbering, since LoadHigh renumbers when it loads. 09's example budget line, `tileset level 180 + font 32`, already hints at a subset (the full font is 99 glyphs). It costs nothing in gbcli.
- **Doc changes when Ben rules:** 09's asset table (the font kind, `assets/fonts/`, PNG or `.pixels`), 05 ▸ Text and font (the std font as `.pixels`), 08 (a missing-glyph code), 10 ▸ R11 (the std-font re-count), and the backlog's pixel-text item.

## Questions for Ben

1. Ship LoadHigh's built-in font as a gbcli `.pixels` font, so its four symbols past ASCII have names (above, 2(a))? *Recommend yes.*
2. Ask gbcli for a typed `FontAsset` in the `assets` op's manifest, and a normative layout rule in `help fonts`? *Recommend yes,* as gbcli leaves once its design is ruled.
3. Variable width in LoadHigh: park it until after the conviction review, and limit it to the message box when it comes? *Recommend yes.*
