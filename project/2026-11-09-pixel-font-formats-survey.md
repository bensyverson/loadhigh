# Pixel font formats: adopt, support, or invent?

2026-11-09. Research for Ben's question on gbcli's pixel fonts design (`gbcli/project/2026-11-09-pixel-fonts-design.md` at gbcli `aed4b52`) and LoadHigh's response (`loadhigh/project/2026-11-09-pixel-fonts-response.md` at `24d963c`). All web and GitHub sources were opened on 2026-11-09. Unless noted, GitHub dates come from `gh api repos/<repo>` (`pushed_at`, `releases/latest`, `commits`). Samples were downloaded into a session scratchpad (`dl-*/`, not kept) and only read. Research agent, ninth session, for Ben. **[R]** marks a claim recalled but not checked.

## Bottom line

- **BDF is the only text format that meets Ben's editor test.** It has three maintained FOSS GUI editors: bited, Bits'N'Picas and FontForge. But its glyphs are hex rows, so an agent can't read a diff of one. **Support it as import and export, not as the native format.**
- **YAFF is the text format agents should use**, but no FOSS GUI edits it. **Model the `.pixels` glyph blocks on YAFF**, or use a strict YAFF subset, rather than inventing a syntax. People get their editors through the PNG path, and through BDF export.
- **Keep the PNG grid plus `.chars` for people.** BMFont's metadata is worse for a fixed 8×8 grid.
- **Rule out PSF, OTB/TTF and Unifont `.hex` as native formats.** PSF and OTB/TTF are binary. `.hex` has no way to store an advance from 1 to 7 px. Import `.hex` through monobit if anyone wants unscii.

## The formats

### BDF (text)
- **Model.** Per glyph: `ENCODING` (a decimal code point under `CHARSET_REGISTRY "ISO10646"`), `DWIDTH` (the advance), `BBX w h xoff yoff`, and hex rows padded to bytes with the most significant bit on the left. The baseline comes from `FONT_ASCENT`/`FONT_DESCENT`. `STARTCHAR` holds a free name (Wikipedia, "Glyph Bitmap Distribution Format"). `ENCODING -1` marks an unencoded glyph that has only a name [R]. That is how a symbol Unicode lacks would be stored.
- **Lossless for us?** Yes on export: each glyph becomes `DWIDTH w`, `BBX w 8 0 -descent`. On import, no in general. A glyph whose ink falls outside `[0, DWIDTH)` (a negative bearing or an overhang) has no gbcli form. That case is a problem to report, not to approximate.
- **Excerpt** (Misaki Gothic, `dl-misaki/misaki_gothic.bdf`, abridged):
  ```
  FONTBOUNDINGBOX 8 8 0 -2      ...  FONT_DESCENT 2 / FONT_ASCENT 6
  ENCODING 12354                # あ
  DWIDTH 8 0
  BBX 7 7 0 -1
  BITMAP
  20
  7C
  ...
  ```
  An agent can parse this. It can't see the glyph, and a one-pixel edit shows up as a changed hex byte.
- **Editors** (all can draw glyphs, set the advance, and read and write BDF):
  - **bited.** MIT. v0.3.0, 2026-10-25. Builds for Linux, macOS and Windows (Godot). It can draw, preview text with presets, and set a per-glyph `dwidth` mode (benpa.ng/bited/latest/manual/bdf/). Its README warns it is "still under heavy development".
  - **Bits'N'Picas.** MPL 1.1 or LGPL (`main/java/BitsNPicas/LICENSE`). v2.2.2, 2026-09-17, last commit 2026-10-22. A Java jar plus a macOS app. Its source has the menu items `Preview`, `Set Width...` and `Set Left/Right Bearing...` (`edit/BitmapListMenuBar.java`). The screenshot shows draggable advance and ascent guides. It also reads and writes `.hex`, PSF and OTB.
  - **FontForge.** GPLv3+, with most parts under BSD. Release 2025-10-09, last commit 2026-11-08. Windows, macOS and Linux. Its bitmap view has a pencil, and "In a bitmap only font the pointer tool can change the advance width" (fontforge.org bitmapview docs). It is capable but clumsy for this job [opinion].
  - **gbdfed.** GTK, mainly for Linux. It is maintenance only: the repo `andrewshadura/gbdfed` was last committed 2026-01-13 and calls itself a "tentative history". Its license was not checked.
- **Free fonts.**
  - **Misaki** (8 px; kana and JIS level 1 and 2 kanji; 7,171 glyphs). Its ASCII is half width: `ENCODING 65 / DWIDTH 4 / BBX 3 6 0 0`.
  - **Spleen 5x8.** BSD-2-Clause, per its file header. **But only 373 of its 472 glyphs have any ink, and all 96 Latin-1 glyphs (U+00A0–U+00FF) are blank.** Counted with an inline `python3 -I` script over `dl-spleen/spleen-5x8.bdf`. So at 8 px, Spleen is ASCII plus symbols.

### YAFF (text, visual)
- **Model** (`YAFF.md` v1.0.4 in `robhagemans/monobit`):
  - A label line, then indented rows of `.` and `@`.
  - Three kinds of label: a character (`'é':`, `u+00E9:`, a cluster `u+0061, u+0300:`), a codepoint (`0x41:`), and a tag (`"smiley":`). One glyph may carry several labels.
  - The advance is `left-bearing` + raster width + `right-bearing`, and bearings can be set per glyph or globally.
  - The baseline comes from `shift-up` and `ascent`/`descent`.
  - The empty glyph is `-`.
  - Its own design aims list "Colour fonts" as a non-aim. Grayscale is an "experimental" extension (monobit README).
- **Lossless for us?** Yes, exactly. Two symbols map to ink and paper, and with no bearings the raster width is the advance, which is A5's "width = row length".
- **Excerpt** (`hoard-of-bitfonts` `apple/mac/Chicago_12.yaff` at `240a23ec`, abridged):
  ```
  u+0069:
  0x69:
      ..
      @@
      ..
      @@
      ...
      left-bearing: 1
      right-bearing: 1
  ```
- **Editors: none qualify.**
  - **monobit.** MIT, v0.54.0 (PyPI, 2026-08-19), last commit 2026-09-11, Python ≥3.9. It is a command-line converter. Its format table includes BDF, BMFont, the PNG grid `image`, Unifont, PSF and YAFF, read and write.
  - **sfnedit.** MIT, last commit 2026-08-01. It *imports* YAFF, BDF and PNG, but it edits and saves SSFN. It does not edit YAFF in place (scalable-font2 README).
  - A Rust crate, `libyaff` 0.1.2 (Apache-2.0 or MIT, 2026-02-23, docs.rs), parses and writes YAFF.
- **Free fonts.** The hoard has 2,138 `.yaff` files (`git/trees` count), but most are system fonts with mixed licenses. monobit converts any BDF to YAFF.

### GNU Unifont `.hex` (text)
- **Model.** `CODEPOINT:HEX`. The width is implied by the length: 32 hex digits for 8×16, 64 for 16×16 (unifoundry.com: glyphs are "8 or 16 pixels wide by 16 pixels tall"). monobit also reads an extended 8×N variant. There are no names, no baseline and no advance.
- **Lossless?** No. It can't store a width from 1 to 7 px.
- **Excerpt** (unifont 18.0.01): `0041:0000000018242442427E424242420000`. Also unscii-8, public domain, 8×8: `00041:183C66667E666600`, `02665:6CFEFEFE7C381000` (♥).
- **Editor.** Bits'N'Picas reads and writes `.hex`.
- **License.** Unifont is GPLv2+ with the font embedding exception, or OFL 1.1. It is 16 px tall, so it is not a source of 8-px glyphs.

### AngelCode BMFont (text, XML or binary `.fnt`, plus a PNG atlas)
- **Model.** Per glyph: `char id x y width height xoffset yoffset xadvance page chnl`. Font-wide: `common lineHeight base`. Kerning pairs. `id` is a character ID, and binary v3 widened it "to support the full unicode range". The page never says outright that it is a code point (angelcode.com file_format.html).
- **Lossless?** Yes, but it is redundant: x, y, width and xadvance repeat what the grid and the measured width already say.
- **Editor.** BMFont itself: zlib, 1.14a 2021-04-08 (1.14b beta 2025-08-16), Windows only. It *rasterizes TrueType* and does not draw pixels. The atlas is free-packed, so adding a glyph in an image editor means editing coordinates by hand.

### GB Studio PNG plus JSON (image)
Already described in the gbcli design: 8×8 cells, with cell i holding code 32+i, and widths trimmed by a magenta or green marker. Its JSON `table` and `mapping` can't name cells above code 255, so it can't author kana by cell. GB Studio is MIT. It has no font editor of its own; you use any image editor [R].

### PSF/PSF2, OTB/bitmap TrueType (binary)
They fail both tests, so they are not native formats. PSF is fixed width only [R]. OTB export, through Bits'N'Picas or monobit, could later let a person preview a font in any app. That is a backlog idea at most.

### Editors that don't qualify
- **Fony.** Freeware by hukka, last version 1.4.6, changelog ending January 2015. No source license found. That rests on search snippets, not opened pages.
- **PixelForge** (sergilazaro, itch.io). A Windows 0.9b prerelease. Open-sourcing part of it is only "planned" (search snippets).
- **Web.** No FOSS browser editor for BDF or YAFF was found. That is a search coming up empty, not proof that none exists.

## Comparison

| Format | Kind | Advance | Baseline | Unicode / names | Lossless 2-color 8 px VWF | Agent-friendly | Best FOSS editor (license, last release, platforms) | Free 8-px fonts | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| BDF | text (hex) | `DWIDTH` | `FONT_ASCENT/DESCENT`, `BBX` | code point; `STARTCHAR` name | export yes; import if no overhang | parseable, not visual | bited (MIT, 2026-10-25, Win/mac/Linux); Bits'N'Picas (MPL/LGPL, 2026-09-17, Java) | Misaki, Spleen 5x8 (ASCII) | **import + export** |
| YAFF | text (visual) | raster + bearings | `shift-up`, `ascent` | char, cluster, codepoint, tag | yes, exactly | excellent | none (monobit converts; sfnedit imports only) | via conversion | **model `.pixels` on it** |
| Unifont `.hex` | text (hex) | implied 8/16 | none | code point only | no | poor | Bits'N'Picas | unscii-8 (PD) | via monobit only |
| BMFont | text + PNG atlas | `xadvance` | `base` | `id`, no names | yes, redundant | fair | BMFont (zlib, 2021/2025β, Windows; not a pixel editor) | few | no; maybe export later |
| GB Studio | PNG (+JSON) | trimmed marker | fixed cell | codes 32–255 | ASCII/Latin-1 only | via `gbcli pixels` | any image editor | GB Studio's (not copyable) | grid adopted already |
| PSF / OTB | binary | fixed / hmtx | — | Unicode table / cmap | — | no | Bits'N'Picas | — | out |

## Recommendations

1. **Native for people: the PNG grid plus `.chars`, as the response proposes.** Every pixel editor qualifies, and that beats any one font editor.
2. **Native for agents: drop the invented glyph-block syntax and use YAFF's.**
   - **Strongest form:** a strict YAFF subset as `assets/fonts/NAME.yaff`, under these rules:
     - every glyph has exactly 8 rows of 1–8 columns;
     - there are no bearings, so spacing is drawn as `.`;
     - labels are character, `u+XXXX` or `"tag"`;
     - `-` is refused, so a space must be drawn.
   - **What it buys:**
     - a published spec;
     - monobit round-trips it to and from BDF, PNG, `.hex`, PSF and BMFont, which covers every import Ben could want with no gbcli code;
     - `"heart":` already gives the response's named glyphs, and `u+0065, u+0301:` gives its clusters.
   - **What it costs:**
     - `.pixels` stops being one format for all images;
     - YAFF has no color lines. Under A8 a font needs none, because shades are picked at run time. A5's `color 0 dmg 0` lines are dead weight in a 1bpp font.
   - **Weaker form:** keep `.pixels` but copy YAFF's label grammar.
   - This is an architectural call for Ben. Pulling in `libyaff` as a dependency or writing a parser of gbcli's own is a second question.
3. **BDF import and export in gbcli.** Import is how Misaki and its kanji arrive. Export is what makes the text path pass Ben's test, because a person can open the font in bited or Bits'N'Picas and bring it back.
4. **`.chars` beats BMFont metadata for the image path.** In a fixed grid, BMFont's per-glyph x, y, w, h and xadvance repeat the art, which is gbcli's A7 objection five times over. People can't maintain it by hand, and it has no names. `.chars` is one line per row and looks like the image. BMFont export can wait in the backlog until an engine needs it.

## Where the docs need correcting

- **Response, "Misaki … license is recalled as permitting modification and redistribution [R]": now verified, and it is broader than that.** `misaki.txt` (archive dated 2021-05-05, which the BDF readme says governs) reads: "Unlimited permission is granted to use, copy, and distribute it, with or without modification, either commercially and noncommercially. THESE FONTS ARE PROVIDED "AS IS" WITHOUT WARRANTY." It has no attribution clause. littlelimit.net/font.htm says the same.
- **Response: Misaki's Latin is 4-px half width,** with 3×6 ink. Since 2019-06-03 its BDF glyphs are trimmed and placed by `BBX` (from its changelog), so an importer must position each one by `BBX` and `FONT_ASCENT 6`. Its kana are 8 wide with 7×7 ink.
- **Response: "BDF is the standard bitmap font format" holds,** but BDF is not agent-readable. The response names `.pixels` as the agent form, which is consistent with this survey.
- **Brief/response:** Tamzen's smallest size is 5×9 (`sunaku/tamzen-font/bdf/`), and Unifont is 16 px tall. Neither is an 8-px source. Spleen 5x8 is ASCII only, as counted above.
- **gbcli design A5** invents a syntax that YAFF already specifies almost one for one. Its color lines contradict its own A8 (1bpp, shades at run time).
- **gbcli design "No GB Studio import":** monobit's `image` grid reader could do it, but the magenta marker still needs converting [inference].
