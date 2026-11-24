# The DMG shade table (question 993)

Leaf `I13FpE`. The ruling (rulings ▸ Hundred-twenty-sixth round 2) settled what this does: a project-wide table pins colors to DMG shades; unpinned colors take the automatic rule and the build lists them, so they can be pinned; `white`, `lightgray`, `darkgray` and `black` in a palette are shades, not colors; the per-sheet `dmg "….png"` image stays. One color stays one shade in every image (Ben, 2026-11-07). This doc settles how: syntax, where the table lives, the precedence, the wire, and the build's listing. The main thread made these calls without Ben present (two-way doors: nothing is released, and `ldh fmt`/`ldh fix` can move a spelling). Each one is marked **Call** so it can be overruled.

## What today does (by reading, not measured)

gbcli's `crates/build/src/images/shades.rs ▸ choose` takes every opaque art color in the project and picks the first rule that applies: (1) **declared**, the `dmg` line of `assets/palettes.txt` (`NamedPalettes.dmg` on the wire), where each color takes its nearest entry; (2) **known**, when every color belongs to one known palette (DMG grays, pea greens, GB Studio greens, pocket grays); (3) **stretched**, lightness stretched over the art's range; (4) **nearest**, when there are no colors or only one lightness. `Shading::any` gives a palette color the art's shade when the art has that color, else the rule's mapping. `ImagesMade.dmg_palettes` answers each named palette's BGP byte.

ldh-assets sends each `.ldh` palette as a `NamedPalette`, the grays as gbcli's known gray colors (`#ffffff #aaaaaa #555555 #000000`), with no `dmg` line, and reads back the bytes (crates/ldh-assets/src/palettes.rs; `Art::palettes`; `lir::PaletteArt`). So a palette gray takes whatever shade the art's matching color took: with art in only `#ffffff` and `#aaaaaa` the stretch makes `#aaaaaa` shade 3, and `lightgray` follows it (question 993).

> **Correction (2026-11-21, shade74 building gbcli's half, leaf `323urF`):** that example was wrong. Art in `#ffffff` and `#aaaaaa` alone is a subset of the known DMG grays, so the **known** rule applies and `#aaaaaa` is shade 1. The fault is real for art outside every known palette: with art in `#ffffff` and `#c0c0c0` alone, the stretch runs from white to `#c0c0c0`, and `lightgray`'s `#aaaaaa`, no art color, lies past the dark end and takes shade 3, so `normal` is not `$E4`. Use that art for work 3's red test.

## The design

### 1. One table, two ways in

The pins live in gbcli's `NamedPalettes`, so gbcli keeps the one shade rule and ldh keeps no copy of it:

```rust
/// A color pinned to a DMG shade, ahead of every automatic rule.
pub struct ShadePin { pub color: Rgb555, pub shade: u8 /* 0..=3 */ }
// NamedPalettes gains:
#[serde(default, skip_serializing_if = "Vec::is_empty")]
pub pins: Vec<ShadePin>,
```

`assets/palettes.txt` parses into it, and a client that declares its own palettes (ldh) sends it. **Call:** the table is not a file an ldh project carries. An ldh game already declares its palettes in `.ldh`, and a second home for its colors would be a second source of truth.

**gbcli's spelling (Call; gbcli's to overrule):** a line `#rrggbb = N`, like the `image = palette` assignments beside it, N a shade 0 to 3:

```
#346856 = 2        # the moss is dark gray in every image
#f80 = 1
```

gbcli refuses, as `palette_file` problems: a color pinned twice (colors equal in RGB555 are one color, even pinned to the same shade), and a shade outside 0–3.

**ldh's spelling (Call):** a top-level `shade` item, one pin each, the color first and then a gray as the shade's name. It reads like `palette`, and an agent can copy the build's listing (§4) line for line:

```
shade #346856 darkgray
shade #f80 lightgray
```

> **Confirmed by Ben (2026-11-21):** the named shades stay ("okay, sounds good! We can stick to the named shades"), not `shade #f80 2`.

`shade` becomes a contextual keyword at an item's start only, so it stays free as a name everywhere else (02 ▸ contextual keywords). The color is hex only (`#rgb` or `#rrggbb`): a gray already is its shade. Both checkers report:
- a color pinned twice, after RGB555 truncation (09 ▸ the table's truncation rule), as **D-SHADE-TWICE**, a new code, at the second pin, naming the first;
- a shade that is not one of the four grays, as D-UNKNOWN-NAME with the nearest gray, as a palette color is (question 148);
- a gray written as the color (`shade white black`), as D-SYNTAX by the grammar ("a hex color").

A pinned color no image or palette uses gets no diagnostic. It is harmless, and art changes more often than the table.

### 2. Precedence: a pin wins, and moves nothing else

**Call:** gbcli runs the automatic rule exactly as today, over every art color, pinned ones included. A pin then overrides only its own color. Pinning a color never changes another color's shade, so copying the build's listing into the table changes nothing (it is idempotent), and each pin added after that changes one color only. The other choice, running the stretch over unpinned colors only, would let one pin move the colors around it, and it would make the listing a moving target.

The order is: **pin**, then the `dmg` line, then known, stretched, nearest. A pin also reaches `Shading::any`, so a palette's hex color that is pinned takes its pin whether or not the art uses it. `shared_shade` and `shade_stretched` warn as before. `shade_stretched` skips a pinned color, which was pinned on purpose.

### 3. Palette grays are shades: ldh builds the byte

**Call:** gbcli answers every color's shade, not only the palettes' bytes:

```rust
/// One color the project's shading decided, and how.
pub struct ColorShade { pub color: Rgb555, pub shade: u8, pub rule: ShadeSource, pub art: bool }
pub enum ShadeSource { Pinned, Declared, Known, Stretched, Nearest }
// ImagesMade gains, sorted by color:
pub color_shades: Vec<ColorShade>,
```

That covers every art color and every named palette's colors; `art` says whether some image's art uses the color, so a client can tell the two apart (added in protocol 11, review rv227 F1). `dmg_palettes` stays as it is, for gbcli's own users. ldh-assets builds each `.ldh` palette's byte itself: a gray entry is its shade (white 0 … black 3) whatever the rule, and a hex entry takes its `color_shades` answer, entry i in bits 2i and 2i+1. Assembling the bits is not the shade rule (09 ▸ Palettes already defines the byte that way), so ldh still holds no copy of the rule. ldh keeps sending the grays as the known gray colors in `NamedPalette` (GBC needs a color there), and ignores gbcli's answer for a gray entry. An art color `#aaaaaa` keeps its own automatic shade, and `lightgray` in a palette is shade 1. That is the ruling: palette grays are shades, while an art color is a color.

So `palette normal (white, lightgray, darkgray, black)` is `$E4` and `inverted` is `$1B` under every rule, which is what 04 and 09 claimed.

### 4. The build lists the automatic choices

gbcli's `build` gains a `shade` row for each color an automatic rule decided (`shade color=#88c070 shade=1 rule=known`), printed with `--json` always and in text under `-v`. Pinned colors are left out. Most gbcli projects never care, so plain output stays quiet.

`ldh build` prints the unpinned colors as lines ready to paste, after the build's own summary, only when at least one color was decided by the **stretched** or **nearest** rule (the rules that guess):

```
shades chosen automatically (pin any of these to keep it):
  shade #88c070 lightgray   // stretched
  shade #e0f8d0 white       // stretched
```

**Call:** a game whose art is all one known palette, or that has a `dmg` line, has made its choice by drawing in that palette, so listing it on every build would be noise. The ruling's "the build lists it" is met wherever the shade was a guess. `ldh build --json` carries every color a pin can move every time — the art's, and each palette's **hex** entries — so an agent can always read the shades its ROM draws. A palette's colors are treated per entry kind: its **gray** entry is left out of both, because the byte a palette builds is that entry's own shade (white 0 … black 3) and a pin of the color it was sent as moves nothing; its **hex** entry is carried, because the byte takes the color's answer and a pin moves it, so a palette of hex colors set with `bg.pal` has its guesses listed even when the game has no art at all (review rv227 F1, F2; rv232 F2, leaf `shade77`; gbcli marks an art color in `ColorShade.art`).

> **Correction (2026-11-21, review rv236 F1, leaf `shade78`):** "each palette's **hex** entries" means each **written** palette's — one some `bg.pal = NAME` names. A palette the program declares but never applies writes no byte into the ROM (ldh-lower's `bg_pal::palettes` is empty without a write, and ldh-gb's write embeds each written palette's byte as an immediate at the site), so a pin on its hex entry moves nothing; carrying it advised the no-op pin the `art` filter exists to avoid, made `--json`'s "every color a pin can move" false, and kept the text block loud when every art color was pinned. `shade_listing.rs ▸ palette_hexes` now reads the lowered LIR and lists only the hex entries of palettes some `Op::BgPal` site names.

### 5. What does not change

- The per-sheet DMG image (`sprite … dmg "hero.dmg.png"`) stays, for a sheet whose DMG look needs different pixels, not just different shades.
- Per-actor `pal` and OBP handling (crates/ldh-assets/src/shade.rs) are unchanged.
- The interpreter and the ROM keep reading one byte per palette (`Art::palettes`, `lir::PaletteArt`). Only where the byte comes from changes.

## The work

1. **gbcli (its own job tree):** `ShadePin` and `NamedPalettes.pins`; the `#color = N` line and its `palette_file` refusals; pins ahead of the cascade and in `any`; `ColorShade`/`ShadeSource` and `ImagesMade.color_shades`; the `shade` rows; help goldens; protocol 9 → 10. Red tests first, in shades.rs's unit tests and the CLI tests.
2. **ldh: the `shade` item** in both checkers (grammar, ldh-syntax, ldh-check's elaborator and the CST passes, D-SHADE-TWICE in 08's catalog and help's codes golden, the typed AST carrying pins as `AssetData`). Opus at higher effort: the rule spans both checkers.
3. **ldh-assets and ldh-gbcli:** pin protocol 10; send the pins; build each palette's byte from `color_shades` with the grays as shades; `ldh build`'s listing; an oracle or ldh-assets test where art in `#ffffff #c0c0c0` alone leaves `normal` at `$E4` (red today; see the correction above). Docs: 04 ▸ The background's palette and 09 ▸ Palettes corrected in place (the "under any rule" claim made true, with a Revision citing this doc), 02's contextual list, ldh-help's palettes topic.

Work 2 can run beside work 1; work 3 needs both.

> **State (2026-11-21):** work 1 is built and committed on gbcli's branch `shade-pins` (leaf `323urF`), **not merged to gbcli main**. Protocol 10 would make a rebuilt gbcli refuse every ldh still pinned to 9, so work 3 merges `shade-pins`, rebuilds gbcli, and moves ldh's `gbcli-protocol` rev in one step. Adding `pins` and `color_shades` also breaks any ldh struct literal of `NamedPalettes` or `ImagesMade` at compile time. gbcli has no verbose mode, so `color_shades` shows in `--json` only (§4's text rows are not built), pinned colors included and marked `pinned`. Not built: `shades_unpinned` (gbcli's `build --gbc` warning) still fires when pins cover every indexed color.
>
> **Updated 2026-11-21, later that day (leaf `QYkB7U`, work 3):** work 1 is merged and pushed — gbcli's `main` is `c697af596ccf09e284fb914955efcad102253116`, protocol 10 — so ldh's rev moved to it straight from 9 and gbcli needs no merge or rebuild; the tests ran against the protocol-10 binary built in gbcli's `shade10` worktree (`/Users/ben/git/gbcli/.claude/worktrees/shade10/target/debug/gbcli`) until the integrator rebuilds gbcli's own `target/debug` on main.
>
> **Updated 2026-11-21, after review rv227 (leaf `VRYyen`):** protocol 10's `color_shades` did not say whether a color came from art or only from a named palette, so `ldh build`'s listing and `--json` printed a palette gray's discarded answer (§4's listing was not quiet when every art color was pinned, and a palette-only game listed four no-op pins). gbcli's `main` is now `add8034b835ffeb668bdf3d22dfeb1f2dbfb6caa`, protocol 11, adding `ColorShade.art`; ldh's rev moved with it, and the listing and `--json` carry art colors alone. The protocol-11 binary is rebuilt on gbcli's main, and ldh's `protocol_pin` asserts 11. ~~The art colors alone~~ (**Corrected by review rv232 F2, leaf `shade77`:** a palette's **hex** entry keeps its color's answer in the byte, so a pin moves it and §4 carries it too — the listing and `--json` carry every color a pin can move. Only a gray entry is left out.)
