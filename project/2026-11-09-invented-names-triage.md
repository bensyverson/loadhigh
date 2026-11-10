# The S4 corpus's invented names: recommendations (2026-11-09)

Leaf `MtMvWz`; rulings ▸ Twenty-fourth round 2 ("take invented items as clues for what the standard library should include, but let's be thoughtful about inclusions; it could also just be a gap in our help/documentation"). The S4 corpus uses six names that no design part declares, at its marked gaps (S4 transcription finding, gaps G4, G43, G49, G51). `ldh-check` accepts all six as provisional built-ins (`crates/ldh-check/src/builtins.rs`) until each is ruled.

Each name falls into one of three classes: (a) a `std` declaration, (b) an existing spelling the agent missed, which becomes an `ldh help` topic or recipe (input to leaf `9fpFn0`), or (c) a corpus edit. **None of the six is (b).** Four are real gaps in the design. The corpus agent invented a name because no form existed, not because it couldn't find one.

**Status: accepted as recommended on 2026-11-09 (rulings ▸ Twenty-sixth round 2); applied 2026-11-10 by leaf `MtMvWz`** ([11-open-questions.md](design/11-open-questions.md) ▸ 19 lists where each landed, and questions 121 to 124 what applying it found).

> **Corrections (2026-11-10, leaf `MtMvWz`).** (1) "`angle_of(b) - angle_of(a)` with `u8` wrapping" is not what the language does: subtracting two `u8`s widens to `i16` (04 §6), so the difference is written `(angle_of(b) - angle_of(a)) as! u8`. (2) A later ruling settled the "new code" for two settings on one target: several bands may move one target where their lines do not overlap, and only a shared line is the error, D-RASTER-TARGET-TWICE (rulings ▸ Thirty-third round 4, question 70); that is what was built. (3) The corpus's H3 threshold was `22`, in no stated unit; in 256ths of a turn the spec's 360°/16 is `16`, and the corpus's `heading_error` now gives the angle either way round.

| name | gap | class | recommendation |
|---|---|---|---|
| `use_raster(road)` | G51 | language (scene setting) | `raster road` as a scene setting, like `map level1` |
| `set_bgp(0x1B)` | G4 | language | `bg.pal = NAME`, a background palette lvalue (decision below) |
| `rotate(v, rad)` | G43 | std | `rotated(v: vel2, by: u8) -> vel2`, angles in 256ths of a turn |
| `angle_between(a, b)` | G43 | std + corpus | `angle_of(v: vel2) -> u8`; the corpus writes `angle_of(b) - angle_of(a)` |
| `scx_on_line(120)` | G49 | test observable | `scroll_x_at(line)` / `scroll_y_at(line)`, test-only, target-neutral |
| `stat.mode3_writes` | G49 | corpus edit | drop test Q3; the guarantee belongs to the toolchain, not to a game's test |

## `use_raster` → `raster NAME` as a scene setting

Bands are declared at the top level (`raster road scroll.x { … }`, 04 §7), and 05 says the STAT handler runs "a per-scene schedule". But nothing says which scene runs which band. That is G51, and the portability audit's B7 flagged it too. A scene already picks its top-level map with a scene setting (`map level1`, grammar `scene_decl`). The same shape fits bands: `raster road` inside a scene's body selects a band declared at the top level. Several scenes can share one band, and the compiler knows each scene's schedule statically, which it needs for the STAT table and the budget check. A scene with no `raster` setting has no bands. A run-time `use_raster(...)` call would make the schedule dynamic, and nothing in the nine games switches bands mid-scene. **Cost:** a fourth `scene_decl` alternative in the grammar and both checkers. Selecting the setting inside an actor is already covered by D-SCENE-SETTING-IN-ACTOR. A scene that names two `raster` settings driving the same target needs a new code, or a reuse of the duplicate-setting code if one exists. `raster` is already reserved.

## `set_bgp` → a background palette lvalue

The RPG's battle transition inverts the background three times (G4). The design has a per-actor `pal` (09: "how a palette swap, a hit flash or a team color works") and per-kind `tilepal`, but no way to change the background's palette at run time. `fade` steps the palette shadows internally. `flash` is a contextual keyword with no production. `set_bgp(0x1B)` is a Game Boy register write, which the portability rules forbid outside `std.hw.gb.reg`. **Options:**

1. **`bg.pal = inverted`** (recommended): an lvalue taking a declared `palette`, mirroring the actor's `pal`. On DMG a `palette` names four shades, so it maps to BGP; on GBC it is the background palettes. Its meaning is a palette-shadow write applied at VBlank, the same path `fade` uses. **Open sub-question:** 01 says declared palettes are "validated, ignored on DMG". This option needs a DMG palette to count as a shade map. That is a small change to 01/09 and to how gbcli receives palettes.
2. **`flash N`**: give the contextual keyword a production that inverts for N ticks. It is narrower and needs no palette change, but it only covers inversion.
3. **Corpus edit only**: write the transition with `use std.hw.gb.reg` and `reg.bgp = 0x1B`, which is legal today with W-RAW-REGISTER. That is honest, but it makes a common effect warn.

## `rotate` and `angle_between` → `rotated` and `angle_of`, in 256ths of a turn

`aim(from, to, speed, dirs)` is already defined by a 256-entry `atan2` table and the 256-scaled `SIN` table (frame semantics; 04 §6). So the runtime already measures angles in 256ths of a turn (binary angles, where a `u8` wraps exactly at a full turn). That gives two `fn`s at almost no cost:

- `angle_of(v: vel2) -> u8`: the `atan2` lookup `aim` already does.
- `rotated(v: vel2, by: u8) -> vel2`: four `fx` products against `SIN`/`COS`, floored like every `fx` product (04 §6).

`angle_between(a, b)` is then `angle_of(b) - angle_of(a)` with `u8` wrapping, one expression in the corpus; it doesn't earn a name. The corpus's `SPREAD: fx = 0.349` (radians) becomes `SPREAD: u8 = 14` (20° ≈ 14.2/256 of a turn). **Naming:** `rotate` is taken by a user `proc` in `blocks.ldh` (piece rotation), so a global `rotate` would shadow-collide in the corpus itself. `rotated` (a value, not an action) and `angle_of` avoid that, and read as what they return. Both go in 05 beside `aim` with their cost, and the `ldh-check` built-ins get real signatures.

## `scx_on_line` → `scroll_x_at(line)`, test-only

Raster test Q2/Q4 checks that the scroll on one line equals the band's value. The interpreter can compute that from the band, and the ROM side can read it through gbcli's raster trace. So it is a fair test observable, but `scx` is a register name. The portability audit put it in `std.hw.gb` (class c). It is better neutral, because bands are neutral: `scroll_x_at(line: u8) -> u8` and `scroll_y_at`, legal only in `test` blocks (like `shown` and `played`), are the observable forms of `scroll.x`/`scroll.y`.

## `stat.mode3_writes` → drop the test

Q3 ("no SCX write lands during mode 3") is a timing property of the compiler's STAT handler. The interpreter cannot observe it, so a game test that states it can only fail on ROM. It belongs to the toolchain: S3(c)'s measured worst case, the budget check (05 ▸ Raster bands) and the oracle harness's raster comparison. **Corpus edit:** delete Q3 from `raster.ldh`, with a comment naming where the guarantee lives.

## What `ldh help` gets from this (input to `9fpFn0`)

None of the six was a missed spelling, so this triage adds no help topics on its own. But four of the six gaps sit where a game designer would look for a recipe: a raster effect per scene, a screen flash, aiming and spreading bullets, and testing a raster effect. Those make good first recipes once the forms are ruled.
