# A pure-Rust art converter (`ldh-art`), held to gbcli

*2026-12-01. Finding and decisions, leaf `DTSe8g` under the player plan ([2026-12-01-interpreter-player-plan.md](2026-12-01-interpreter-player-plan.md)).*

## What it is

`crates/ldh-art` turns a game's PNG bytes and palette declarations into the interpreter's `Art` with no file, process or thread: `ldh_art::convert(&Request)`. It is a core crate (the do-no-I/O test holds it), depends only on `ldh-interp` and `gbcli-protocol`, and builds for `wasm32-unknown-unknown` (`cargo build --target wasm32-unknown-unknown -p ldh-art`, checked 2026-12-01). `ldh_assets::convert_pure(&Plan)` is the native host half: it reads the plan's files and calls it. A browser host can call `ldh_art::convert` directly with uploaded bytes.

## The premise that was wrong

The leaf says the oracle is "rgbgfx's output". It is not: gbcli stopped calling rgbgfx on 2026-11-09 (its `encode.rs`: "rgbgfx 1.0.4 wrote these bytes until then; it is the differential test's oracle only"). `Art` is gbcli's `assets` answer (`ImageAsset`: tile map, frame and object counts, OBP) plus the tile data, with the shade rule, padding and sheet rewrite ldh-assets adds. So the converter ports gbcli's own rules (`crates/build/src/images/`: `shades.rs`, `census.rs`, `derive.rs`, `bg.rs`, `sheet.rs`, `encode.rs`) and is held to the whole `ldh_assets::convert` result through gbcli, not to rgbgfx alone.

## What it matches

Color art in any 8-bit-or-lower PNG, derived to the DMG by the project's shade rule (known palettes, else stretched, pins applied), tilesets and backgrounds (unique tiles in order of first use, map), 8x16 sheets (frames in reading order, flips deduplicated, clear units dropped, padding of 8-high frames), palette bytes and the shade listing. gbcli's limits are errors naming the file (size, partial alpha, more than 3 shades in a sheet, objects a line, tiles, bank). The PNG decoder is in-repo (an inflate and an unfilter, about 650 lines); no dependency was added.

> **Corrected 2026-12-01 (leaf `808MKM`):** pixel text and `dmg` override sheets are now read, and no longer refused. Pixel text goes through gbcli's std-only `gbcli-pixeltext` (pinned by rev beside `gbcli-protocol`, no port); a file is pixel text when it is named `.pixels` or starts `format `, as gbcli decides, a PNG signature winning. A `dmg` sheet replaces the color sheet on the DMG: both shape the shade rule, only the override is art (`Shading::drawing`), and gbcli's size, alpha and clear-where-clear checks apply. The plan moved out of `ldh-assets` into `crates/ldh-plan` (a core crate; `ldh_plan::request(&Plan, read)` makes the `ldh_art::Request` from the bytes a host holds), and both build for `wasm32-unknown-unknown`. The game sweep now refuses only `shmup` and `adventure`, for their fonts. No example declares a `dmg` sheet, so `art_differential.rs` holds them to gbcli with synthetic files. **Finding, not fixed:** ldh-assets' padding goes through gbcli's `pixels` op, which knows no palettes, so a padded pixel-text sheet that names a palette entry (`color r p 2`) is refused on the gbcli path (`ldh build`) and read by ldh-art; the differential test pins that gap.

## What it did not read at the time (each refused by file and feature, never converted another way)

- **Pixel text (`.pixels`)**: 8 of the 15 art-bearing games draw some art in it (haiku-platformer, haiku-rogue, haiku-shmup, paint, racer, rogue, shmup, fixtures/band). Only pong, platformer, scroller, sokoban, rpg and the two fixtures/programs sources convert. This is the largest gap for a browser player; see backlog.
- **Fonts** (`.yaff`), **`dmg` override sheets**, interlaced PNGs.

> **Corrected 2026-12-01 (leaf `PpYKf3`):** fonts are read too. `ldh-art` takes each `.yaff` through gbcli's `gbcli-font` (pinned at the same rev; wasm-clean since gbcli's `gbcli-image` split) and shapes it as `assets` answers a request that names no glyphs: every glyph in file order, drawn, label from the file stem, `fixed` from the font. `Request` gained `fonts: Vec<FontIn>` and `ArtError` a `Font` variant; `ldh_plan::request` no longer refuses a font. The game sweep refuses no game (adventure and shmup convert equal to gbcli), and `prerelease_font_edge_cases_convert_as_gbcli_does` holds empty, 300-glyph, non-UTF-8, short-row, over-wide, over-tall, repeated-key and bad-key fonts to gbcli's verdict. Only interlaced PNGs remain refused. `gbcli-font` brings `png` and `flate2` into the tree through `gbcli-image` (checked with `cargo tree -p ldh-art`); `cargo build --target wasm32-unknown-unknown -p ldh-art -p ldh-plan` still builds.

## Held to gbcli

`crates/ldh/tests/it/art_differential.rs`: Pong through gbcli is warm; `prerelease_` tests sweep every game and every PNG in every cut (175 cuts equal, 102 refused by both) and compare a Pong shot's bytes. A mutation of the flip search is caught by the PNG sweep.
