# A sprite part's shift: the syntax, and what it costs Stuffie Shuffle (2026-12-01, leaf `oKMkVI`)

Rulings ▸ Ninetieth round 1 asked for a later part's per-frame pixel offset. This records the design the leaf built (the rule itself is 04 §7 ▸ Sprite parts ▸ Shifts, Revision 2131) and measures what it costs the one customer.

## The data decides the syntax

The Stuffie Shuffle creatures' `art/NAME-shifts.json` (froggy, huggy, sophia, zoey) says the offset depends on four things:

| depends on | example |
|---|---|
| who is worn (the first part's variant) | froggy's hats rise 5 pixels in `sing`; huggy's hats never move |
| the pose (the frame) | `rest` 0, `sing` -5, `change` -3 |
| which part | huggy's hats stay, its tricks rise 3 |
| for a trick, which one | `tricks_fixed`: a bowtie stays put |

Options weighed: (a) one offset per part per frame, as the ruling first said (cannot say who); (b) a key of any earlier part's variant (a middle part would join the mask of every slot the shift touches, so it costs index entries the data does not ask for); (c) a key of the **first** part's variant only. Chosen: (c), with `except` for the fixed tricks (an override per variant is parked in project/backlog.md):

```
sprite lead 32x32 from "art/pulse.png" (rest, sing, change)
  part who (froggy, amelia, sophia, huggy, zoey)
  part hat from "art/pulse-hats.png" (eighth, quarter, half)
  shift who.froggy (sing: (0, -5), change: (0, -3))
  part trick from "art/pulse-tricks.png" (plain, shades, phones, bowtie, feather, patch)
  shift who.froggy (sing: (0, -5), change: (0, -3)) except (phones, bowtie)
  shift who.huggy (sing: (0, -3), change: (0, -3)) except (phones, feather)
  shift who.zoey (sing: (0, 2), change: (0, 1)) except (shades, phones, feather, patch)
```

`tricks_fixed` indexes count the tricks **without** `plain` (`TRICKS = [shades, phones, bowtie, feather, patch]` in `scripts/creature_art.py`; sophia's `[0, 1, 2, 3, 4]` is all five), so froggy's `[1, 2]` is `phones, bowtie`, huggy's `[1, 3]` is `phones, feather` and zoey's `[0, 1, 3, 4]` is `shades, phones, feather, patch`: zoey moves only her bowtie. A first reading with `plain` counted gave different units (360 against 318) and was wrong.

## What it costs: the figures

Tool: `LDH_GBCLI=/opt/homebrew/bin/gbcli cargo run -q -p ldh --example part_figures -- DIR` (crates/ldh/examples/part_figures.rs: each parted sprite's distinct units, slots, index entries and tiles, composed as `ldh build` composes them, without lowering, so a game over its tile budget still reports). `DIR` is a scratch copy of the Stuffie Shuffle repo's `game/` (working tree of 2026-12-01) with the `shift` lines above added to `lead` and `harmony`, which share the pulse art; `bass` and `drums` have no shifts file. `ldh budget DIR --rom` for the ROM. The ldh built from this branch for every row, the unshifted copy included.

| declarations | pulse sprite: units / slots / entries / tiles | band tiles (of 128) |
|---|---|---|
| none (today) | 314 / 20 / 1,320 / 40 | 128 |
| all of the real shifts | 318 / 21 / 1,350 / 42 | **132** |
| hats only (only froggy has any) | 314 / 20 / 1,320 / 40 | 128 |
| tricks only | 318 / 21 / 1,350 / 42 | 132 |
| `sing` only, hats and tricks | 335 / 21 / 1,350 / 42 | 132 |
| `change` only, hats and tricks | 330 / 21 / 1,350 / 42 | 132 |
| froggy alone | 317 / 20 / 1,320 / 40 | 128 |
| zoey alone | 314 / 20 / 1,320 / 40 | 128 |
| huggy alone (tricks) | 315 / 21 / 1,350 / 42 | 132 |
| huggy's tricks in `sing` alone, or `change` alone | 332 / 21, 330 / 21 | 132 |
| froggy and zoey (all but huggy's tricks) | 317 / 20 / 1,320 / 40 | **128** |

The band is `lead` + `harmony` (pulse) + `bass` + `drums`: 1,113 units, 64 slots, 3,660 entries, 128 tiles today. With every shift: 1,121 units, 66 slots, 3,720 entries, **132 tiles**, 4 past the 128 an object block holds, so `ldh build` and `ldh budget --rom` refuse the game (`unsupported: … 132 object tiles`); the interpreter (`ldh run`) runs it. The cross-check is `python3 -I scripts/creature_art.py check art` in the game's repo, whose unit count applies the shifts: 318 for the pulse sprite, as here (its slot and entry counts still assume Revision 168's premise and say 20 and 1,320).

Where the cost comes from: a shift does not add units by itself (it replaces the composed unit a frame shows), it breaks sharing. Two frames that drew the same trick over the same base no longer do once one moves it, so a cell they shared takes a second slot. Huggy's tricks (3 pixels up in `sing` and `change`, 0 in `rest`) cost one more slot a sprite; froggy's and zoey's shifts cost none (measured, not traced to a cell). Shifting `sing` and `change` by the same offset keeps those two frames sharing units (huggy: 315 units for both, 332 for `sing` alone).

The fit: all of the shifts but huggy's tricks build at the old 128 tiles. ROM: 123,325 → 123,517 bytes (+192, six more 32-byte units, all in the switchable banks), **ROM0 unchanged** (bank 0 16,097 of 16,384 before and after: ROM0 keeps three bytes a sprite for its descriptors). The full set cannot be built, so its ROM is not measured; by the same arithmetic (+8 units, +60 entries at 2 bytes, +2 slots) it is about +380 bytes, in the same banks.

## The cheapest fallback

If Ben wants huggy's tricks to rise too, the object block has to grow or something else give back 4 tiles; neither is cheap. The cheapest that fits is to leave out **huggy's trick shift** (its `shift who.huggy` line in the tricks part): everything else, froggy's hats and tricks and zoey's bowtie, costs no slot. Next cheapest is to keep it and drop the shifts the player sees least. `sing`-only and `change`-only do not help (each still splits the one cell). No row of the table above reaches 128 with huggy's tricks in.

## Checks and what they refuse

Parser (ldh-syntax), checker (ldh-check `part_shifts.rs`, in the declaration post-pass), the typed AST (`PartDecl::shifts`), the composition (ldh-assets `parts.rs`, which refuses a shift naming a frame or variant the sprite lacks as a build error, in case a tree came from elsewhere), the formatter (`shift` lines keep their part's indentation: the formatter indents every continuation line one level, so shifts sit with their parts), `ldh build`'s warning for dropped pixels (W-PART-CLIPPED), and `ldh help drawing` and `ldh help D-PART-SHIFT`. The interpreter and the ROM read the composed art alone, so they needed no code; crates/ldh-oracle/tests/it/sprite_parts_shift.rs compares them pixel for pixel, with a flipped Singer.
