# Shmup DX test: the CLI and help text

Date: 2026-11-24. Author: a Haiku 5.5 builder working only from `ldh help`, `ldh VERB --help`, and the README. Game: `examples/haiku-shmup/` (see the final answer for state).

Reading used: `ldh` with no arguments; `ldh help` and the topics types, scripts, waiting, actors, scenes, events, input, drawing, pixels, text, palettes, tests, hardware; `ldh help recipes` and its pool, tell and aim pages; `ldh help exit-codes`; `ldh check|run|test|build|measure|budget --help`; the README. No crates, design docs, shmup example, or project reports were opened.

## What was clear

- **`ldh help` topic list and the per-topic pages.** Each page opens with a one-paragraph model, then a code block, then a "Traps:" paragraph. That layout got me to a working shape in one read per topic. The "Traps" paragraphs answered most of the questions I would otherwise have asked a test run.
- **Diagnostics with a remedy and a fix.** `ldh check` printed, for a `let` I reassigned:
  `shmup.ldh:93:22 in task launch_wave: error[D-LET-REASSIGNED]: dir is a let constant; this assigns it`, then `remedy: declare it with var at :92: var dir: i8 = 1`, then `fix: ... 92 let → var`. I applied the fix as written.
- **The OAM warning names its fix.** `W-OAM-OVERSUBSCRIBED: scene Play can show 49 objects at once (Ship 1, pool shots 8 × 1, ...); OAM holds 40`, with `suggestion: ... insert   sprites cycle\n`. Clear and exact.
- **`ldh test --on both`.** The divergence line gives the tick and both values: `rom: at tick 234, shown("GAME OVER") is true on the interpreter and false on the ROM`. That was enough to start a probe.
- **`ldh measure`.** The per-routine table (`Foe.every frame (11 calls)`, own and with callees) pointed me at the real cost. This is the best output in the toolchain for a DX user.
- **`--help` for each verb** lists flags, exit codes and one worked example. I did not need the design docs for any verb.

## What misled or blocked me

1. **`hold` takes one button, but `ldh help tests` implies lists.** The tests page says "press a, b for two buttons", so I wrote `hold a, right for 40`. The message was:
   `shmup.ldh:174:9: D-SYNTAX: unexpected ','; expected until`
   The message does not say that `hold` takes one button or name the valid forms. I expected either two-button hold or a message saying so. Workaround: `set Ship.pos.x = N` between single-button holds.

2. **"kill self leaves" is documented, but the same rule for a proc parameter is not.** `ldh help events` says the owner's handler runs on, and `ldh help scripts` gives "a call costs no tick". Neither says that `kill f` on a proc parameter that is the calling actor ends the caller. I had `proc take_shot(f: Foe) { ... kill s; kill f; score += 10 }` called as `take_shot(self)` from `Foe`'s `every frame`. The `score += 10` never ran. The test failed with `score is 0` after 300 ticks and gave no hint why. Only a copy of the game with a `+1000` probe after the kill showed the skip. Expected: a lint (the L-KILL-AFTER-AWAIT pattern already exists for `await`) or one sentence in `ldh help actors`.

3. **Nested `for` over pools builds on the interpreter but not the ROM, and the remedy is vague.**
   `ldh build`: `ldh: unsupported: examples/haiku-shmup/shmup.ldh:73: the backend does not lower a nested \`for\` over a pool yet`
   The remedy is `ldh run ... runs it on the interpreter, which the backend is catching up to`. It did not say how to write it instead. I found the workaround (a proc that takes one actor and loops over the other pool) by trial.

4. **The `ldh help recipes` list has no collision recipe.** The list covers loop, pong, push, jump, pool, tell, aim, member and others, but none for hits between two pools. The pool recipe is spawn and kill only. A shmup needs this on day one, so I had to find the pattern in the hit docs and the ROM-cost trap text.

5. **The ROM-overflow remedy steers toward the option that then overran the frame.**
   `D-ROM-OVERFLOW: bank 1 overflows by 1,001 bytes ... remedy: ... an on hit costs about 135 bytes for every pair of pool slots ... or test the overlap in one proc`.
   Testing the overlap by hand in a proc cost about 900 to 1,200 M-cycles per foe per tick (see the tooling report). The remedy does not say that the hand-written version costs cycles, nor that the frame is the tighter limit. A remedy line that names the per-tick cost would have saved me two rebuilds.

6. **`ldh run --state` prints every actor field.** For a game with 20 live actors, the output is about 300 lines of `actors.Shot[2].anim 0` etc., with the scene and vars at the top. A `--state vars` or a filter would make it usable. I used `--json` and `ldh trace` instead for the per-tick view.

7. **`ldh run` warns with the full remaining key script.** `warning: not applied, at or past tick 300: -RIGHT@300 LEFT@300 -LEFT@340 ...` printed 20 tokens each time I ran a 300-tick check against a long key file. A count, or the first three tokens, would read better.

8. **Unexpected interpreter and ROM divergence, reported as a test failure.** `T7` (game over after `set lives = 0`) passed on the interpreter at tick 234 and diverged on the ROM at the same tick. I did not find a documented cause; the scene was a cut into `Over`, which draws `center("GAME OVER", 6)` on its first tick. A probe showed the ROM was still blank at 234 and the interpreter already showed the text. The test passes with `tick 260` before the check. The CLI reports the divergence correctly. The reason is not explained anywhere I read, and `ldh help tests` only says the screen trails and that a drain moves "a bounded amount a tick". That reads as if both executors agree on the drain, which they did not here.

9. **The OAM suggestion is not free.** `sprites cycle keep Ship` was suggested for 49 objects. Once the scene dropped to 23 objects, I removed it, and on a measured run the worst tick fell from 21,336 to 18,069 M-cycles (about 3.3k). No doc says `sprites cycle` costs a per-tick amount. Expected: a line in `ldh help drawing`, or the measure output naming it.

## What was missing

- A way to get tick cost before building: `ldh budget --cycles` is listed as "not built yet". I had to iterate on `ldh measure` (each run a few seconds, which is fine), but a budget-only estimate would make the per-pool choice much faster.
- An explicit statement of the tick and bank limits in `ldh help hardware`: 17,556 M-cycles per frame, one section per 16 KB bank, 40 OAM objects and 10 per line. I got the frame number from `ldh measure`, the bank limit from a build error, and the OAM limit from a warning.
- A way to say "kill this pool slot and stop this loop" without the proc-param trap (see item 2).

## What worked well

- The language pieces I used directly (pool, on hit, every N, task with await, cut fade, set and tick in tests, Ship.pos in tests) all did what the help said once I had the syntax right.
- The `--on both` test runner is strong: the divergence report is specific enough to probe.
