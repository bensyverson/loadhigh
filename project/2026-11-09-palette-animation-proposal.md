# Palette animation: a proposal (2026-11-09)

Leaf `jWGuTD`. Ben asked whether LoadHigh can animate palettes, and named the case that sets the bar: "DMG may want a palette animation for a lightning strike for example" (rulings ▸ Twenty-sixth round 3). **Status: parked in `project/backlog.md` on 2026-11-09 (rulings ▸ Twenty-sixth round 7).** Ben: "we can backlog it for now, but I don't want to forget about it." Nothing below is applied.

## What exists today

- **`fade in|out N`** and **`cut fade N`** step the palette shadows four times toward white and back (04 §7, 05 ▸ Fades and flicker). The runtime does it; an author picks only N.
- **Per-actor `pal`** swaps one actor's palette (09 ▸ The art model: "a palette swap, a hit flash or a team color").
- **`bg.pal = NAME`** (Twenty-sixth round 2, not yet applied) sets the background palette from a script. With it, a DMG `palette` counts as a shade map instead of being ignored.

So a script can already animate the background by hand: a task that loops `bg.pal = water1; wait 8; bg.pal = water2; wait 8`. Two things it does badly:

1. **A lightning strike must flash the sprites too.** On DMG that is OBP0 and OBP1 as well as BGP. A script would have to set `bg.pal`, change every visible actor's `pal`, and then put each one back. It is easy to miss an actor spawned mid-flash, or to restore the wrong value after a `fade`.
2. **A looping effect costs a task and must be started per scene.** Water that shimmers is scenery, like `animtiles`. It should run without a script, and `suspend others` should not stop it.

## The hardware, plainly

On DMG a palette is a register byte that maps each of the four pixel indices to one of four shades. There are three: **BGP** for the background and window, and **OBP0 / OBP1** for sprites. Changing one recolors everything drawn with it at once. That is why palette effects are the cheap ones. The runtime already keeps these registers as **shadows** that the VBlank handler applies with the rest of a published frame (04 §7 ▸ Commit groups), so a change lands whole, at the frame boundary, never mid-screen. **A palette change is not a write-queue entry and costs nothing against B.** It is a shadow byte or three, applied in the handler's register step.

GBC has 8 background and 8 sprite palettes of 4 RGB555 colors each, written through an auto-incrementing port. A palette effect there costs real VBlank time (8 bytes per palette). Edition 1 builds DMG only, so this proposal fixes DMG's meaning and says what GBC adds.

## Proposal

The idea: **one primitive and two forms built on it.** The primitive is a *screen shade map*. The two forms are a one-shot sequence (`flash`) and a looping scene setting (`animpal`).

### 1. The layer model (the primitive)

What reaches the hardware each tick is computed from layers, in this order:

1. **Base:** the scene's palettes. These are BGP from `bg.pal`, and each sheet's OBP0/OBP1 as gbcli assigns them, with actors' `pal`.
2. **`animpal`:** if the scene runs one on `bg`, its current frame replaces the base `bg.pal`.
3. **`flash`:** if one is playing, its current step's shade map is applied over every palette: background and both sprite palettes.
4. **`fade`:** the fade's current step is applied last.

A **shade map** is a DMG `palette` read as "shade *i* becomes entry *i*". `palette lit (white, white, lightgray, darkgray)` lightens everything one step, and `palette negative (black, darkgray, lightgray, white)` inverts. Applying a map to a register is composing two 4-entry tables, so it costs four lookups per register when a layer changes.

**`fade` is already this.** Its four steps toward white are the maps "lighten by k" for k = 1, 2, 3, so 04's definition can be restated as layer 4 with no change in behavior. That is the check that the model is the right one: the existing feature falls out of it.

### 2. `flash`: a one-shot sequence over the whole screen

```
on hit Bolt {
  flash (lit 2, none 3, lit 1)
  hp -= 1
}
```

- **`flash (step, step, …)`** is a statement. Each step is a shade map, or `none` (show the base), followed by a count of ticks. It **does not wait**: it starts the sequence and the script goes on, so a lightning strike never stalls gameplay. When the last step ends, the screen shows the base again, which may have changed during the flash. Nothing has to be "restored" by hand.
- **A new `flash` replaces one that is playing.** There is one flash layer per scene. `flash ()` (an empty list) stops one.
- **It is scenery, like `animtiles`.** It belongs to no owner, so `suspend others` does not stop it, and a killed actor that started it doesn't end it. A `goto` ends it.
- **It finally gives the reserved contextual keyword `flash` a production** (02 ▸ Contextual keywords lists it as kept for later).
- **Timing** follows 04's rule for every shadow write. The first step shows at the VBlank of the tick that ran the statement, and step k at the tick its counts add up to.
- **Inline lists, no declaration.** A game that strikes lightning from two places puts the `flash` in a `proc`. That is one form fewer to learn than a named sequence.

### 3. `animpal`: a looping background palette, as a scene setting

```
scene Harbor {
  map harbor
  animpal bg (water1, water2, water3, water2) every 8
}
```

- **A scene setting**, like `map` and the new `raster` setting, so the checker knows per scene what runs. It starts at the scene's first tick and runs until the scene ends, as scenery that suspensions don't stop (the same rules as `animtiles`, 04 §7 ▸ *Where it runs*).
- **Frame ⌊s / N⌋ mod n at scene tick s**, with N in 1–255 and n ≥ 2 frames (repeats allowed for uneven timing, as `animtiles` does).
- **Edition 1 animates `bg` only.** Cycling a sprite palette on DMG recolors every sprite that uses it, which games rarely want. `animpal obj0`/`obj1` can come later without breaking anything.
- **No stagger and no budget.** `animtiles` needs offsets only because each step costs bytes against B; a palette step costs none. One `animpal bg` per scene, since there is one BGP: a second is D-ANIMPAL-TWICE.
- **`bg.pal` in a scene that runs `animpal bg`** would be overwritten at the next step. That is almost always a mistake, so a write to `bg.pal` reachable from the scene's owners is D-BG-PAL-ANIMATED (an error, with the remedy "add the palette to the animpal frames, or flash over it"). The call-graph facts `ldh-check` already keeps make this a lookup.

### 4. What the oracle compares

Palettes are **not** in the compared state today (06 ▸ Trace), so the oracle cannot see a flash that is a tick late. **Proposed:** add the three effective palette shadows (after all four layers) to the compared state on DMG. They are three bytes per tick, and the interpreter computes them anyway to render `--shot`. Without this, palette effects are checked only by `screen` assertions.

### 5. What GBC adds later

The same layers, with a shade map generalized to a color transform (lighten, darken, tint toward a color), applied per palette slot. `animpal` can name a palette slot, and the budget charges 8 bytes per changed palette in VBlank. None of this changes DMG's meaning, so it is additive.

## Options

| | what | covers lightning | covers water | cost |
|---|---|---|---|---|
| **A (recommended)** | the layer model + `flash` + `animpal bg` | yes, sprites included, restores itself | yes, as scenery | grammar: 1 statement, 1 scene setting; 2 codes; 04/05/06 text; three shadow bytes in the trace |
| B | the layer model + `flash` only | yes | by a hand-written task with `bg.pal` | half of A |
| C | `screen.pal = NAME` / `= none`: the shade-map layer exposed as an lvalue, timing written by hand | yes, in about 5 lines of script per strike, inside a task or handler that waits | by a task | smallest; leaves restore-after-fade to the author |
| D | nothing beyond `bg.pal` | background only; sprites by hand | by a task | none |

**Recommendation: A.** The layer model is what makes both forms safe: a flash or a fade never needs to know what is underneath, and `fade` is restated in it rather than special-cased. `flash` covers Ben's case in one line that can't leave the screen in the wrong state. `animpal` is a small copy of `animtiles`' rules without their hardest part (the stagger), since palette steps are free.

## Questions for Ben

1. A, B, C or D?
2. Should `flash` wait (`await flash …`, so a cutscene can sequence it) or not? The proposal says it doesn't wait, so gameplay never stalls. A cutscene that needs to wait writes `flash (…)` then `wait 6`.
3. Should the effective palettes join the compared state (recommended), at three bytes per tick in every trace?
