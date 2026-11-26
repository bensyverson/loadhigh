# Platformer build, DX report 3: the language

Date: 2026-11-24. The same agent as reports 1 and 2. Game:
`examples/haiku-platformer/game.ldh` (about 225 lines, 9 tests). Status: the
suite passes on the interpreter and on the ROM (`ldh test --on both`: 9 pass),
`ldh check` is clean, `ldh lint` is clean, `ldh fmt --check` is clean, and the
ROM builds.

What the game does: a title, one 64-by-18-cell level (512 by 144 px) that scrolls
with the hero, variable-height jumps from `std.platformer`, three patrolling
walkers that a stomp kills and a side touch hurts, 3 lives, coins as tile pickups
(an edits map keeps them), spikes as a hazard tile, a flag as the exit, a
"LEVEL CLEAR" scene and a "GAME OVER" scene.

## What worked well

- `std.platformer` did most of the physics. `control` plus `step` with a
  `Body` record and a `State` record ran the hero with no physics code of mine.
- `hit.picked`, `hit.pickup` (a `TileCell`) and `settile` made coins a
  three-line feature with the coin left collected on screen (`C1` passes on both).
- `-|=` for lives, `on hit ... when outcome == ...` as a guard, and `cut fade 16
  { goto X }` inside an `if` / `else if` chain all compiled and behaved as
  written.
- The tests read `Hero.pos.x`, `walkers.count` and `lives` directly and needed
  no extra plumbing.

## Papercuts, with the exact message and what I expected

1. **A pooled kind in a map legend spawns only one actor.** I wrote
   `'w': sky spawn Walker in walkers` on three cells. The checker accepted it
   (it had first refused the bare `spawn Walker` with D-LEGEND-SPAWN-SINGLE and
   suggested `in walkers`). At runtime only one walker existed:
   ```
   W1 fail "three walkers start on the level"
     walkers.count == 3 is false: walkers.count is 1
   ```
   In a scratch copy, with the walker on the first cell at x = 112 and the other
   two at x = 320 and x = 416, the same count was 1 at tick 1, and the hero
   teleport probes could not get far enough to see if they spawned later.
   Expected: one walker per marked cell, the three that the map marks. Workaround
   in the game: no `w` cells in the map; `spawn Walker(pos: (112, 112)) in
   walkers` three times at the top of the `Stage` scene. I have not established
   whether this is an interpreter bug or a rule the checker should reject, so
   treat it as a finding to check.

2. **A `ram` map wider than the screen with spawn points is refused by the
   interpreter, in words I could not parse.**
   ```
   R1 error "the hero runs right"
     the interpreter does not run the camera streamer's spawn points in a `ram` map larger than the screen, which the streamer of a shadow does not make (question 80 (4)) yet, at `level`
   ```
   I had declared `map level cell 8 ram legend { ... spawn Hero ... }` on a
   64-column level. Expected: a sentence a game author can act on ("a `ram` map
   wider than the screen cannot spawn from its legend in the interpreter yet; use
   `edits 64`"), and a `ldh help drawing` line saying so, since `ram` is the
   example used in the recipes. The workaround that worked was `edits 64`, which
   the drawing topic also allows for a map that is written to.

3. **A test that teleports the hero far past the streamer's budget fails in
   tick 1.**
   ```
   G1 error "the flag clears the level"
     a debug check fired in tick 1: the screen showed map column 44 before the camera streamer had drawn it: the camera moved faster than the write budget streams
   ```
   The cause was `set Hero.pos = (480, 112)`, which moves the camera by about 44
   columns in one tick. `ldh help drawing` says "a jump of five columns ... keeps
   up", so the rule is documented, but the test topic does not say that `set`
   of a position counts as a jump, and the message does not mention `set`.
   Expected: the message names the `set` statement, or the test topic has a line
   about teleporting a camera-followed actor. The measured limit: O1's single
   teleport to x = 168 (the camera moves about 92 px) passed, and G1's teleport
   to x = 480 (the camera moves about 352 px, clamped) failed.

4. **Hero deaths in the middle of a test's statements give an unhelpful error.**
   A route of hops at ground level from x = 56 to x = 456 failed with:
   ```
   F1 error "walking onto the flag tile clears the level"
     a debug check fired in the test's own statements before tick 9: a field read or written through an actor that is no longer live
   ```
   The hero had been hurt by a walker (the scene then restarts, and `Hero` is
   gone). Expected: "Hero was killed in tick N by Walker; the scene restarted"
   or at least "Hero is no longer live (its scene restarted at tick N)". The
   error gives no hint of the cause, and I had to add an `expect lives == 3`
   after each hop to find the hop that hurt the hero (a spike at x = 176 to 191
   on the hero's row, which my hop at x = 168 overlapped; the hero's hitbox is
   12 px wide starting 2 px in).

5. **`shown(...)` differs between the interpreter and the ROM after a scene
   change.** The game's win check first read `expect within 60: shown("LEVEL
   CLEAR")` after `set outcome = Outcome.Won; tick 2`:
   ```
   G1 diverged "the flag clears the level"
     interp: pass, rom: diverged
     rom: at tick 19, shown("LEVEL CLEAR") is true on the interpreter and false on the ROM
   ```
   The test topic says `shown` is read on both executors. I changed the test to
   check the `outcome` variable. Filed as a bug in report 2.

6. **`anim` differs between the interpreter and the ROM.** Both the hero's run
   animation and the walker's `every 10` animation diverged on the ROM at tick
   9 and tick 11 (report 2 has the messages). The workaround in the game is a
   `u8` counter and an `if` that picks the frame. Filed as a bug in report 2.

7. **`tileprops` keys (`hazard`, `exit`) are not in the drawing topic.** Found
   by reading `ldh help std platformer`'s `Hit` record. The check accepts them;
   the drawing topic lists only `solid` and `pickup`.

8. **A handler at top level is refused with a remedy I could not follow.**
   `on Stomped(points) { ... }` at top level gave `D-SYNTAX: unexpected 'on';
   expected a declaration` and `remedy: rewrite it as ldh help shows`.
   Expected: "a handler belongs in a scene or an actor (ldh help events)".

9. **A std function needs its module prefix.** `solid_at(level, x, y)` gave
   `D-UNKNOWN-NAME: solid_at is not declared`. The name is
   `platformer.solid_at`, and the remedy (declare it or fix the spelling) did
   not point there. Expected: "did you mean platformer.solid_at?".

10. **`hold ... until` leaves the button held, or its end is unclear.** After
    `hold right until Hero.pos.x > 40 within 200`, `tick 2`, `expect coins == 1`
    failed with `coins is 3`. The three coins sat at columns 5 to 7, and I did
    not establish whether the hold continues after the condition. Adding
    `release right` after the hold fixed the test. The test topic should say
    which.

## Requests (things that would have saved time)

- A `ldh new` (not built yet) that writes `game.ldh` with a stub test, an `art/`
  folder and a `.gitignore` for `build/`.
- A platformer recipe in `ldh help recipes` with a walker pool, a coin pickup,
  lives and game over, since the `jump` recipe is one actor and no scenes.
- A `set` that moves the camera-followed actor without the streamer's one-tick
  limit, or a `camera`-aware test statement. Right now a test cannot reach the
  right side of a 64-column level in a few ticks, which makes "reach the flag"
  hard to test. I could not write that test (the F1 hop route, report 1 and
  this report's item 4, kept dying to walkers), so it is missing from the suite:
  the flag tile is wired (`exit: [flag]`) but no test reaches it. G1 sets the
  outcome instead.
- The map-spawn fix (item 1) and a clear message for the `ram` refusal (item 2).

## Limits I hit

- A `map` is inline text inside the `.ldh` file. I looked for a file form (the
  drawing topic does not show one) and did not find one; the level is 18 rows of
  64 characters in the game file.
- A `.ldh` game is one program over several files; I used one file. I did not
  test two files.
- Animations do not agree between the interpreter and the ROM (item 6), so a
  game that wants animated sprites on the ROM today needs the counter approach.
- The interpreter does not run the spawn points of a wide `ram` map (item 2).
- Off-screen walkers spawned by the legend (item 1): I could not establish
  whether they appear when the camera reaches them, since the one-tick
  teleport limit stopped every probe. The game spawns its walkers explicitly.
