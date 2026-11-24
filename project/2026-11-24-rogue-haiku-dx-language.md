# Haiku rogue: DX findings on the language

Builder's report, 2026-11-24. The game is `examples/haiku-rogue/rogue.ldh` (a 64 by 48 streamed `ram` overworld seeded by `rng`, one walker actor per map, foes with `emit`/`on Strike` combat, a `std.wipes` veil into a non-streamed lair, save and continue by seed). It passes `ldh check`, `ldh test` (5 of 5) and `ldh test --on both` (5 of 5 on the interpreter and the ROM), and builds to `build/haiku-rogue.gb`.

## Papercuts and limits

1. **One actor cannot walk two maps.** I wrote `Hero` to collide with the overworld `world` map, then made the lair scene spawn it too. `ldh build` refused:
   ```
   ldh: unsupported: rogue.ldh:218: the backend does not lower a `props_at` of `ram` map `world` from code that can run in scene `Lair`, which does not show it (its shadow is the showing scene's memory) yet
   ```
   Even a helper `fn open(x, y)` with an `if in_lair` branch fails, since the reference is compiled into the actor. What I did: `open_world` and `open_lair` as separate fns, and a second actor `Knight` for the lair (same movement, other map). Expected: a way to say which map an actor walks, or a scene-scoped actor (say `actor Knight in Lair`). Request, not a bug.

2. **A `ram` map's size is capped by WRAM far below the 64 by 64 in the brief.** Measured with `ldh budget --wram` on copies of the game (see the tooling report):
   - 64 by 40: fits (5,469 of 8,192 bytes); the shadow of the map is 2,560.
   - 64 by 48: fits (5,981). The game uses this.
   - 64 by 52: `wram over`, the write queue needs 1,152 bytes in one piece and 256 are left on one side.
   - 64 by 56: the same error.
   - 64 by 64: `ldh: unsupported: the backend does not lower a program whose state overruns WRAM yet`.
   The map costs twice (the `ram` copy and the shadow), and the 1,024-byte write queue must sit in one piece. Expected per the brief: 64 by 64 (4 KB) fits. Request: a language-level rule or budget line for `ram` maps, and maybe a smaller queue or a split placement so a 1,152 block fits in the 1,024 queue area.

3. **Generating a `ram` map costs writes per cell.** Each `settile` costs the write budget (about 170 bytes a tick, `ldh help drawing`). A 64 by 64 world written from a loop in one tick gave `a debug check fired in tick 1: the tick's background writes did not all fit the write budget`. The game yields every 16 cells, so a 64 by 48 world takes about 192 ticks to appear. Request: a way to fill a `ram` map at once from a fn or a seed (`fill(world, kind)` or a `map ... ram from gen` form), outside the per-tick budget, or a documented cost per `settile` so the loop can be sized in advance.

4. **The camera must be set before a generated world streams in.** Setting `camera` only in the actor's `every frame` (after its spawn, which waited for the generation) gave `the camera moved faster than the write budget streams`. Setting `camera = framing.centered(hero_at, WORLD_PX)` at the top of the scene fixed it. Expected: the help's "scroll" recipe says "Set camera each tick", which is the right rule once the map is up; the scene-start case is not in the help.

5. **Teleporting in a test trips the streamer.** `set Hero.pos = (312, 320)` moved the camera seven columns in one tick, giving the same streamer error. I walked the hero there instead (`hold right for 40` and so on). Expected: either the test `set` writes the camera too, or the message says the test jumped. Not a bug, but a surprise.

6. **`px` arithmetic was fine.** `abs(a.x - b.x) < 12` on `px`, `let ex: px = if dx > 0 { 7 } else { 0 }` and `pos.x + (dx as px)` all compiled. `ldh help numbers` says `abs` keeps its type, which is what I needed.

7. **An actor cannot reach a scene's `goto` (not tested).** The game ends (hearts at 0) by the scene loops polling a var. I did not test whether an actor can call `goto`; the help does not say either way. Question for the language owners.

8. **`in_lair` exists only for tests.** The scene loops do not need it, so the test `expect within 80: in_lair` is its only reader. Harmless, but a reader will ask why it is there. Expected: a way to test "the current scene" directly (`in Lair` in a test header is not a read).

9. **Pool and foe combat is untested.** Foes spawn and chase, and `emit Strike(1)` reaches them, but no test strikes a foe or checks its death. The test harness needs a way to place a pool member; `ldh help recipes member` describes a member test, and I did not try it. Not a language bug; a gap in my tests.

## What worked well

- `use std.wipes` with a `show` band and a `veil` var gave the lair transition with two tasks (`shut`, `unveil`), about 20 lines in all, and it ran on the ROM.
- `rng` with `reseed(seed)` made the world reproducible from the saved `seed` var. Test G4 checks the save and the restore on both targets.
- `var hero_at: v2 = ... saved` saved a vector; `has_save`, `restore`, `save` and the `select` handler on the title (a `goto` inside a handler) all compiled and ran.
- `on press a { emit Strike(1) }` with `event Strike(dmg: u8)` gave an attack that reaches every foe and the boss, each checking its own distance. Clean.
- Non-streamed `map lair` (no `ram`) worked for a fixed 20 by 18 room.

## Requests, in one place

- A way to tell the backend which map an actor's code walks (or scene-scoped actors), so one walker can serve two maps.
- A WRAM budget rule for `ram` maps, with the size limit in the help, and the write-queue placement fixed so a 64 by 64 world fits (or a documented ceiling).
- A bulk or fn-driven fill for `ram` maps outside the per-tick write budget.
- A clearer message for scene-start camera and streamer errors.
- Answers to: can an actor `goto`; can a test read the current scene.
