# Shmup DX test: the language

Date: 2026-11-24. Game: `examples/haiku-shmup/shmup.ldh`. Each finding gives what I tried, the exact message or behavior, and what I expected.

## Papercuts

**P1. A `kill` of the calling actor, through a proc parameter, skips the rest of the caller.**
- Tried: `proc take_shot(f: Foe) { for s in shots { if <overlap> { score += 10; kill s; kill f; score += 1000 } } }`, called as `take_shot(self)` from `Foe`'s `every frame`.
- Observed: `vars.score` ended at 80 (eight hits of `+10`); the `+1000` after `kill f` never ran. With `score += 1` before the kills and `+10` after, the score was 8 (one per hit, no `+10`). So the statements after `kill f` are skipped, with no warning. `ldh check` was silent (I did not run `ldh lint` on it).
- Expected: either the statements after the kill run, or the docs and a lint say a `kill` of the running actor ends the call through a parameter as well as through `kill self`. `ldh help actors` and `ldh help events` only describe `kill self`.
- Workaround: put `kill f` last.

**P2. `hold` takes one button; the error does not say so.**
- Tried: `hold a, right for 40` in a test.
- Observed: `shmup.ldh:174:9: D-SYNTAX: unexpected ','; expected until`.
- Expected: two-button hold (the tests page says "press a, b for two buttons", so the form looks valid), or an error that names the valid forms.
- Workaround: `set Ship.pos.x = N` and a single-button `hold a for N` per segment.

**P3. Nested `for` over pools lowers on the interpreter but not on the ROM.**
- Tried: `proc shoot_foes() { for s in shots { for f in foes { ... } } }`.
- Observed: `ldh build` → `ldh: unsupported: examples/haiku-shmup/shmup.ldh:73: the backend does not lower a nested \`for\` over a pool yet`. The remedy says `ldh run` runs it on the interpreter.
- Expected: the remedy says how to write it instead. The workaround I found (a proc that takes one actor and loops over the other pool, called from the outer actor's `every frame`) built fine.

**P4. Pool-pair collision is costly in two different ways, and the remedy only names one.**
- The engine `on hit Foe as f` between two pools unrolls to about 176 bytes per slot pair in one scene section. `Shot[8]` against `Foe[24]` was 34,304 bytes in `Play walk`, past the 16 KB bank. `Foe[16]` against `Shot[6]` was 17,304 bytes, also past the bank. The build error:
  `D-ROM-OVERFLOW: ... this section takes 17,304 bytes, past the 16,384 one bank holds`.
- The hand-written loop (each foe runs a proc over the shots) fits in one bank, but costs about 900 to 1,200 M-cycles per foe per tick. At 16 foes that alone overruns the frame (17,556 M-cycles).
- Expected: a collision primitive for pool pairs (see requests). Today the choice is "fits a bank but overruns the frame" or "fits the frame but not a bank" with no middle option named.

**P5. The per-tick frame limit is hard to see before the build.**
- The frame is 17,556 M-cycles (`ldh measure` says so). `ldh help hardware` names `ldh budget --cycles` as "not built yet". I only found the frame size from `ldh measure`, and the cost of each construct from measurement.
- A tick over the frame does not fail the build; it prints `W-TICK-OVERRAN` and shows the previous frame twice. So a game that overruns still builds, and a test can then diverge from the interpreter (P7).

**P6. The OAM suggestion has a per-tick cost that no doc mentions.**
- `W-OAM-OVERSUBSCRIBED: scene Play can show 49 objects at once ...` suggested `sprites cycle`. With the cycle on, the worst tick was 21,336 M-cycles; with it off (23 objects, no overflow), 18,069. The cycle costs about 3.3k per tick in that scene. `ldh help drawing` describes the cycle but not its cost.

**P7. Interpreter and ROM disagree on when text shows after a cut.**
- Tried: `set lives = 0` in `Play` (the loop breaks, then `cut fade 16 { goto Over }`); `Over` draws `center("GAME OVER", 6)` on its first tick.
- Observed: `ldh test examples/haiku-shmup --on both`, `T7 diverged`: `rom: at tick 234, shown("GAME OVER") is true on the interpreter and false on the ROM`. A probe (`expect shown("GAME OVER") == false` at ticks 227 to 233, then at 234) passed through 233 on both and failed only at 234 on the interpreter. With `tick 260` before the check, both executors pass.
- Expected: `shown` agrees on both executors, as `ldh help tests` promises for `shown` (it says the drain is modeled on both). Per CLAUDE.md, a divergence is a bug. I did not find the cause; I did not change the toolchain. The game test uses `tick 260`, which hides the first-tick timing rather than fixing it.

**P8. `ldh run` output is noisy.**
- `ldh run --state` prints one line per field of every live actor (about 300 lines for 20 actors). `ldh run` with a long key file prints every unapplied key on one line (`warning: not applied, at or past tick 300: -RIGHT@300 LEFT@300 ...`, 20 tokens).
- Expected: a filter for `--state` (vars only, or a named actor), and a count instead of the full list in the warning.

**P9. Syntax error text for the `for` over an actor pool is clear, but there is no tip for a missing collision recipe.** Covered by P3 and P4; listed for completeness with the recipe list (`ldh help recipes` has pool, tell, aim, member and others, and no collision recipe).

## Requests

1. **Two-button hold** (`hold a, right for N`), or a message that says `hold` takes one button.
2. **A pool-pair collision primitive that costs the frame less than the hand loop and the bank less than `on hit`.** For example, an `overlaps(a, b, w, h)` test used inside a `for` over one pool, or an `on hit` that runs over a grid. Today the shmup needs one of the two costly forms.
3. **Lower a nested `for` over pools** in the backend, or name the restructuring in the remedy (P3).
4. **Lint `kill` of the running actor followed by statements** (P1), the same way `L-KILL-AFTER-AWAIT` already lints `await`.
5. **`ldh budget --cycles`** (listed as not built), so a worst tick can be estimated before a `measure` run.
6. **A per-tick cost line in `ldh check`** for a proc or handler that loops over a pool, since the cost scales with the pool size.
7. **Resolve the shown-text divergence on a scene's first tick after a cut** (P7), or document the lag in `ldh help tests` with the case.

## Limits met

- **Frame:** 17,556 M-cycles per frame. My worst tick was 14,815 (84%) on the shipped game and 19,905 (113%) at 12 foes on the old wave layout, so the margin is about 15%.
- **Banks:** each script, routine and section must fit one 16 KB bank. The on-hit pair code is the binding one: about 176 bytes per slot pair.
- **OAM:** 40 objects, 10 per line. The shipped game has at most about 20 live objects (12 foes, 4 bolts, 4 shots, the ship).
- **Pools:** a spawn into a full pool does nothing (documented). The shipped wave is three rows of four foes, so the 12-slot pool is never full. A larger wave would have dropped foes silently.
- **WRAM** was not a limit (1,834 of 8,192 bytes).

## Dozens of enemies

The brief asked for dozens of live enemies and bullets. The shipped game reaches 12 foes, 4 bolts and 4 shots at once. The tests showed that 16 foes with the cheaper layout overran the frame (19,587 M-cycles, 112%, on the 1200-tick session), so I could not reach dozens under the frame with the present language. The limits are P4 and P5 together: the cheapest collision in time does not fit one bank at that pool size, and the one that fits the bank costs too much per tick.
