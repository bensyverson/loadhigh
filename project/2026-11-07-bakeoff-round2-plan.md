# Plan: notation bake-off, round 2 (2026-11-07)

Round 1 ([findings](2026-11-07-notation-bakeoff-findings.md)) covered real-time action in five games. Ben asked to add every genre pressure round 1 missed. Round 2 adds four reference games, specified in [bakeoff/specs.md](bakeoff/specs.md) §6–9:

6. **Scrolling platformer**: camera, streaming, banking, persistent map changes, moving platforms.
7. **RPG slice**: menus, data tables, formulas, turn order, saves.
8. **Falling blocks**: a background-tile playfield, frame-exact timing, a 7-bag randomizer, the link cable.
9. **Raster effects**: per-scanline register writes. This is the ceiling probe, where `CANNOT` plus an escape hatch is a valid answer.

Changes from round 1:

- **Primers are at revision 2.** Each fixes a gap round 1 exposed: number types, HUD bands, number text, hitbox anchors, tile queries, tile palettes, cameras, saving, the link cable, register access, and Tick's frame order and block syntax. The details are in [bakeoff/notes/calibration.md](bakeoff/notes/calibration.md). Round-2 inventions are therefore measured against a better baseline, and the two rounds' counts aren't directly comparable.
- **JSON is dropped.** It lost on every measure in round 1, and the decision is easy to reverse.
- **Same method otherwise:** one fresh agent per game writes Tick, Rules, Elm-TS and C from the specs and primers alone, marking INVENTED and CANNOT, and writes a strain report.

Imported 2026-11-07 under the bake-off root (kgo2AN); the tracker is now the live version.

```yaml
tasks:
  - title: Bake-off round 2
    desc: |
      Four more reference games (specs.md §6–9) in Tick, Rules, Elm-TS and C, written by fresh agents from the revision-2 primers. Plan: project/2026-11-07-bakeoff-round2-plan.md.
    children:
      - title: Write round-2 games from primers alone
        ref: r2games
        desc: |
          One fresh agent per game (scroller, rpg, blocks, raster) writes project/bakeoff/<game>/<game>.{tick,rules,ts,c} plus strain.md, from specs.md and primers/ only (not other games or notes). It marks INVENTED and CANNOT inline.
        criteria:
          - sixteen files and four strain reports exist
      - title: Write the round-2 findings
        blockedBy: [r2games]
        desc: |
          Update the bake-off findings with round 2: sizes, inventions, strain, and what the new pressures (streaming, menus/data, background playfield, link, raster) mean for the language design. Edit the findings doc's premise in place if round 2 overturns it.
        criteria:
          - findings updated with reproducible figures
```
