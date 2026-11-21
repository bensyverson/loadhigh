# Spike S11 finding: asset counts across the gbcli seam

> **Correction (2026-11-20, leaf `8XJh4q`):** the spike folders were retired (rulings ▸ Hundred-twenty-second round 7), so the commands below that run code or read data under `spikes/` no longer run on the current tree; check out a commit before 2026-11-20 to rerun them.

2026-11-07, job leaf `zr833c`. Pre-registered in [design/10-risks-spikes.md](design/10-risks-spikes.md) ▸ S11 (risks R11, R12, R21). Design under test: [design/09-assets.md](design/09-assets.md).

**Result: the three measured criteria PASS; the comparison with gbcli's `assets` leaf (`7gGMeZ`) finds four gaps in the handoff shape (R12), which the pre-registered FAIL clause makes Ben's call.** Nothing in the criteria was changed to get this.

## What was run

gbcli `build` (RGBDS 1.0.4, the release binary built 2026-11-07 18:03; `gbcli doctor` passes) on three PNG inputs, then an `ldh`-side prototype under [spikes/s11/](../spikes/s11/) that reads the PNGs and `build`'s output files and computes the same counts and the dedup map independently. Python standard library only, run with `python3 -I`.

**The inputs are synthetic, and the "std font" does not exist yet.** `ldh-std` has no font PNG, so `make_inputs.py` writes a 96-glyph 8×8 sheet (ASCII 32..127, one blank space, 95 pseudo-random 7×7 glyphs, 16 a row). It tests the counting path, not legibility; a real font has more repeated glyph rows and the count would be the same procedure.

| input | file (under `assets/`) | design |
|---|---|---|
| font | `bg/font.png`, 128×48 px | 96 cells, 96 distinct tiles |
| sheet with flips | `sprites/hero.16x16.png`, 4 frames of 16×16 | units A B / mirror of frame 0 / A C / flipY(D) and flipXY(B): 4 distinct 8×16 units, 8 tiles; 16 tiles without flip dedup |
| 212-tile map | `bg/level.png`, 16×14 cells | 224 cells, 212 distinct tiles, of which 6 are x-flipped copies of others |

## Results, by criterion

| criterion | verdict | figures |
|---|---|---|
| gbcli's tile counts equal `ldh`'s on all three | **PASS** | font 96 = 96; map 212 = 212; sheet 8 = 8 (compared three ways each: `images.inc`, `.2bpp` bytes ÷ 16, and the PNG). Map cells 96 / 224 equal the `.tilemap` lengths; decoding every cell through the tilemap reproduces the PNG tile (0 differ). |
| the dedup map yields a correct metasprite table for the flipped sheet, verified by a screenshot | **PASS** | `ldh`'s frame lists (from the PNG alone) equal gbcli's `HeroFrames` exactly: `(0,0,0,0)(0,8,2,0) / (0,0,2,$20)(0,8,0,$20) / (0,0,0,0)(0,8,4,0) / (0,0,6,0)(0,8,2,$60)`. A ROM built by `gbcli build` loads gbcli's `HeroTiles` and draws the table `ldh` emitted (not gbcli's); the screenshot differs from `ldh`'s expected picture in **0 of 23,040 pixels** ([s11-good.png](../spikes/s11/s11-good.png)). Calibration: with the flip bits dropped from the table the ROM's screenshot differs from the correct expectation in **268 pixels** ([s11-dropflips.png](../spikes/s11/s11-dropflips.png)), so the check can see a wrong table. |
| the 257th tile produces gbcli's diagnostic naming the tile | **PASS, with a caveat** | 256 unique tiles builds (`tiles=256`). 257 fails with exit 4: `problem limit=bg_tiles_map severity=error count=257 max=256 tiles=33,15`, message "needs 257 unique tiles; one map addresses 256. 1 of them are used once (listed)", remedy "redraw the tiles used once to match others…". With the 257th tile placed alone in the last cell (33,15), the named tile is exactly it. Caveat: gbcli names the **tiles used once**, not "the 257th by first use"; when all 257 are used once the row says `tiles="0,0 1,0 … (+249 more)"` and `--json` lists all 257, so no single tile is named. For `ldh`'s `D-ASSET-*` this is enough to point at the tile in the typical case and no more. |
| op shape compared with `7gGMeZ`, gaps reported (R12) | **done; four gaps** | below |

Not measured: GBC flip dedup. The installed `gbcli build` has no `--gbc` (Stage 10, `NRCs8I`, is in progress), so the half of part 9's rule that says "flip dedup only in a GBC-only ROM" could not be exercised at all.

## Which gbcli

- `gbcli version`: `gbcli 0.1.0 (SameBoy ea667ad+patches.b0f50798)`.
- Release binary `/Users/ben/git/gbcli/target/release/gbcli`: modified 2026-11-07 18:03:14 (`stat -f %Sm`), the one every measurement used.
- gbcli HEAD: `ref: refs/heads/main`, `refs/heads/main` = `81cf3d2c0d68520331dd802595af356703e51ab2` (read from `.git`, not run). The working tree may hold uncommitted changes that this does not show.
- Binary versus source: `crates/build/src/images/sheet.rs` and `bg.rs` (modified 17:09) predate the binary, and the measured dedup behavior matches them. `crates/protocol/src/images.rs` (modified 18:13) is **newer** than the binary and defines `ImageAsset.tile_indices`, which the binary's `build --json` does not emit: a mismatch, reported under R12 gap 3. Measurements trust the binary; the protocol-type reading is of the source. gbcli did not visibly change during the run.

## What gbcli does today (read from `crates/build/src/images/` and measured)

- **Backgrounds** (`bg.rs`): exact-match dedup only, `rgbgfx -u`, no flips, on every target. The map with 6 flipped copies kept all 212 tiles; folding flips would give 206 (`ldh_assets.py` prints both). So on the DMG the design's rule holds: no flip dedup for backgrounds.
- **Sprite sheets** (`sheet.rs`): 8×16 *units* are deduplicated **with** X, Y and XY flips, first drawn orientation kept, symmetric ties resolved in X, Y, XY order; the frame lists carry `(y, x, tile = 2 × unit, attr = $20/$40/$60)`. `ldh`'s prototype reproduces this rule and agrees on all four frames. The tie-break was not exercised (the test units are asymmetric by construction): a symmetric unit would be the next case.
- **Tile numbers** are relative to the image's own `Tiles` label, not to VRAM. Placement is `ldh-lower`'s (part 9's own table), so part 9's "dedup map (source tile → VRAM index)" should read "→ tile-data index".
- Shade choice is gbcli's (`shades=known palette=dmg_grays` for these inputs). The prototype hardcodes "nearest of four grays", which is right only for this palette; it is a prototype simplification, not a design assumption.

## R12: the op shape `ldh` needs against `7gGMeZ`

`7gGMeZ` (available, blocked by `0racny`, the joint (DMG, GBC) conversion): a server op `assets` and CLI verb, input a project directory or a manifest plus `NamedPalettes` and the target, output "the protocol results from leaf types, the problems, and optionally previews", no rgbasm/rgblink. Criteria: results equal `build`'s, a manifest converts without a project, help/schema/docs list it. That matches part 9's ask on **where and how it is called**. The gaps are in **what the results carry** (the source of the protocol types is newer than the binary, so this reads the source `crates/protocol/src/images.rs`, mtime 18:13, against the binary of 18:03):

1. **No flip in the dedup map.** `ImageAsset.tile_indices` is `Vec<Option<u32>>`: one index per source tile or 8×16 unit, null for a transparent unit. A sheet unit that is a flipped copy needs *(index, flip)*; with only the index, `ldh` cannot emit the object's attribute byte and a metasprite for a mirrored frame is wrong. Today the flip exists only inside the generated `HeroFrames` assembly, not in any protocol type. The S11 prototype worked because it re-derived the flips from the PNG with gbcli's own tie-break, which is the twin logic part 9 forbids. **Proposed:** an entry type `{ index, flip }` for sheets (flip as the OAM attribute bits, `$20`/`$40`), index = the tile number of the unit's top tile (even), pinned in the doc comment (today "its index in the tile data" does not say unit or tile).
2. **No frame object lists in the protocol.** Part 9 gives metasprite layout to `ldh-assets`, so `ldh` could derive objects from `tile_indices` plus the declared frame size, if gap 1 is closed. If instead `ldh` wants gbcli's lists, the types do not have them. Either is fine; the design should pick one. Recommended: `ldh` derives them (single owner of layout) and the S11 prototype's frame-list equality becomes the regression test.
3. **`tile_indices` is not filled yet.** `build/src/images/mod.rs:352` writes `Vec::new()`, and the 18:03 binary's `build --json` has no `tile_indices` key at all (checked: keys are `height kind label preview source tiles width`, and `frames`/`objects` for a sheet). `7gGMeZ`'s first criterion ("results equal what build records") does not say that this field must be non-empty, nor that flips survive `0racny`'s pair dedup.
4. **`assets/tiles/` is not read** (`ImageKind::Tiles` is `unreachable!` in `emit.rs`), and part 9's tilesets "convert on their own, without a map". S11 had to use `assets/bg/` for the map and the font. `7gGMeZ`'s second criterion covers a tiles-only image in a manifest, so this is expected to land with it, but nothing orders it before `ldh`'s need.

Two nearby discrepancies, neither a gap in the op:

- gbcli's [GBC images plan](../../gbcli/project/2026-11-07-gbc-images-plan.md) line 68 says "sheets aren't deduplicated by flips today, and this stage doesn't add it". **That is wrong for the build measured here**: the hero sheet is 8 tiles, 16 without flips, and `sheet.rs` does it deliberately. The danger is the reverse of the plan's intent: `0racny` ("deduplicate on (DMG, GBC) pairs, with no flips") could remove object flip dedup by reading the plan. If it does, `ldh`'s DMG sheet counts and metasprite tables change (R11). Worth a test in gbcli pinning the sheet count with flips (8, not 16).
- The same plan rules **no BG flips in dual mode**, and GBC-only ROMs are in its backlog, so *no gbcli target ever flip-dedups a background*. Part 9's "flip dedup only in a GBC-only ROM" is true but describes a ROM that cannot be built; budgets must use gbcli's counts (212 here), never a flip-folded number from `ldh` (206).

## Changes the design needs (not made here; `project/design/*` is outside this leaf's scope)

- 09-assets ▸ Shared types: say the dedup map entry is *(tile-data index, flip)*, name the index as the unit's top-tile number for objects, replace "VRAM index" with "tile-data index", and state that no gbcli target flip-dedups backgrounds.
- 10-risks-spikes ▸ R12 / S11: record that the handoff shape needs an `{index, flip}` entry (gap 1) as a gbcli ask on `7gGMeZ`, and that R11's DMG sheet counts depend on gbcli keeping object flip dedup through `0racny`.

## Reproduce

Needs gbcli (`GBCLI`, default `/Users/ben/git/gbcli/target/release/gbcli`) and RGBDS on `PATH`; gbcli's `run` may need the Bash sandbox off.

| figure | command |
|---|---|
| everything below, in one run | `python3 -I spikes/s11/run_all.py WORKDIR` (WORKDIR must not exist) |
| the three inputs | `python3 -I spikes/s11/make_inputs.py main PROJECT` after `gbcli new PROJECT`; then `gbcli build PROJECT` (rows `tiles=96`, `tiles=212`, `tiles=8 frames=4`) |
| counts and dedup-map comparison | `python3 -I spikes/s11/ldh_assets.py counts PROJECT` (one `ok`/`DIFF` row each; exit 1 on any `DIFF`) |
| metasprite ROM and screenshot | `python3 -I spikes/s11/ldh_assets.py meta PROJECT PROJECT/src/meta.asm` with `rom_main.asm` as `src/main.asm`; `gbcli build`; `gbcli run … --frames 10`; `gbcli shot out.png --scale 1`; `python3 -I spikes/s11/ldh_assets.py shotcheck PROJECT out.png` (add `--drop-flips` to `meta` and `shotcheck` for the calibration) |
| the 257th tile | `make_inputs.py big256 \| big257 \| all257 DIR`, then `gbcli build DIR` (and `--json`) |
| counts mutation | edit `DEF LEVEL_TILES EQU 212` to 211 in `build/images/images.inc`, rerun `counts`: `DIFF bg level.png tiles (DMG, exact): ldh=212 gbcli=211` and exit 1 (the comparison can fail) |

> **2026-11-08 (leaf `Gk4PRh`): gbcli's `version` and `assets` ops and a build's `tile_map`, exercised (R21, R12).** One command: `python3 -I -B spikes/s11/ops.py WORKDIR` (WORKDIR must not exist; it makes its own `.gbcli/`); exit 0, every check `ok`. gbcli: release binary `/Users/ben/git/gbcli/target/release/gbcli`, modified 2026-11-07 23:49:28 (`stat -f %Sm`); gbcli HEAD at the run `0602eb6` (2026-11-08 22:43), so the binary **predates HEAD by about ten commits** and its own commit is not knowable: `version` carries none.
>
> - **`version`** (CLI `gbcli version --json`, and over `gbcli serve` started with no bundle): `{"gbcli":"0.1.0","protocol":1,"sameboy":"ea667ad79aa28409f034b1fd6da7304e1844750d","patch_set":"b0f507982a8e947c"}`. Exactly 07 ▸ gbcli's `VersionMade { gbcli, protocol, sameboy, patch_set }`, `protocol` 1. Matches the design; `serve` without a bundle answered `version` and `assets`, as 07 says.
> - **`assets`**, by directory over `serve` and by an `AssetManifest` (`images: [{image, file}]`, `palettes: {}`) on the CLI: `AssetsMade { target: "dmg", images, diagnostics }`, each image `{kind, label, source, width, height, tiles, tile_map}`. Matches 09 ▸ Shared types and its Revision 4. There is no `tile_indices` anywhere: it was replaced by `tile_map`, as 09 says.
> - **A build's `tile_map`** (`gbcli build --json`, plus the same check on both `assets` replies). The sheet `hero.16x16.png` holds units A B | xB xA | A C | yD xyB, and `tile_map` = `[{0},{2},{2,x},{0,x},{0},{4},{6},{2,xy}]` with `tiles=8`: each flipped duplicate maps to its kept unit's even top-tile index with the right flip, D (drawn only y-flipped) is kept as drawn, and the font background's 96 entries are `{index}` alone (no flip or palette on a DMG background). The build's label, kind, tiles and tile_map equal the `assets` op's. The build adds `preview` and gives absolute `source`s, where `assets` gives sources relative to the working directory. R12's flip closure is now measured, not only read from source.
> - **Calibration:** with the expected `xy` changed to `y` in a scratch copy of `ops.py`, the three `tile_map` checks FAIL and the run exits 1.
>
> Not covered: `--gbc` (where `palette` is filled) and a sheet's `null` (fully transparent) unit.

## Files

[spikes/s11/pngio.py](../spikes/s11/pngio.py) (PNG reader/writer), [make_inputs.py](../spikes/s11/make_inputs.py), [ldh_assets.py](../spikes/s11/ldh_assets.py) (the `ldh`-side prototype), [rom_main.asm](../spikes/s11/rom_main.asm), [run_all.py](../spikes/s11/run_all.py), [ops.py](../spikes/s11/ops.py) (version, assets and tile_map; 2026-11-08), and the two screenshots.
