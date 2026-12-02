# A pure-Rust art converter (`ldh-art`), held to gbcli

*2026-12-01. Finding and decisions, leaf `DTSe8g` under the player plan ([2026-12-01-interpreter-player-plan.md](2026-12-01-interpreter-player-plan.md)).*

## What it is

`crates/ldh-art` turns a game's PNG bytes and palette declarations into the interpreter's `Art` with no file, process or thread: `ldh_art::convert(&Request)`. It is a core crate (the do-no-I/O test holds it), depends only on `ldh-interp` and `gbcli-protocol`, and builds for `wasm32-unknown-unknown` (`cargo build --target wasm32-unknown-unknown -p ldh-art`, checked 2026-12-01). `ldh_assets::convert_pure(&Plan)` is the native host half: it reads the plan's files and calls it. A browser host can call `ldh_art::convert` directly with uploaded bytes.

## The premise that was wrong

The leaf says the oracle is "rgbgfx's output". It is not: gbcli stopped calling rgbgfx on 2026-11-09 (its `encode.rs`: "rgbgfx 1.0.4 wrote these bytes until then; it is the differential test's oracle only"). `Art` is gbcli's `assets` answer (`ImageAsset`: tile map, frame and object counts, OBP) plus the tile data, with the shade rule, padding and sheet rewrite ldh-assets adds. So the converter ports gbcli's own rules (`crates/build/src/images/`: `shades.rs`, `census.rs`, `derive.rs`, `bg.rs`, `sheet.rs`, `encode.rs`) and is held to the whole `ldh_assets::convert` result through gbcli, not to rgbgfx alone.

## What it matches

Color art in any 8-bit-or-lower PNG, derived to the DMG by the project's shade rule (known palettes, else stretched, pins applied), tilesets and backgrounds (unique tiles in order of first use, map), 8x16 sheets (frames in reading order, flips deduplicated, clear units dropped, padding of 8-high frames), palette bytes and the shade listing. gbcli's limits are errors naming the file (size, partial alpha, more than 3 shades in a sheet, objects a line, tiles, bank). The PNG decoder is in-repo (an inflate and an unfilter, about 650 lines); no dependency was added.

## What it does not read (each refused by file and feature, never converted another way)

- **Pixel text (`.pixels`)**: 8 of the 15 art-bearing games draw some art in it (haiku-platformer, haiku-rogue, haiku-shmup, paint, racer, rogue, shmup, fixtures/band). Only pong, platformer, scroller, sokoban, rpg and the two fixtures/programs sources convert. This is the largest gap for a browser player; see backlog.
- **Fonts** (`.yaff`), **`dmg` override sheets**, interlaced PNGs.

## Held to gbcli

`crates/ldh/tests/it/art_differential.rs`: Pong through gbcli is warm; `prerelease_` tests sweep every game and every PNG in every cut (175 cuts equal, 102 refused by both) and compare a Pong shot's bytes. A mutation of the flip search is caught by the PNG sweep.
