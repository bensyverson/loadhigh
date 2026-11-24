# Platformer build, DX report 1: the CLI and help text

Date: 2026-11-24. Author: a fresh agent building a side-scrolling platformer
from `ldh help` and the README only. Build: `cargo build -p ldh` (19 s, debug),
then `target/debug/ldh`. Game: `examples/haiku-platformer/`.

What I read to learn the language: `ldh` (no arguments), `ldh help`,
`ldh help recipes jump|scroll|bands`, `ldh help types|numbers|scripts|waiting|
actors|scenes|events|input|drawing|pixels|text|palettes|tests`,
`ldh help std platformer|framing`, and `ldh VERB --help` for run, build and test.
I did not open `crates/`, `project/design/`, `examples/platformer` or the
`project/` reports.

## What was clear

- `ldh` with no arguments says what works now (`Built so far: ...`) and what
  to run first. That line saved me from trying `ldh new`, which is not built
  (see below), until I had checked the list.
- The topic help is dense but complete. `ldh help std platformer` gave me the
  whole kernel (`Body`, `State`, `Hit`, `control`, `step`) with a runnable
  example, which was enough to write the hero without reading anything else.
- `ldh help recipes jump` gave a complete, checkable program. Copying it and
  changing it was the fastest route to a working hero.
- Exit codes are documented per verb (`ldh run --help`, `ldh build --help`,
  `ldh test --help`) and the top-level help lists them: 0 ok, 1 no, 2 usage,
  3 conflict or budget, 4 unreadable, 5 environment.
- `ldh help codes` plus `ldh help CODE` gives a code list per topic, so a
  diagnostic code such as D-SYNTAX could be looked up.

## What misled me, with the exact text

1. **Map rows copied from `ldh help recipes` fail with a message about the
   legend.** The recipe output is indented by two spaces, and I copied the
   rows with the indent, so the spaces became map cells:

   ```
   game.ldh:67:1: error[D-CHECKER-GAP]: the checker cannot type this yet: a map cell whose character the legend lacks: level
     remedy: write it another way for now: this is a gap in ldh check, not a rule of the language
   ```

   I spent several edits on the legend (I put it on one line, then several
   lines) before I saw the indent. Expected: a message that names the stray
   character (a space) or the indent, not "the legend lacks", and a remedy that
   is not "a gap in ldh check" for a plain typo. I also expected D-CHECKER-GAP to
   mean "not built yet", which the remedy did not say, and the rule text reads as
   if the language itself were at fault.

2. **A top-level handler gets a garbled remedy.** I wrote `on Stomped(points) { ... }`
   at file top level:

   ```
   game.ldh:143:1: error[D-SYNTAX]: unexpected `on`; expected a declaration
     remedy: rewrite it as ldh help shows
   ```

   Expected: a remedy that says handlers belong in a scene or an actor, and
   points at `ldh help events`. "rewrite it as ldh help shows" is not a sentence
   a reader can act on.

3. **A std member needs its module prefix, and the remedy does not say so.**
   `platformer.solid_at` is documented under `ldh help std platformer` as
   `fn solid_at(m: map, x: px, y: px) -> bool`. I wrote `solid_at(level, ...)`:

   ```
   game.ldh:98:8 in actor Walker, handler every frame: error[D-UNKNOWN-NAME]: solid_at is not declared
     remedy: declare it, or fix the spelling
   ```

   Expected: "did you mean platformer.solid_at? (use std.platformer)". The
   remedy suggested declaring a function, which would have been the wrong fix.

4. **`ldh check` and `ldh test` print an unexplained `rev` line.** Every clean
   run ends with `rev examples/haiku-platformer/game.ldh h-81fb476850d11c1b`. I
   could not tell what `rev` or `h-...` meant, and the help does not say.
   Expected: one sentence in `ldh help exit-codes` or in the verb help, or
   leave it out when nothing is wrong.

5. **`tileprops` keys beyond `solid` and `pickup` are not in the help text I
   read.** `ldh help drawing` shows `tileprops garden { solid: [wall], pickup:
   [seed] }`. I needed `hazard` and `exit` for spikes and the flag, and found
   those names only by reading the `Hit` record in `ldh help std platformer`
   (`hazard`, `exit`). The check accepted `hazard: [spike], exit: [flag]`, so the
   names are right, but a reader of `ldh help drawing` would not know they
   exist. Expected: the list of tileprop keys in the drawing topic.

6. **`ldh fmt` names a file and prints nothing else.** `ldh fmt
   examples/haiku-platformer` printed the file name when it reformatted it, with
   no "formatted" line and no diff. `fmt --check` then printed nothing on
   success, so a reader cannot tell "already formatted" from "did nothing". This
   is minor.

## What was missing

- **`ldh new` is not built.** `ldh new --help` says:
  ```
  ldh: not_built: ldh new is not built yet
  remedy: built verbs: help, check, lint, budget, ir, fmt, fix, run, test, build, trace, measure; `ldh` lists what each does
  ```
  Expected: the folder layout a new game needs (a `game.ldh`, an `art/` folder,
  where the test blocks go). I made `examples/haiku-platformer/` by hand, with
  `game.ldh` (one file, one program), `art/` for the pixels, and the tests in
  the same `game.ldh`. Nothing in the help says whether one file or several is
  conventional. "Every .ldh file in it" is documented in `ldh help scenes`, which
  is enough to work, but a scaffold would settle the question.
- **A short, complete platformer as a template in `ldh help`.** The `jump`
  recipe is a single actor with no enemies, coins, lives or scenes. I built those
  from the topics, each a few lines, and every piece came from a different topic.
  A "platformer" recipe listing a hero, a walker pool, a coin pickup and
  game-over would have saved most of the reading.
- **The help does not say how `hold ... until` ends.** I wrote `hold right until
  Hero.pos.x > 40 within 200` followed by `tick 2` and `expect coins == 1`, and
  `coins` was 3, not 1. I did not establish whether the hold continues after the
  `until` condition (the test topic does not say), so I added `release right`
  after the hold and the test then passed. Expected: one line saying whether the
  button stays held after `until` holds.

## Smaller notes

- `ldh help` says `ldh VERB --help (one worked example each)`. That held for
  `run`, `build` and `test`, and each example was accurate.
- `--state` prints px values in 256ths (`actors.Hero[0].pos.x 4096` is 16 px).
  The run help says so, so this was clear once I read it, but the first read
  looked wrong.
