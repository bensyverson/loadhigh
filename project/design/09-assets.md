# LoadHigh: assets

Part of the [LoadHigh design](../2026-11-07-loadhigh-design.md). Added at Ben's request after the first draft. Sources: gbcli's [asset pipeline plan](../../../gbcli/project/2026-11-07-asset-pipeline-plan.md) and [research](../../../gbcli/project/2026-11-07-asset-pipeline-research.md) [V, read for this design], Pan Docs figures marked [R] where quoted from memory.

## The premise

An agent cannot drive Aseprite or hUGETracker. It can write text and PNGs by program. So every asset has a **text-first authoring form** that an agent can write and diff, a **binary form** that artists and tools produce (PNG, `.uge`), and one conversion path (gbcli's) from either to hardware data. LoadHigh adds the *typed names* that bind assets into a program and the *budgets in the author's units*.

## Authoring forms

| asset | agent form (text) | artist form | notes |
|---|---|---|---|
| Sprite sheet | `.pix` text: one character per pixel, 4 shades (`.` transparent, `1 2 3`), frames separated by a blank line and named by a header line `frame run1`; a sheet declares `size 16x16` | PNG sheet, frames left to right, declared size | `.pix` ↔ PNG round-trips through `ldh assets export/import`; both yield identical tiles |
| Tileset | `.pix` with `tile wall`, `tile floor` headers, 8×8 or `cell 16` (2×2 tiles) | PNG strip | tile *kinds* are named here; properties are in the `.ldh` |
| Picture (title screen, portrait) | PNG only | PNG | agents produce these by program (a Python script writing PNG is fine); text form would be 160×144 characters |
| Map | `.ldh` text literal with legend and `{c*n}` (every bake-off notation did this) | Tiled/LDtk `.json` export | edition 1 imports Tiled's CSV layer + a legend file; LDtk later (backlog) |
| Palette (GBC) | `palette red (white, lightgray, darkgray, red)` in `.ldh`; colors are 15-bit `#rgb` or the named 16 | from the PNG's colors via `rgbgfx -p` | DMG ignores palettes: 4 shades from lightness (gbcli's rule) |
| Font | `.pix` 8×8 glyphs with `glyph 'A'` headers | PNG | the built-in font is a `.pix` in `ldh-std` |
| Music | hUGETracker song as gbcli's tracker-grid text (`gbcli song`, `gbcli help music`) | `.uge` from hUGETracker | gbcli owns both and the `.asm` emitter |
| Sfx | a `.sfx` text of register-level steps (`ch1 duty 50% env 15 down 2 sweep…`) or a short tracker-grid pattern on one channel | the same text | gbcli's music crate owns the format; `ldh` references by name |

**Why `.pix` and not only PNG:** an agent editing art needs to see and change pixels as text; a 16×16 frame is 16 lines of 16 characters, ~70 tokens. It is also a lint target (a 5th shade is an error at the right line). The format is deliberately trivial; it is not a sprite editor. Whether agents can draw *usable* art this way is risk R10 and spike S10's question; the fallback is PNGs produced by scripts, which is how the bake-off's "art by name" would be produced today.

## The pipeline and the gbcli boundary

| step | owner | why |
|---|---|---|
| `.pix` ↔ PNG, metasprite layout, animation tables, tile-kind properties, palette *assignment* to kinds, name resolution, did-you-mean | `ldh-assets` | these are language-level: typed handles the checker needs |
| PNG → 2bpp tiles, dedup (with flips on CGB), tilemaps, attribute maps, palette *extraction*, hardware-limit checks (`bg_tiles_map`, `vram_tiles`, `dmg_palette`, `tile_colors`, `cgb_palettes`, `obj_no_transparency`, `obj_pair_8x16`) with remedies, previews rendered from converted data | gbcli (`build` conventions over `rgbgfx`; its research ▸ (a)) | gbcli already owns `rgbgfx` by convention, its wording and the view crate |
| `.uge` ↔ text, song → `.asm`, hUGEDriver vendoring, audio verification (`--audio-log`, `--piano`, `--wav`) | gbcli (`music` crate) | built there already |
| ROM placement of asset data (which bank, which scene shares it), VRAM *allocation* per scene (which tiles are resident when), OAM budgets per pool, write-queue budgets | `ldh-lower` | they depend on scenes and pools, which gbcli can't see |

**Shared types across the seam.** `ldh` calls gbcli's asset conversion through the protocol (`build` with an asset manifest, or a dedicated `assets` op once gbcli adds one) and consumes its typed results: the converted tileset's tile count, the dedup map (source tile → VRAM index), palettes, the check results with their codes. Those structs live in gbcli's `protocol` crate and `ldh-assets` imports them; `ldh` defines no twin. What `ldh` *sends* is a manifest of files and options; gbcli defines that struct too (it's its input). **Decision for gbcli:** its `assets-images` leaf should expose conversion as a protocol op returning the dedup map and tile indices, not only as a side effect of `build`; `ldh` needs the indices to emit metasprite tables. This is an ask on gbcli recorded in [11-open-questions.md](11-open-questions.md).

## How the language references assets

```ldh
sprite hero 16x16 from "assets/sprites/hero.pix" (idle, run1, run2, jump, hurt) {
  run:  [run1, run2] every 8
  hurt: [hurt, idle] every 4
}
tiles level from "assets/tiles/level.pix" wall floor coin spike ledge water
tileprops { solid: [wall, floor], oneway: [ledge], hazard: [spike, water], pickup: [coin] }
animtiles water (water1, water2, water3, water4) every 16
tilepal wall brown, floor green, water blue       // GBC only
palette brown (#fff, #ca8, #864, #000)
picture title_pic 160x144 from "assets/pictures/title.png"
song overworld from "assets/music/overworld.uge"
sfx jump coin hurt from "assets/sfx/game.sfx"
```

- **Handles are compile-time types** (`sprite`, `tiles`, `palette`, `sfx`, `song`, `picture`, `map`, `font`). Frames are scoped to their sprite; inside an actor with `sprite hero`, `frame = run1` resolves to `hero.run1`; anywhere else `hero.run1`. A misspelled name is D-UNKNOWN-FRAME with the nearest names ([08-diagnostics.md](08-diagnostics.md)). `from` is optional: without it the file is `assets/<kind>/<name>.(pix|png)` by convention, and a missing file is D-ASSET-MISSING naming the path it looked for.
- **Frame names come from the declaration, not the file**: the file's frame count must match (D-ASSET-FRAME-COUNT: "hero.pix has 4 frames; the declaration names 5").
- **Animations** are data on the sprite: `anim run` sets `frame` from the cycle each tick while `self.anim == run`; `anim none` stops. The runtime owns the counter per actor (2 bytes per slot).
- **Metasprites**: a 16×16 frame is 2 hardware objects in 8×16 mode; a `24x8` lift is 3; the compiler derives the object list and its `flip` mirroring from the declared size, so `flip` on a 32×32 boss works without author tables. Sizes allowed: any multiple of 8 wide, 8 or 16 tall per row, rows stacked.
- **Tile-kind properties** are data (`tileprops`), read by kernels (`solid`, `oneway`, `hazard`, `pickup`) and by the author (`tiles_under(self, level) has hazard`). Kinds are an enum per tileset; the checker rejects a kind from another tileset in a map's legend.
- **Palettes** (GBC): `tilepal` maps kinds to palettes; sprites take `pal` per actor; `palette` names a 4-color set. DMG builds drop them (the checker still validates). A `both` build carries both and selects at boot.

## Budgets, in the author's units

Reported by `ldh budget --vram` and `--oam` at check time, from declarations and gbcli's dedup counts; measured by gbcli at run time.

| budget | unit | limit [R Pan Docs unless noted] | report |
|---|---|---|---|
| Background tiles per map | unique 8×8 tiles after dedup | 256 addressable (gbcli research [V]) | `map level1 uses 212/256 tiles (tileset level 180 + font 32)` |
| VRAM tiles total | tiles | 384 DMG; 512 + 256 CGB banked [V gbcli research] | per scene: resident tilesets + sprites + font, with the shortfall and which tileset to split |
| Sprite tiles | 8×16 pairs | the remainder after backgrounds | `scene Level1: sprites need 96 tiles, 76 left after level + font` |
| OAM | objects | 40, 10 per line | `pool shots: 8 × 1, pool enemies: 8 × 2, Hero 2 = 26/40; a line can hold 10: enable std.shmup.flicker if the scene can exceed it` |
| Palettes | 4-color sets | 1 BG + 2 OBJ (DMG); 8 + 8 (CGB) | `9 BG palettes needed; 8 available; tiles forcing the 9th: …` (gbcli's check, relayed) |
| ROM | bytes per bank | 16 KB | assets placed per scene; a tileset shared by two scenes is stored once |
| Write queue | bytes per tick | B (measured, R3) | the cut-free redraw sizes per scene |

Over-budget is reported with the smallest change that fits ("drop 3 frames from `boss`, or move `font` to the window's second bank on CGB"), never as a bare number.

## Agent workflow

1. **Write** `.pix` (or a script that writes a PNG) and the declarations.
2. **`ldh check`** resolves names, counts frames, runs gbcli's conversion and checks, and reports budgets; D-ASSET-* diagnostics point at the pixel row or tile.
3. **Preview without running:** `ldh assets show hero` prints the frames as text (the `.pix` form, from the *converted* data, so what you see is what the hardware has), `--png out.png` renders a contact sheet at 4× through gbcli's view, and `--dmg`/`--gbc` previews either target's shading.
4. **Verify in context:** `ldh run --shot` renders the logical view; `ldh build && gbcli run … --shot` shows the hardware view; `screen` assertions in tests diff them with masks.
5. **DMG vs GBC variants:** one source, two renderings. `palette` and `tilepal` are GBC data; DMG shading is derived by lightness (gbcli's rule). When an artist wants different DMG art, `sprite hero … from "hero.pix" dmg "hero_dmg.pix"` names a second file with the same frames (checked).

## Risks added to the register

R10 (agents can't author usable art as `.pix`), R11 (the pipeline doesn't round-trip: `.pix` → PNG → tiles → preview disagrees with the source), R12 (gbcli's conversion isn't callable as a protocol op in time). Spikes S10–S11 in [10-risks-spikes.md](10-risks-spikes.md).
