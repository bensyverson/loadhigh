# The example games: plan for the developer-experience test (leaf TLRpK3)

Written 2026-11-23 (session 87) from Ben's rulings the same day (rulings ▸ Hundred-twenty-ninth round). Each game is built by a fresh agent working as any LoadHigh user would: from `ldh`, `ldh help` and the README, never the toolchain's source or the design docs. Each agent files three separate dated reports in `project/`: (1) the CLI and help text, (2) tooling and assets (gbcli, art), (3) the language (papercuts, requests, limits), and says where it wrote a script (Python or otherwise) and why the tools could not do it.

## The games

| Game | Shows what GB Studio can't | Kernels it uses | Built today? |
|---|---|---|---|
| **Rogue**, an open world: a generated floor that streams, a boss in a lair scene | a world too big to hold, replayable from a seed; a three-cell boss drawn on the background; wipes between lair and world | `std.grid`, `std.bigsprite`, `std.wipes`, `reseed`, tile animation, ram-map streaming | all but ram-map streaming (leaf `MbIu2X`), which the open world needs first |
| **Racer** | per-scanline road and sky effects | the racer kernel (05-kernel-racer.md), raster `scroll.x` bands, `show` | the kernel is designed; `show` is built in part |
| **Shmup** | dozens of live actors and bullets inside the tick budget | the shmup kernel (05-kernel-shmup.md) | designed; built in part |
| **Paint toy**, Kid Pix style: stamps and lettering, not freehand | pixel drawing on the Game Boy | the canvas, `std.draw`, `stamp`, text and fonts | canvas built on both executors; `stamp` is not (leaf `bclJUH`: the cartridge routine and how the interpreter gets sprite sheets) |
| **Raycaster**, the kernel-design task | a first-person 3D view | the agent designs and writes the kernel itself, to test "a kernel is a module anyone can write" | nothing to build first |

The music apps (the creature app and a second, std.sequencer one) are their own DX runs (rulings ▸ Eighty-sixth round 9).

## Constraints the briefs carry

- **Rogue's boss lives in a lair scene.** `std.bigsprite` requires a map that is not streamed (05-kernel-rogue.md ▸ Gaps, RG-6), so the open world streams and the boss fight is a separate, non-streamed scene entered through a wipe.
- **Rogue's world is procedural** (Ben, 2026-11-23): generated from a seed with `reseed` into a `ram` map as large as RAM allows (64x64 cells is 4 KB), streamed with the camera; a save keeps the seed. The lair is a small hand-made scene.
- **Shmup's background is clean:** plain, high contrast in the four DMG shades (gray on gray is hard to read). The agent checks it with `ldh run --shot` and says so in its report.
- **Paint toy is stamp- and lettering-oriented** because a D-pad is poor for freehand drawing. Lettering (`std.draw`, text, fonts) is built, so a lettering-first version can run while `stamp` is built.
- **Edition 1 tools only:** Opus-class agents first. A Sonnet-class second pass is its own run with its own three reports, to compare the two classes; whether it repeats these games or uses others is open.

## Order

1. Shmup and Rogue (the floor generation and lair first; the open world once `MbIu2X` lands).
2. Racer.
3. Raycaster, in parallel with any of them (it needs nothing built).
4. Paint toy last, after `stamp`.

## Open

- Whether the Sonnet-class pass repeats these games.
- The raycaster's brief (what the kernel must offer, a frame budget) is written with it.
