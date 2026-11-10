# Proposal: tiles that arrive during a seamless change, and sprites with parts (2026-11-10)

Ben ruled both directions on 2026-11-10 (rulings ▸ Thirty-seventh round; open questions 91 and 92): the music app's option screens are scenes reached by a seamless change that brings their tiles in while the song plays, and a creature's flair is a swap of tiles by parts. This is the integrator's proposal for the surface and the rules of each. **Applied to the design parts on 2026-11-10 (04 §7, with 02, 03, 05, 07, 08 and 09; leaf `0S6hAm`), which are now the normative text; the grammar and parser follow in leaf `WjOBei`. Ben left the spellings to the integrator on 2026-11-10 (rulings ▸ Thirty-seventh round 3), so they stand as written (▸ For Ben).** Leaf `uBdrg8`; the count that led here is [spike S13](2026-11-10-spike-s13-tile-census.md). Every cost below is arithmetic from 04 §7's figures (B = 170, E = 5), not a measurement.

> **Corrected 2026-11-10 by [spike S14](2026-11-10-spike-s14-streaming.md), which built and measured both.** Both mechanisms work and the song is untouched. The arithmetic below was wrong in five places: a screen's time left out its map (Song Options took 40 frames for 226 tiles, not 27 for 150); a trick is 14 tiles, not 6 to 10; a creature's versions are about 4.4 KB, not 2.4, because a hat's brim and the eyewear share tiles, so fourteen are about 62 KB; the static share k would leave the band view 3 tiles a tick, so streaming takes what each tick leaves instead; and three shifts do not define `fade 4`. 04 §7 has the corrected rules and figures.

Both mechanisms are one runtime service seen twice: **tile data copied from ROM to video memory through the write queue, a few tiles a tick, with a flag that says when it has landed.** `animtiles` already does this on a timer; here a scene change or the program asks for it.

## 1. Tiles under `goto … seamless`

**Today.** 04 §7 ▸ Scene start says a seamless change sends the new scene's first-tick writes through the normal budget. It does not say what happens to tile data the new scene needs and the old one did not hold.

**The rule.** At a seamless change the compiler knows both scenes' tiles. Those they share keep their slots, so they are not copied (the rolls' cells and the fonts in the music app). The rest are **streamed**: from the new scene's first tick the runtime queues them at the scene's share, k = ⌊(B − W) ÷ 21⌋ tiles a tick, where W is the scene's worst other writes in a tick. This is the canvas's trickle rule (05-kernel-draw.md ▸ How pixels reach the screen) and variable text's. The new scene's first-tick map writes follow the tiles in the queue. Background tiles and sprite tiles stream alike.

**Ticks never stop.** The `goto`'s tick is the old scene's last and the next tick is the new scene's first, as 04 §3 has it for `seamless`. Top-level `var`s live through the change, so a song and its player do, and the new scene's `every frame` calls `sequencer.step` on the very next tick.

**`loading`.** A scene has a read-only `bool`, `loading`, true from its first tick until its streamed tiles and its first tick's writes have reached the screen. `wait until !loading` holds a script; a handler can test it to ignore buttons.

**The fade.** Streaming in view shows tiles changing under the old map. So the change takes a fade, spelled as the cut's is: **`goto X seamless fade N`**. The old scene runs N more ticks while the palettes step to blank; the scene changes; the new scene runs, blank, while it is `loading`; then the palettes step back over N ticks. Unlike `cut fade`, no owner is suspended at any point and the display is never off: this fade is register writes only. On the `dmg` target the steps are the three shifts of BGP, OBP0 and OBP1.

**Cost.** 150 tiles are 19 ticks at k = 8 [I: ⌈150 ÷ 8⌉], so with `fade 4` a screen arrives in about 27 ticks, under half a second. `ldh budget --writes` prints, for each seamless change, the tiles streamed and the ticks they take.

**Diagnostics.** W-SEAMLESS-STREAMS: a seamless change with tiles to stream and no `fade` (`goto Options seamless at :88 streams 150 tiles over 19 ticks in view; add fade N`). The existing over-B rules are untouched, since streaming is budgeted by construction.

**The music app with it.** One scene, `Stage`, holds the band view and the creature view as modes (163 of 256 background tiles, S13). `Chooser`, `Options` and `Flair` are scenes. The song and player are top-level `var`s, and each scene's `every frame` steps the player.

## 2. Sprites with parts

**The idea is Ben's:** some of a sprite's tiles hold the hat and others the eyes, and a change swaps only those tiles from versions kept in ROM.

**The declaration.** A sprite may declare parts after its frames. Each part is a list of variants:

    sprite lead 32x32 from "pulse.png" (rest, sing, change)
      part who (froggy, amelia, sophia, breadcat, huggy, zoey)
      part hat (bare, narrow, half, wide)
      part trick (plain, arp, echo, swing, bend, sync)

A **look** is one variant of every part. The sprite shows one look at a time, in all its frames, and starts in the first variant of each.

**The creature is a part too.** The lineup is chosen as the program runs, and fourteen creatures in three poses are 672 tiles, far over what sprites can hold. So the music app has four sprites, one a row of the band, and who stands in the row is its first part. This was not in the ruling's wording; it is the same mechanism and the app does not work without it.

**What the build stores.** For every tile of every frame, the converter finds which parts draw in it and stores one version for each combination of those parts' variants. A tile only the hat touches has four versions; a tile the hat and the creature both touch has 24. Tiles where nothing but `who` draws, most of them, have six. Art that overlaps costs ROM and nothing else; `ldh budget` prints each parted sprite's ROM bytes and names the tiles with the most versions. By arithmetic a creature is about 150 tiles, 2.4 KB, and fourteen are about 34 KB [I: 48 tiles of poses, about 16 for hats, 36 for tricks, 48 where both draw; unmeasured].

**Each creature gets its own hats and eyewear** (Ben, 2026-11-10: "each character could get a different hat type, different eyewear"). It costs nothing more: a hat's tiles are stored for each creature anyway, because they share tiles with its ears and head. The integrator's suggestion is to keep the one feature that teaches, the crown's width for the pulse's width (rulings ▸ Thirty-sixth round 30), inside each creature's own style.

**Changing a look.** A part is a field of the sprite, assigned like any other: `lead.hat = .narrow`. The write is proc-level, like `settile`. The runtime queues the tiles whose version changed, at the same share k as above, and `lead.pending` is true until they land. A hat or a trick is about 6 to 10 tiles, one or two ticks; a new creature is all 48 of the row's tiles, 6 ticks, which the Flair scene shows happening and a seamless change hides.

**Frames stay frames.** The three mouth poses are frames, all resident, switched by the object table at no write cost, because the four creatures change pose on the same tick. Parts are for what changes rarely.

**Rules.**

- A parted sprite's tiles have slots of their own, never shared through the converter's dedup, as an `animtiles` base's are (04 §7): 48 tiles for a 32 × 32 sprite in three poses, 192 for the band.
- The look belongs to the sprite, not to an actor. Two actors showing one parted sprite show one look (W-PARTS-SHARED when a scene can hold two).
- A part's variants are an enum the declaration names, `lead.hat` being of type `lead.Hat`; a song that stores a hat as a number converts it the way any enum is made from a number.
- Both executors copy the same bytes on the same ticks, so the trace compares a parted sprite's look and `pending` like any state.

**Where the art comes from** is the least settled piece. Proposed: the sheet is a grid, the first part's variants down and the frames across, so `pulse.png` is six rows of three poses. Every later part has a sheet of its own, `part hat from "pulse-hats.png"`, the first part's variants down and its own variants across, drawn over every frame; a pixel it paints replaces the creature's, and a clear pixel leaves it. A part that must differ by pose (a bow tie under a moving mouth) needs a third dimension, which this does not have.

## What neither does

- No canvas is involved; the drawing app's canvas is unchanged.
- A sprite's pixels still cannot be drawn by the program. Parts choose among pictures made at build time.
- Streaming does not make a scene's tiles unlimited: 256 background tiles at a time, still.

## Where it would land

| part | gains |
|---|---|
| 02 and `scripts/ldh.lark` | `goto X seamless fade N`; `part NAME (variants)` with an optional `from` after a sprite's frames |
| 03 | the scene's `loading`; a sprite's part fields, their enum types and `pending` |
| 04 §7 | tile data under `seamless`; the seamless fade; parts: looks, the copy, slots, the share |
| 05 ▸ The services | one streaming routine under `animtiles`, scene changes and parts |
| 06, 07 | VRAM slots agreed between scenes joined by a seamless change; `ldh budget`'s lines |
| 08 | W-SEAMLESS-STREAMS, W-PARTS-SHARED, and errors for a part's sheet of the wrong size |
| 09 | the sheets' layout; what gbcli's converter returns for a parted sprite |
| 05-kernel-sequencer.md | the example as four scenes; `dress` sets the row's sprite parts |

## For Ben

Settled 2026-11-10 (rulings ▸ Thirty-seventh round 3). Ben: "You'll know better than me the best syntax decisions. 1 reads fine to me."

1. **`goto X seamless fade N`**, and `loading` as the scene's flag.
2. **`part NAME (variants)`** on a sprite, set by assignment (`lead.hat = .narrow`), with **the creature as the first part** of each row's sprite. Ben asked whether a hat could be a separate actor drawn on top. Not here: four creatures use 32 of the 40 objects and put 8 on a line when one bops (spike S12), so a hat and an accessory of two objects each need 48 and pass the ten-a-line limit, unless every creature is drawn at most 24 pixels wide.
3. **The sheets' layout** as above; a part that differs by pose waits for the art.

Next: apply to the parts and the grammar, then a ROM that measures a screen change and a change of flair on a DMG.
