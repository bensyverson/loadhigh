# LoadHigh: assets

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Added at Ben's request after the first draft. Sources: gbcli's [asset pipeline plan](../../../gbcli/project/2026-11-07-asset-pipeline-plan.md) and [research](../../../gbcli/project/2026-11-07-asset-pipeline-research.md) [V, read for this design], Pan Docs figures marked [R] where quoted from memory.

> **Revision 1 (2026-11-07).** `.pix`, its PNG codec and `ldh assets export/import` are deferred to `project/backlog.md` (ruled; rulings ▸ 3 and open question 3). Edition 1's authoring form for art is **PNG**, produced by hand or by a script; the text-first premise below stays as the reason `.pix` would come back, and risks R10/R11 go with it.

## The premise

An agent cannot drive Aseprite or hUGETracker. It can write text and PNGs by program. So every asset has a form an agent can produce (a PNG written by a short script; text for music and sfx), a **binary form** that artists and tools produce (PNG, `.uge`), and one conversion path (gbcli's) from either to hardware data. LoadHigh adds the *typed names* that bind assets into a program and the *budgets in the author's units*.

## Authoring forms

| asset | edition-1 agent form | artist form | notes |
|---|---|---|---|
| Sprite sheet | PNG sheet, frames left to right, declared size; written by a script if no artist | the same PNG | `.pix` (one character per pixel) is backlog |
| Tileset | PNG strip, 8×8 or `cell 16` (2×2 tiles) | PNG strip | tile *kinds* are named in the `.ldh`; properties are in `tileprops` |
| Picture (title screen, portrait) | PNG | PNG | 160×144 |
| Map | `.ldh` text literal with legend and `{c*n}` (every bake-off notation did this) | Tiled/LDtk `.json` export | edition 1 imports nothing external; Tiled CSV later (backlog) |
| Palette (GBC) | `palette red (white, lightgray, darkgray, red)` in `.ldh`; a color is one of the named 16 or a hex color `#rrggbb` (`#rgb` is CSS shorthand for it), reduced to RGB555 **by truncation**, keeping the top 5 bits of each channel, which is how rgbgfx reads a PNG and how gbcli reduces every color [V gbcli 2efed71 protocol notes, 2026-11-07], so one hex value means one thing in both tools (rounding instead would make one `#rrggbb` two colors) | from the PNG's colors via `rgbgfx -p` | declared and validated in edition 1; DMG builds ignore them (ruled) |
| Font | PNG of 8×8 glyphs in ASCII order | PNG | the built-in font is a PNG in `ldh-std` |
| Music | hUGETracker song as gbcli's tracker-grid text (`gbcli song`, `gbcli help music`) | `.uge` from hUGETracker | gbcli owns both and the `.asm` emitter; no edition-1 game has a song |
| Sfx | a `.sfx` text of register-level steps (`ch1 duty 50% env 15 down 2 sweep…`) or a short tracker-grid pattern on one channel | the same text | gbcli's music crate owns the format; `ldh` references by name |

## The pipeline and the gbcli boundary

| step | owner | why |
|---|---|---|
| metasprite layout, animation tables, tile-kind properties, palette *assignment* to kinds, name resolution, did-you-mean | `ldh-assets` | these are language-level: typed handles the checker needs |
| PNG → 2bpp tiles, dedup (**backgrounds: exact match only**, on every target gbcli builds, since a DMG tilemap has no flip bits and gbcli's dual mode keeps that rule; **sprite sheets: 8×16 units deduplicated with X, Y and XY flips**, on the DMG too, since objects can flip; measured by S11, [2026-11-07-spike-s11-assets.md](../2026-11-07-spike-s11-assets.md); budgets use gbcli's counts, never a flip-folded figure), tilemaps, attribute maps, palette *extraction*, hardware-limit checks with remedies, previews rendered from converted data | gbcli (`build` conventions over `rgbgfx`; its research ▸ (a)) | gbcli already owns `rgbgfx` by convention, its wording and the view crate. **The check names are gbcli's to settle** (its plan spells them `gbc_palettes`, `gbc_tile_colors`, …); `ldh` passes them through from the protocol types and hardcodes no spelling |
| `.uge` ↔ text, song → `.asm`, hUGEDriver vendoring, audio verification (`--audio-log`, `--piano`, `--wav`) | gbcli (`music` crate) | built there already |
| ROM placement of asset data (which bank, which scene shares it), VRAM *allocation* per scene (which tiles are resident when, and whether `$9C00` is taken by a `double` map), OAM budgets per pool, write-queue budgets | `ldh-lower` | they depend on scenes and pools, which gbcli can't see |

**The art model, plainly.** LoadHigh's art is **indexed**: every tile and sprite pixel is a shade index 0–3, and color comes from **named palettes applied per tile kind** (`tilepal`) **or per actor** (`pal`, which is how a palette swap, a hit flash or a team color works). That is a different mode from gbcli's auto-packed color art, where palettes are extracted from a PNG's colors; gbcli will add the indexed-plus-named-palettes mode beside it. Palettes stay declared in LoadHigh source and reach gbcli as gbcli's own protocol types (no twin struct), and tilesets convert on their own, without a map, so a tileset can be shared by several maps and scenes.

**Shared types across the seam.** `ldh` calls gbcli's asset conversion through the protocol and consumes its typed results: the converted tileset's tile count, the dedup map (source tile or 8×16 unit → **(tile-data index, flip)**, the index relative to the image's own tile data, since VRAM placement is `ldh-lower`'s, and for an object the unit's top-tile number; S11 found the old `tile_indices` carried no flip; gbcli 2efed71 replaced it, below), palettes, the check results with their codes. Those structs live in gbcli's `protocol` crate and `ldh-assets` imports them; `ldh` defines no twin. What `ldh` *sends* is a manifest of files and options; gbcli defines that struct too. **gbcli has no `assets` op today** [V `request.rs` ▸ `Op`]; the ask (ruled, open question 5) is a protocol op returning the dedup map and tile indices, because `ldh` needs the indices to emit metasprite tables. Until it lands, S11 prototypes against `build`'s output files (R12).

**What gbcli sends, as of 2efed71** (its protocol notes for LoadHigh, 2026-11-07). An image's dedup map is `ImageAsset.tile_map: Vec<Option<TileEntry>>`, one entry per 8×8 tile (per 8×16 unit for a sheet), row by row from the top, left to right; `null` is a sheet's fully transparent unit, which takes no tile (sheets only). `TileEntry` is `{index, flip?, palette?}`: `index` counts from 0 within the image's own tile data, and for a sheet is the unit's top tile, always even, the bottom tile being `index + 1`; `flip` (`x`, `y`, `xy`; absent for none; sheets only) is how to draw the kept unit to get this one, i.e. OAM bits `$20`/`$40`; `palette` is the GBC slot, present exactly when the image has a GBC version. **Today only indexed art in a `--gbc` build fills `tile_map`**; DMG builds and color art send it empty until gbcli's joint-conversion leaf lands, and LoadHigh's ask to fill it on every build, DMG included, is still open, so edition 1's metasprite tables wait on it (or on S11's file-based prototype). gbcli refuses an `ImageAsset` whose `tile_map` has the wrong length, an index past its tiles, an odd sheet index, a flip or `null` on a background, or a slot without a GBC version (and the reverse); `ldh-assets` treats such a refusal as an internal error, since it never builds those values itself.

**Names and paths gbcli refuses, which `ldh check` catches first.** gbcli validates its `NamedPalettes` on deserialization by the rules of `assets/palettes.txt`, so `ldh` applies the same rules at check time and reports them as its own diagnostics, never as a relayed protocol refusal: a palette name is `[a-z][a-z0-9_]*`, unique, and not `dmg` (D-PALETTE-NAME); an image is assigned at most one palette, which must exist; and an asset image lives at `assets/bg/`, `assets/sprites/` or `assets/tiles/` followed by a `.png` file name, with no nesting, `./`, `..` or backslashes (D-ASSET-PATH). A `picture` is a background, so it lives under `bg/`. Whether the file exists is still gbcli's `build` check, relayed. Two palette colors that collide after truncation to RGB555 get W-PALETTE-COLORS-MERGE, since gbcli refuses a repeat in its `dmg` palette and a repeat elsewhere is an author's mistake.

**The target seam for assets** ([06-compilation.md](06-compilation.md) ▸ The target seam). What `ldh-assets` owns is target-neutral: names, frame lists, animations, metasprite layout from the declared size, `tileprops`, palettes as four entries with entry 0 special, and art as shade indexes 0–3, which is 2 bits per pixel on the Game Boy and on the NES alike. What the converter owns is the target's: the tile encoding, the dedup and flip rules, the palette rounding (RGB555 here) and granularity checks (per 8×8 tile on GBC; per 16×16 area on the NES), and the audio formats (hUGETracker and `.sfx` register steps for the Game Boy's four channels). gbcli is the `dmg` target's converter; a second target names its own, and its checks reach `ldh` through that converter's types as gbcli's do. Every limit in the budget table below comes from the target profile; the figures shown are the `dmg` profile's.

## How the language references assets

```ldh
sprite hero 16x16 from "assets/sprites/hero.png" dmg "assets/sprites/hero.dmg.png" (idle, run1, run2, jump, hurt) {
  run:  [run1, run2] every 8
  hurt: [hurt, idle] every 4
}
tiles level from "assets/tiles/level.png" (wall, floor, coin, spike, ledge, water)
tileprops level { solid: [wall, floor], oneway: [ledge], hazard: [spike, water], pickup: [coin] }
animtiles water (water1, water2, water3, water4) every 16
tilepal wall brown, floor green, water blue       // GBC only; validated, unused on DMG
palette brown (#fff, #ca8, #864, #000)
picture title_pic 160x144 from "assets/bg/title.png"
song overworld from "assets/music/overworld.uge"
sfx jump coin hurt from "assets/sfx/game.sfx"
```

- **Handles are compile-time types** (`sprite`, `tiles`, `palette`, `sfx`, `song`, `picture`, `map`, `font`). Frames are scoped to their sprite; inside an actor with `sprite hero`, `frame = run1` resolves to `hero.run1`; anywhere else `hero.run1`. A misspelled name is D-UNKNOWN-FRAME with the nearest names ([08-diagnostics.md](08-diagnostics.md)). `from` is optional: without it the file is `assets/<kind>/<name>.png` by convention, and a missing file is D-ASSET-MISSING naming the path it looked for.
- **Frame names come from the declaration, not the file**: the file's frame count must match (D-ASSET-FRAME-COUNT: "hero.png has 4 frames; the declaration names 5").
- **Animations** are data on the sprite: `anim run` sets `frame` from the cycle each tick while `self.anim == run`; `anim none` stops. The runtime owns the counter per actor (2 bytes per slot).
- **Metasprites**: a 16×16 frame is 2 hardware objects in 8×16 mode; a `24x8` lift is 3; the compiler derives the object list and its `flip` mirroring from the declared size, so `flip` on a 32×32 boss works without author tables. Sizes allowed: any multiple of 8 wide, 8 or 16 tall per row, rows stacked.
- **Tile-kind properties** are data (`tileprops set { … }`, named for its tileset), read by kernels (`solid`, `oneway`, `hazard`, `pickup`) and by the author (`has(tiles_under(self, level), hazard)`). Kinds are an enum per tileset; the checker rejects a kind from another tileset in a map's legend.
- **Palettes** (GBC): `tilepal` maps kinds to palettes; sprites take `pal` per actor; `palette` names a 4-color set. **An OBJ palette slot is keyed by (palette, OBP), not by palette alone** [V gbcli 2efed71]: a sheet's tiles hold indices 1–3 for the shades it uses and the GBC has no OBP, so a sheet's GBC palette is its named palette reordered by its OBP (entry *i* is the color of the shade the OBP gives index *i*; entry 0 is never drawn), and two sheets that share a palette but use different shades take two slots. `ImagesMade.gbc.obj_palettes` lists the slots in order (assigned palettes in `palettes.txt` order, then by OBP value, then gbcli's packed palettes for color art), and a `pal` swap loads gbcli's reordered copy for the target slot, never the raw named palette. Backgrounds are unaffected: their index is their shade (BGP `$E4`), so a named palette loads as written. Edition 1 builds DMG only (ruled) and still validates them, so a GBC build later is additive. A second DMG-specific sheet, `sprite hero … from "hero.png" dmg "hero.dmg.png"` (gbcli's naming convention for a DMG override), is allowed and checked for the same frames.

## Budgets, in the author's units

Reported by `ldh budget --vram` and `--oam` at check time, from declarations and gbcli's dedup counts; measured by gbcli at run time.

| budget | unit | limit [R Pan Docs unless noted] | report |
|---|---|---|---|
| Background tiles per map | unique 8×8 tiles after dedup | 256 addressable (gbcli research [V]) | `map level1 uses 212/256 tiles (tileset level 180 + font 32)` |
| VRAM tiles total | tiles | 384 per VRAM bank (`$8000–$97FF`), so 384 on DMG and 768 on CGB across its two banks; the background and window share one 256-tile addressing mode (LCDC bit 4 picks `$8000` or `$8800`-based), and objects always use the `$8000` mode [V Pan Docs ▸ Tile Data, as fetched for the design check on 2026-11-07; **Revision 2:** was [R] and said "256 addressable at once per layer", check n5; corrected from the draft's "512 + 256" in revision 1] | per scene: resident tilesets + sprites + font, with the shortfall and which tileset to split; a dual-mode ROM's shared tiles must fit the DMG's 384 |
| Sprite tiles | 8×16 pairs | the remainder after backgrounds | `scene Level1: sprites need 96 tiles, 76 left after level + font` |
| Background maps | the two 32×32 maps at `$9800` and `$9C00` [V review, Pan Docs ▸ LCDC bit 3] | one for the background and one for the window, or both as a `double` back buffer with the window's rows at the top of each map and the background below them, offset by SCY (ruled; 04 §7; second check K4) | `scene Play: map well is double (18 rows) + hud bottom 2 = 20 of 32 rows` or `D-DOUBLE-WINDOW-ROWS: map arena is double (28 rows) + hud top 1 + messages rows 4 = 33 > 32` |
| OAM | objects | 40, 10 per line | `pool shots: 8 × 1, pool enemies: 8 × 2, Hero 2 = 26/40; a line can hold 10: enable std.shmup.flicker if the scene can exceed it` |
| Palettes | 4-color sets; on CGB an OBJ slot is a (palette, OBP) pair | 1 BG + 2 OBJ (DMG); 8 + 8 (CGB) | `9 BG palettes needed; 8 available; tiles forcing the 9th: …` (gbcli's check, relayed) |
| ROM | bytes per bank | 16 KB | assets placed per scene; a tileset shared by two scenes is stored once |
| Write queue | bytes per tick | B (measured, R3) | the cut-free redraw sizes per scene |

Over-budget is reported with the smallest change that fits ("drop 3 frames from `boss`, or move `font` to the window's second bank on CGB"), never as a bare number.

## Agent workflow

1. **Write** the PNG (by hand or a script) and the declarations.
2. **`ldh check`** resolves names, counts frames, runs gbcli's conversion and checks, and reports budgets; D-ASSET-* diagnostics point at the tile.
3. **Preview without running:** `ldh assets show hero` prints the frames as text from the *converted* data, so what you see is what the hardware has; `--png out.png` renders a contact sheet at 4× through gbcli's view.
4. **Verify in context:** `ldh run --shot` renders the interpreter's framebuffer; `ldh build && gbcli run … --shot` shows the hardware view; `screen` assertions in tests diff them with masks.

## Risks

R12 (gbcli's conversion isn't callable as a protocol op in time) and the reduced R11 (gbcli's tile counts disagree with `ldh`'s) are in [10-risks-spikes.md](10-risks-spikes.md); R10 (agents authoring `.pix` art) went to the backlog with `.pix`.
